"""Shared helpers for the verification gate.

The gate reads Rust and TOML sources as text. It is deliberately not a Rust
parser: every structural fact it checks is one the repository already states in
a conventional spelling (a literal `include!` path, a line-initial function
declaration, a `verus! { ... } // verus!` block, or a `macro_rules!`
definition). The helpers here keep those checks small and testable, and they
preserve byte offsets so a diagnostic can name a line in the real file.
"""

from __future__ import annotations

import os
import re
import signal
import subprocess
from dataclasses import dataclass
from pathlib import Path


CLAIM_ID = re.compile(r"^[A-Z][A-Z0-9-]+$")


class VerificationError(Exception):
    """Raised when the gate cannot continue for an infrastructure reason."""


@dataclass
class CommandResult:
    """The outcome of one subprocess invocation.

    `output` holds standard output and standard error interleaved, because
    Verus and Cargo both report their diagnostics on standard error and a
    classifier that read them separately would lose ordering.
    """

    argv: list[str]
    returncode: int | None
    output: str
    timed_out: bool = False


def read_text(path: Path) -> str:
    """Read a UTF-8 text file, naming the path in any failure.

    Raises:
        VerificationError: The file is absent or not valid UTF-8.
    """
    try:
        return path.read_text(encoding="utf-8")
    except OSError as error:
        raise VerificationError(f"cannot read {path}: {error}") from error
    except UnicodeDecodeError as error:
        raise VerificationError(f"{path} is not UTF-8: {error}") from error


def run_command(
    argv: list[str],
    cwd: Path,
    timeout: float,
    env: dict[str, str] | None = None,
) -> CommandResult:
    """Run one command with combined output and a hard timeout.

    The child starts in its own session so a timeout can kill the whole process
    tree: `subprocess.run` kills only the immediate child, and a surviving
    Cargo or proof-runner grandchild could still use the exported copy while
    the control restores or removes it.

    Raises:
        VerificationError: The executable cannot be started.
    """
    try:
        process = subprocess.Popen(
            argv,
            cwd=str(cwd),
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            env=env,
            text=True,
            encoding="utf-8",
            errors="replace",
            start_new_session=True,
        )
    except OSError as error:
        raise VerificationError(f"cannot run {argv[0]!r}: {error}") from error
    try:
        output, _ = process.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        _kill_process_group(process)
        output, _ = process.communicate()
        return CommandResult(argv=list(argv), returncode=None, output=output or "", timed_out=True)
    except KeyboardInterrupt:
        # An operator's Ctrl-C must not leave a compiler or prover holding the
        # exported copy while the control restores or removes it.
        _kill_process_group(process)
        process.communicate()
        raise
    return CommandResult(argv=list(argv), returncode=process.returncode, output=output or "")


def _kill_process_group(process: subprocess.Popen[str]) -> None:
    """Kill the child's process group and leave reaping to `communicate`."""
    if hasattr(os, "killpg"):
        try:
            os.killpg(process.pid, signal.SIGKILL)
            return
        except ProcessLookupError:
            return
    process.kill()


def git_head(repo: Path, timeout: float = 30.0) -> str:
    """Return the full `HEAD` revision of `repo` as a hexadecimal string."""
    result = run_command(["git", "rev-parse", "HEAD"], repo, timeout)
    revision = result.output.strip()
    if result.returncode != 0 or not is_full_revision(revision):
        raise VerificationError(
            f"cannot resolve HEAD in {repo}: {result.output.strip() or 'no output'}"
        )
    return revision


def is_full_revision(text: str) -> bool:
    """Return whether `text` is a full 40-digit hexadecimal revision."""
    return len(text) == 40 and all(character in "0123456789abcdef" for character in text.lower())


def strip_comments_and_literals(text: str) -> str:
    """Return `text` with comments and string or character literals blanked.

    The replacement preserves length and newlines, so a byte offset into the
    result is the same offset in the original source. That lets the gate find
    a declaration or a `verus!` block positionally without being misled by a
    brace or keyword inside a comment or a generated message.
    """
    result = list(text)
    index = 0
    length = len(text)

    def blank(start: int, end: int, limit: int = length) -> None:
        """Replace `start..end` with spaces, keeping newlines."""
        for position in range(start, min(end, limit)):
            if text[position] != "\n":
                result[position] = " "

    while index < length:
        character = text[index]
        following = text[index + 1] if index + 1 < length else ""
        if character == "/" and following == "/":
            end = text.find("\n", index)
            end = length if end == -1 else end
            blank(index, end)
            index = end
        elif character == "/" and following == "*":
            end = _block_comment_end(text, index)
            blank(index, end)
            index = end
        elif character == "r" and (following == '"' or following == "#"):
            index = _skip_raw_string(text, index, result)
        elif character == '"' or (character == "b" and following == '"'):
            start = index if character == '"' else index + 1
            end = _string_end(text, start + 1)
            blank(index, end)
            index = end
        elif character == "'":
            end = _character_literal_end(text, index)
            if end is None:
                index += 1
            else:
                blank(index, end)
                index = end
        else:
            index += 1
    return "".join(result)


