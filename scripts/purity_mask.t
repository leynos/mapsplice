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
require "$Bin/purity_uses.pm";
require "$Bin/purity_paths.pm";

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
    # A grouped `super` chain gets the verdict of its ungrouped spelling: the
    # group must not decide rooting by where the member sits. At depth 2 a
    # single `super` names the roadmap module, while two reach the crate root.
    [q{use {super::super::error::RoadmapError};}, 1, 2],
    [q{use {super::error::RoadmapError};}, 0, 2],
    [q{use {super::super::super::error::RoadmapError};}, 1, 2],
    # An inline module may be named by a raw or non-ASCII identifier, and Rust
    # whitespace may separate the keyword from the name. Without a separator
    # `modéinner` is one identifier and does not open a module.
    ["mod r#inner { use super::error::RoadmapError; }", 0, 1],
    ["mod \xC3\xA9inner { use super::error::RoadmapError; }", 0, 1],
    ["mod\xE2\x80\x8Einner { use super::error::RoadmapError; }", 0, 1],
    ["mod\xC3\xA9inner { use super::error::RoadmapError; }", 1, 1],
    ["mod r#inner { use super::super::error::RoadmapError; }", 1, 1],
    # A grouped `super` inside an inline module gets the ungrouped verdict.
    ["mod inner { use {super::error::RoadmapError}; }", 0, 1],
    ["mod inner { use {super::super::error::RoadmapError}; }", 1, 1],
    ["remod inner { use super::error::RoadmapError; }", 1, 1],
    # An initial `self` names the current module, so `self::super::` descends
    # from the same place as a bare `super::` chain, and `self::error` stays
    # the domain's own error module.
    [q{use self::super::error::Result;}, 1, 1],
    # Two steps from depth 2 reach the crate root, so the member is rejected; a
    # depth-3 file has a step to spare, so the same chain stays in-domain.
    [q{use self::super::super::error::Result;}, 1, 2],
    [q{use self::super::super::error::Result;}, 0, 3],
    [q{use self::error::RoadmapError;}, 0, 1],
    # A nested group combines each member with the parent path, so
    # `super::{super::error}` reaches the root exactly as the flattened form.
    [q{use super::{super::error::Result};}, 1, 2],
    [q{use super::{error::RoadmapError};}, 0, 2],
    # `$crate` names the defining crate's root inside a macro transcriber.
    [q{macro_rules! m { () => { use $crate::{error as boundary}; } }}, 1, 1],
    [q{macro_rules! m { () => { use $crate::roadmap::{error}; } }}, 0, 1],
    # Rust strips an initial BOM and ignores a leading shebang line, so neither
    # may hide the `use` keyword that follows.
    ["\xEF\xBB\xBFuse crate::{error};", 1, 1],
    ["\xEF\xBB\xBFuse crate::roadmap::Document;", 0, 1],
    ["#!/*\nuse crate::{error};", 1, 1],
    ["#!/*\nuse crate::roadmap::Document;", 0, 1],
    ["#![allow(dead_code)]\nuse crate::{error};", 1, 1],
    ["macro_rules! m { (use token) => {} }\nuse crate::{error};", 1],
    ["const PAIR: (char, char) = ('\\u{41_41_41_41_41_41_41_41_41_41_41_41_41_41_41_41}','\"');\nuse crate::error::Result;", 1],
) {
    my ($text, $expected, $depth) = @$case;
    # The classifier expects masked text, so mask it as the gate does.
    my @lines = PurityUses::boundary_use_lines(masked($text), $depth // 0);
    is(scalar(@lines), $expected, "boundary use verdict for $text");
}

# Module depth comes from the source's place under `src/roadmap`, so it must not
# depend on the checkout's own location. A `mod.rs` names its directory's
# module, so it is one step shallower than a sibling file.
for my $case (
    ["anchor.rs", 2],
    ["mod.rs", 1],
    ["ops/lookup.rs", 3],
    ["ops/mod.rs", 2],
    ["ops/continuity/mod.rs", 3],
) {
    my ($relative, $expected) = @$case;
    is(PurityUses::module_depth($relative), $expected,
       "module depth of src/roadmap/$relative");
}

# A qualified path outside a `use` declaration gets the same depth-aware verdict
# as the import form, because it names the same boundary type.
for my $case (
    [q{fn f() -> super::error::Result<()> { Ok(()) }}, 1],
    [q{fn f() -> super::error::Result<()> { Ok(()) }}, 0, 2],
    [q{fn f() { let _ = crate::error::Result::Ok(()); }}, 1, 1],
    [q{fn f() { let _ = $crate::error::X; }}, 1, 1],
    [q{fn f() -> super::roadmap::Document { todo!() }}, 0, 1],
    [q{fn f() -> crate::roadmap::error::RoadmapError { todo!() }}, 0, 1],
    # Rust whitespace, here U+200E and U+0085, may separate `super` and `::`.
    ["fn f() -> super\xE2\x80\x8E::error::Result<()> { Ok(()) }", 1, 1],
    ["fn f() -> super\xC2\x85::error::Result { todo!() }", 1, 1],
    # Rust whitespace immediately before the leading segment must not read as
    # identifier material, or the path is missed.
    ["fn f() -> \xE2\x80\x8Esuper::error::Result<()> { Ok(()) }", 1, 1],
    ["fn f() -> \xC2\x85super::error::Result { todo!() }", 1, 1],
    # A leading segment glued to an identifier is not the keyword: `my_super`.
    [q{fn f() -> my_super::error::Result { todo!() }}, 0, 1],
) {
    my ($text, $expected, $depth) = @$case;
    my @lines = PurityPaths::qualified_boundary_lines(masked($text), $depth // 0);
    is(scalar(@lines), $expected, "qualified path verdict for $text");
}

done_testing();
