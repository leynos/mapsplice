"""Shared helpers for the verification gate.

The gate reads Rust and TOML sources as text. It is deliberately not a Rust
parser: every structural fact it checks is one the repository already states in
a conventional spelling (a literal `include!` path, a line-initial function
declaration, a `verus! { ... } // verus!` block, or a `macro_rules!`
definition). The helpers here keep those checks small and testable, and they
preserve byte offsets so a diagnostic can name a line in the real file.
"""

from __future__ import annotations

import re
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

    Raises:
        VerificationError: The executable cannot be started.
    """
    try:
        completed = subprocess.run(
            argv,
            cwd=str(cwd),
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=timeout,
            check=False,
            env=env,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
    except subprocess.TimeoutExpired as expired:
        captured = expired.output or ""
        if isinstance(captured, bytes):
            captured = captured.decode("utf-8", "replace")
        return CommandResult(argv=list(argv), returncode=None, output=captured, timed_out=True)
    except OSError as error:
        raise VerificationError(f"cannot run {argv[0]!r}: {error}") from error
    return CommandResult(argv=list(argv), returncode=completed.returncode, output=completed.stdout)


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

    def blank(start: int, end: int) -> None:
        """Replace `start..end` with spaces, keeping newlines."""
        for position in range(start, min(end, length)):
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
            end = text.find("*/", index + 2)
            end = length if end == -1 else end + 2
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


def keyword_block_ranges(stripped: str, keyword: str) -> list[tuple[int, int]]:
    """Return the `(open_brace, close_brace)` ranges of `keyword { ... }` blocks."""
    ranges: list[tuple[int, int]] = []
    pattern = re.compile(re.escape(keyword) + r"\s*\{")
    for match in pattern.finditer(stripped):
        open_index = stripped.find("{", match.start())
        depth = 0
        for index in range(open_index, len(stripped)):
            character = stripped[index]
            if character == "{":
                depth += 1
            elif character == "}":
                depth -= 1
                if depth == 0:
                    ranges.append((open_index, index))
                    break
    return ranges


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
            end = text.find("*/", index + 2)
            end = len(text) if end == -1 else end + 2
            for position in range(index, end):
                if text[position] != "\n":
                    result[position] = " "
            index = end
        else:
            index += 1
    return "".join(result)


def include_paths(text: str) -> list[str]:
    """Return the literal paths of every live `include!("...")` in `text`."""
    pattern = re.compile(r'include!\s*\(\s*"([^"]+)"\s*\)')
    return [match.group(1) for match in pattern.finditer(strip_comments(text))]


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


def declaration_pattern(name: str) -> re.Pattern[str]:
    """Return a line-anchored pattern matching a declaration of `name`."""
    visibility = r"(?:pub(?:\([^)]*\))?\s+)?"
    qualifiers = r"(?:(?:const|async|unsafe|proof|spec|open|closed)\s+)*"
    return re.compile(
        rf"^[ \t]*{visibility}{qualifiers}fn\s+{re.escape(name)}\s*(?:<[^>]*>)?\s*[<(]",
        re.MULTILINE,
    )


def find_declaration(text: str, name: str) -> re.Match[str] | None:
    """Return the first declaration match for `name` in `text`."""
    return declaration_pattern(name).search(text)


def declaration_range(text: str, name: str) -> tuple[int, int] | None:
    """Return the one-based `(start_line, end_line_exclusive)` of `name`."""
    match = find_declaration(text, name)
    if match is None:
        return None
    lines = text.splitlines()
    start = text.count("\n", 0, match.start()) + 1
    pattern = declaration_pattern(r"[A-Za-z0-9_]+")
    end = len(lines) + 1
    for index in range(start + 1, len(lines) + 1):
        if pattern.match(lines[index - 1]):
            end = index
            break
    return start, end


def line_of_offset(text: str, offset: int) -> int:
    """Return the one-based line containing `offset`."""
    return text.count("\n", 0, offset) + 1


def attribute_preceding(text: str, name: str) -> set[str]:
    """Return the attribute names immediately preceding the declaration of `name`.

    Attributes may span several lines, as an `#[rstest]` case does, so the
    scan walks backwards over a bracket-balanced `#[...]` group rather than
    matching one line at a time.
    """
    match = find_declaration(text, name)
    if match is None:
        return set()
    prefix = text[: match.start()].rstrip()
    attributes: set[str] = set()
    while prefix:
        if prefix.endswith("]"):
            start = _attribute_start(prefix)
            if start is None:
                break
            group = prefix[start:].strip()
            attribute = re.match(r"#\[([A-Za-z0-9_:]+)", group)
            if attribute is not None:
                attributes.add(attribute.group(1))
            prefix = prefix[:start].rstrip()
            continue
        line_start = prefix.rfind("\n") + 1
        line = prefix[line_start:].strip()
        if line.startswith("///") or line.startswith("//!"):
            prefix = prefix[:line_start].rstrip()
            continue
        break
    return attributes


def _attribute_start(prefix: str) -> int | None:
    """Return the offset of the `#` opening the trailing `#[...]` group."""
    depth = 0
    for index in range(len(prefix) - 1, -1, -1):
        character = prefix[index]
        if character == "]":
            depth += 1
        elif character == "[":
            depth -= 1
            if depth == 0 and index > 0 and prefix[index - 1] == "#":
                return index - 1
    return None


def inside_any(offset: int, ranges: list[tuple[int, int]]) -> bool:
    """Return whether `offset` lies inside one of `ranges`."""
    return any(start <= offset <= end for start, end in ranges)


def command_prefix(command: str) -> list[str]:
    """Split a recorded command prefix into argv words."""
    import shlex

    try:
        return shlex.split(command)
    except ValueError as error:
        raise VerificationError(f"cannot split command {command!r}: {error}") from error