"""Rust-text helpers shared by the verification gates.

The gate is not a Rust parser, but it needs a few structural facts: where a
function declaration starts and ends, which attributes are attached to an
item, and where a `keyword { ... }` block closes. The helpers here preserve
byte offsets so a diagnostic can name a line in the real file, and they assume
the caller has already blanked comments and literals where appropriate.
"""

from __future__ import annotations

import re

DECLARATION_VISIBILITY = r"(?:pub(?:\([^)]*\))?\s+)?"
DECLARATION_QUALIFIERS = r"(?:(?:const|async|unsafe|proof|spec|open|closed|axiom)\s+)*"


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


def inside_any(offset: int, ranges: list[tuple[int, int]]) -> bool:
    """Return whether `offset` lies inside one of `ranges`."""
    return any(start <= offset <= end for start, end in ranges)


def declaration_pattern(name: str) -> re.Pattern[str]:
    """Return a line-anchored pattern matching a declaration of `name`."""
    return re.compile(
        rf"^[ \t]*{DECLARATION_VISIBILITY}{DECLARATION_QUALIFIERS}"
        rf"fn\s+{re.escape(name)}\s*(?:<[^>]*>)?\s*[<(]",
        re.MULTILINE,
    )


def declaration_boundary_pattern() -> re.Pattern[str]:
    """Return a line-anchored pattern matching any function declaration.

    The name fragment is deliberately not escaped: this pattern finds the next
    declaration that ends a function's range, so escaping it would match only
    the literal text `[A-Za-z0-9_]+`.
    """
    return re.compile(
        rf"^[ \t]*{DECLARATION_VISIBILITY}{DECLARATION_QUALIFIERS}"
        r"fn\s+[A-Za-z0-9_]+(?:\s*(?:<[^>]*>)?\s*[<(]|$)",
        re.MULTILINE,
    )


def find_declaration(text: str, name: str) -> re.Match[str] | None:
    """Return the first declaration match for `name` in `text`."""
    return declaration_pattern(name).search(text)


def declaration_range(text: str, name: str) -> tuple[int, int] | None:
    """Return the one-based `(start_line, end_line_exclusive)` of `name`.

    The range ends after the declaration's own closing brace when one can be
    found, so a `const`, `struct` or `impl` that follows it is outside the
    range. A declaration whose body cannot be located falls back to the next
    line-initial declaration, which keeps a malformed fixture diagnosable.
    """
    match = find_declaration(text, name)
    if match is None:
        return None
    lines = text.splitlines()
    start = text.count("\n", 0, match.start()) + 1
    opening = _body_opening(text, match.end())
    if opening is not None:
        closing = _matching_brace(text, opening)
        if closing is not None:
            return start, text.count("\n", 0, closing) + 2
    pattern = declaration_boundary_pattern()
    end = len(lines) + 1
    for index in range(start + 1, len(lines) + 1):
        if pattern.match(lines[index - 1]):
            end = index
            break
    return start, end


def _body_opening(text: str, offset: int) -> int | None:
    """Return the `{` that opens the declaration body after `offset`."""
    depth = 0
    for index in range(offset, len(text)):
        character = text[index]
        if character == "(":
            depth += 1
        elif character == ")":
            depth = max(0, depth - 1)
        elif character == "{" and depth == 0:
            return index
        elif character == ";" and depth == 0:
            return None
    return None


def _matching_brace(text: str, opening: int) -> int | None:
    """Return the `}` matching the `{` at `opening`."""
    depth = 0
    for index in range(opening, len(text)):
        if text[index] == "{":
            depth += 1
        elif text[index] == "}":
            depth -= 1
            if depth == 0:
                return index
    return None


def line_of_offset(text: str, offset: int) -> int:
    """Return the one-based line containing `offset`."""
    return text.count("\n", 0, offset) + 1


def attribute_preceding(text: str, name: str) -> set[str]:
    """Return the attribute names immediately preceding the declaration of `name`."""
    match = find_declaration(text, name)
    if match is None:
        return set()
    return attributes_before(text, match.start())


def attributes_before(text: str, offset: int) -> set[str]:
    """Return the attribute names immediately preceding `offset`.

    Attributes may span several lines, as an `#[rstest]` case does, so the
    scan walks backwards over a bracket-balanced `#[...]` group rather than
    matching one line at a time.
    """
    prefix = text[:offset].rstrip()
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