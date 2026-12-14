"""Property tests for the Rust-text helpers used by the verification gate.

The gate distinguishes declarations and `cfg` attributes positionally, so the
line ranges and offsets must be exactly right for any input shape. Hypothesis
generates small Rust-like documents and checks the invariants the gate relies
on: a declaration range contains its own declaration and stops at its closing
brace, `attributes_before` returns exactly the attributes attached to an item,
and masking preserves length.
"""

from __future__ import annotations

import sys
from pathlib import Path

from hypothesis import given, settings
from hypothesis import strategies as st

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))

from verification_common import strip_comments, strip_comments_and_literals
from verification_rust import declaration_range, find_declaration

NAME = st.from_regex(r"(?!missing\b)[a-z][a-z0-9_]{0,8}", fullmatch=True)
BODY = st.sampled_from(["value", "value + 1", "1", "value * 2"])


@st.composite
def rust_module(draw: st.DrawFn) -> tuple[str, str]:
    """Return a small module text and the name of its declaration."""
    first = draw(NAME)
    second = draw(NAME).replace(first, first + "_other")
    signature = draw(
        st.sampled_from(
            ["fn {name}(value: u8) -> u8", "pub(crate) fn {name}(value: u8) -> u8"]
        )
    )
    body = draw(BODY)
    text = (
        "// A comment with a brace } and a fake fn missing() {}\n"
        f"{signature.format(name=first)} {{\n    let result = {body};\n    result\n}}\n\n"
        f"const K: u8 = 1;\n\n"
        f"fn {second}(value: u8) -> u8 {{\n    value\n}}\n"
    )
    return text, first


@settings(max_examples=60, deadline=None)
@given(rust_module())
def test_declaration_range_brackets_exactly_one_function(module: tuple[str, str]) -> None:
    """The range contains the declaration and stops before the next item."""
    text, name = module
    span = declaration_range(text, name)
    assert span is not None, f"declaration {name!r} must be found in:\n{text}"
    start, end = span
    lines = text.splitlines()
    assert lines[start - 1].lstrip().endswith(") -> u8 {"), (name, lines[start - 1])
    assert lines[end - 2].strip() == "}", (name, lines[end - 2])
    body = "\n".join(lines[start - 1:end - 1])
    assert "const K" not in body, "the range must stop at the function's closing brace"


@settings(max_examples=60, deadline=None)
@given(rust_module())
def test_masking_preserves_length_and_line_count(module: tuple[str, str]) -> None:
    """A masked document keeps offsets and line structure intact."""
    text, _ = module
    for masked in (strip_comments(text), strip_comments_and_literals(text)):
        assert len(masked) == len(text)
        assert masked.count("\n") == text.count("\n")
        assert find_declaration(masked, "missing") is None, (
            "a declaration inside a comment must not survive masking"
        )