def _string_end(text: str, start: int) -> int:
    """Return the offset just past the string literal body starting at `start`."""
    position = start
    while position < len(text):
        if text[position] == "\\":
            position += 2
            continue
        if text[position] == '"':
            return position + 1
        position += 1
    return len(text)


def _skip_over_raw_string(text: str, start: int) -> int:
    """Return the offset past a raw string without changing the output."""
    hashes = 0
    position = start + 1
    while position < len(text) and text[position] == "#":
        hashes += 1
        position += 1
    if position >= len(text) or text[position] != '"':
        return start + 1
    terminator = '"' + ("#" * hashes)
    end = text.find(terminator, position + 1)
    return len(text) if end == -1 else end + len(terminator)


def _skip_raw_string(text: str, start: int, result: list[str]) -> int:
    """Blank a raw string starting at `start` and return the offset past it."""
    hashes = 0
    position = start + 1
    while position < len(text) and text[position] == "#":
        hashes += 1
        position += 1
    if position >= len(text) or text[position] != '"':
        return start + 1
    terminator = '"' + ("#" * hashes)
    end = text.find(terminator, position + 1)
    end = len(text) if end == -1 else end + len(terminator)
    for offset in range(start, end):
        if text[offset] != "\n":
            result[offset] = " "
    return end


def _character_literal_end(text: str, start: int) -> int | None:
    """Return the offset past a character literal, or None for a lifetime."""
    if start + 1 >= len(text):
        return None
    if text[start + 1] == "\\":
        position = start + 2
        while position < len(text) and position < start + 12:
            if text[position] == "'":
                return position + 1
            position += 1
        return None
    if start + 2 < len(text) and text[start + 2] == "'":
        return start + 3
    return None


def strip_comments(text: str) -> str:
    """Return `text` with comments blanked, keeping string literals intact."""
    result = list(text)
    index = 0
    while index < len(text):
        character = text[index]
        following = text[index + 1] if index + 1 < len(text) else ""
        if character == "/" and following == "/":
            end = text.find("\n", index)
            end = len(text) if end == -1 else end
            for position in range(index, end):
                result[position] = " "
            index = end
        elif character == "/" and following == "*":
            end = _block_comment_end(text, index)
            for position in range(index, end):
                if text[position] != "\n":
                    result[position] = " "
            index = end
        elif character == "r" and (following == '"' or following == "#"):
            index = _skip_over_raw_string(text, index)
        elif character == '"':
            index = _string_end(text, index + 1)
        else:
            index += 1
    return "".join(result)


def _block_comment_end(text: str, start: int) -> int:
    """Return the offset past a possibly nested block comment."""
    depth = 0
    position = start
    while position < len(text):
        if text.startswith("/*", position):
            depth += 1
            position += 2
        elif text.startswith("*/", position):
            depth -= 1
            position += 2
            if depth == 0:
                return position
        else:
            position += 1
    return len(text)


def include_paths(text: str) -> list[str]:
    """Return the literal paths of every live `include!("...")` in `text`.

    A raw string that merely shows an `include!` invocation must not enter the
    proof closure, so the `include` token is checked against a comment- and
    literal-masked copy while the path is read from the original text.
    """
    live = strip_comments_and_literals(text)
    # Comments may sit between `include`, `!`, the parenthesis and the path.
    pattern = re.compile(r'include!\s*\(\s*"([^"]+)"\s*\)', re.DOTALL)
    return [
        match.group(1)
        for match in pattern.finditer(text)
        if live[match.start()] != " "
    ]


def proof_closure(repo: Path, entry: str) -> list[Path]:
    """Return the proof entry point and every file it includes recursively.

    Raises:
        VerificationError: An included file cannot be read.
    """
    pending = [repo / entry]
    seen: set[Path] = set()
    closure: list[Path] = []
    while pending:
        path = pending.pop()
        resolved = path.resolve()
        if resolved in seen:
            continue
        seen.add(resolved)
        closure.append(path)
        text = read_text(path)
        for included in include_paths(text):
            pending.append(path.parent / included)
    return closure


def command_prefix(command: str) -> list[str]:
    """Split a recorded command prefix into argv words."""
    import shlex

    try:
        return shlex.split(command)
    except ValueError as error:
        raise VerificationError(f"cannot split command {command!r}: {error}") from error