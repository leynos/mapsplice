# Unit tests for `scripts/purity_mask.pm`.
#
# Copyright (c) 2026 df12 Productions.
#
# SPDX-License-Identifier: MIT
#
# These tests exercise the masker directly, where a defect names the lexical
# construct that broke rather than an unrelated import verdict. Each case passes
# source text and asserts what must survive masking: a newline is kept, code
# outside the construct is kept, and the construct's own bytes are spaces.

use strict;
use warnings;
use FindBin qw($Bin);
use lib $Bin;

use Test::More;

require "$Bin/purity_mask.pm";

sub masked {
    my ($source) = @_;
    return PurityMask::mask_text($source);
}

sub is_blank {
    my ($text, $label) = @_;
    my $stripped = $text;
    $stripped =~ s/[ \n]//g;
    is($stripped, q{}, "$label is fully masked");
}

# Assert the span at [$from, $to) of the SOURCE is blank in the masked output.
# Offsets come from the source, so a masker that deleted or moved the opening
# delimiter cannot satisfy the check by shifting the lookup.
sub span_is_blank {
    my ($out, $from, $to, $label) = @_;
    is_blank(substr($out, $from, $to - $from), $label);
}

# A line comment runs to the newline, which must survive.
my $source = "let x = 1; // MapspliceError\nuse std::fmt;\n";
my $out = masked($source);
like($out, qr/use std::fmt;/, "code after a line comment survives");
unlike($out, qr/MapspliceError/, "line comment content is masked");
# Blanking the whole construct, not just its name, is the property that stops a
# partly-masked span from exposing a boundary import; assert it directly, with
# the span located in the source.
span_is_blank($out, index($source, q{//}), index($source, "\n"), "a line comment");
is(scalar(() = $out =~ /\n/g), 2, "line comment keeps the newline");

# A block comment nests, so the inner terminator does not end it.
$source = "/* outer /* inner */ crate::error */\nuse std::fmt;\n";
$out = masked($source);
unlike($out, qr/crate::error/, "nested block comment content is masked");
like($out, qr/use std::fmt;/, "code after a nested block comment survives");
span_is_blank($out, 0, index($source, "\n"), "a nested block comment");

# A raw string closes only at a delimiter with the same hash count.
$source = "let s = r#\"before \" crate::error after\"#;\nuse std::fmt;\n";
$out = masked($source);
unlike($out, qr/crate::error/, "inner quote does not close a hashed raw string");
like($out, qr/use std::fmt;/, "code after a raw string survives");
span_is_blank($out, index($source, q{r#"}), index($source, q{"#}) + 2,
             "a hashed raw string");

$source = "let s = r#\"text \"#; use crate::error;\n";
like(masked($source), qr/use crate::error;/, "an import after a raw string survives");

# A plain string honours escapes.
$source = "let s = \"a \\\" crate::error\";\nuse std::fmt;\n";
$out = masked($source);
unlike($out, qr/crate::error/, "escaped quote stays inside a string");
like($out, qr/use std::fmt;/, "code after a string survives");
span_is_blank($out, index($source, q{"}), rindex($source, q{"}) + 1,
             "a string with an escaped quote");

# A character literal closes after its one character, escaped or not.
for my $literal ("'x'", "'\\n'", "'\\''", "'\\x27'", "'\\u{1F600}'", "'\\u{1_F600}'", "'\"'", "b'x'") {
    $source = "let c = $literal; use crate::error;\n";
    like(masked($source), qr/use crate::error;/, "code after $literal survives");
}

# A plain multibyte character is one character, not one byte. The literals are
# written as raw UTF-8 bytes because this file does not enable `use utf8`.
for my $char ("\xC3\xA9", "\xF0\x9F\x98\x80") {
    $source = "const PAIR: (char, char) = ('$char','\"');\nuse crate::error;\n";
    like(
        masked($source),
        qr/use crate::error;/,
        "code after a multibyte literal survives"
    );
}

# Adjacent literals with no space after the comma: the closing quote of the
# first must not be read as the opening quote of the second.
for my $pair (q{('\'','"')}, q{('\x27','"')}, q{('\u{1_F600}','"')}) {
    $source = "const PAIR: (char, char) = $pair;\nuse crate::error;\n";
    like(masked($source), qr/use crate::error;/, "code after pair $pair survives");
}

# Two lifetimes on one line with code between them: a lifetime has no closing
# quote, so the code after the first must not be masked up to the second.
$source = "fn f<'a>() {} use crate::error; fn g<'b>() {}\n";
like(masked($source), qr/use crate::error;/, "code between lifetimes survives");

# A lifetime has no closing quote, so it is not a character literal.
$source = "fn f<'a>(x: &'a str) -> &'a str { x }\nuse crate::error;\n";
like(masked($source), qr/use crate::error;/, "lifetimes do not mask later code");

# Masking never changes line numbering.
$source = "// one\nlet s = \"two\nthree\";\nuse crate::error;\n";
$out = masked($source);
is(scalar(() = $out =~ /\n/g), 4, "masking preserves every newline");
my @lines = split /\n/, $out, -1;
is($lines[3], "use crate::error;", "the import keeps its line");

# A crate-root `use` tree is judged by depth: a root member is a violation, a
# nested `roadmap::error` is a domain path.
for my $case (
    [q{use crate::error::Result;}, 1],
    [q{use crate::{error};}, 1],
    [q{use crate::{roadmap::Document, error as b};}, 1],
    [q{use crate::*;}, 1],
    [q{use crate as boundary;}, 1],
    [q{use crate::Result;}, 1],
    [q{use crate::{roadmap::{Document, error::RoadmapError}};}, 0],
    [q{use crate::{roadmap::error::RoadmapError};}, 0],
    [q{use crate::roadmap::Document;}, 0],
    [q{use super::roadmap::Document;}, 0],
    ["\xE2\x80\x8Euse crate::{error};", 1],
    ["mod inner {use crate::{error as boundary};}", 1],
    ["macro_rules! m { (\$use:ident) => {} }\nuse crate::{error};", 1],
    ["macro_rules! m { (\$ use:ident) => {} }\nuse crate::{error};", 1],
    ["macro_rules! m { (\$ /* c */ use:ident) => {} }\nuse crate::{error};", 1],
    ["fn use\xC3\xA9() {}\nuse crate::{error};", 1],
    ["mod inner {use crate::roadmap::Document;}", 0],
    ["\xE2\x80\x8Euse crate::roadmap::Document;", 0],
    # `super` is the crate root only after `$depth` steps; these cases run at
    # depth 1, as `src/roadmap/mod.rs` does.
    [q{use super::Result;}, 1, 1],
    [q{use super::*;}, 1, 1],
    [q{use super::super::Result;}, 1, 2],
    [q{use super::error::RoadmapError;}, 0, 2],
    [q{mod inner { use super::error::RoadmapError; }}, 0, 1],
    [q{mod inner { use super::super::error::RoadmapError; }}, 1, 1],
    [q{use {crate::{error}};}, 1],
    [q{use crate::{{error}};}, 1],
    [q{use {crate::roadmap::{error}};}, 0],
    [q{use crate::{erroré};}, 0],
    [q{use crate::{errors};}, 0],
    [q{use {super::error::RoadmapError};}, 1, 1],
    ["macro_rules! m { (use token) => {} }\nuse crate::{error};", 1],
    ["const PAIR: (char, char) = ('\\u{41_41_41_41_41_41_41_41_41_41_41_41_41_41_41_41}','\"');\nuse crate::error::Result;", 1],
) {
    my ($text, $expected, $depth) = @$case;
    # The classifier expects masked text, so mask it as the gate does.
    my @lines = PurityMask::boundary_use_lines(masked($text), $depth // 0);
    is(scalar(@lines), $expected, "boundary use verdict for $text");
}

done_testing();
