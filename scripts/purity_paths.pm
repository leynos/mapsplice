# Classify qualified roadmap paths that are not `use` declarations.
#
# Copyright (c) 2026 df12 Productions.
#
# SPDX-License-Identifier: MIT
#
# `boundary_use_lines` in `scripts/purity_uses.pm` reads `use` trees, but a
# boundary type can also be named where it is written: a return type such as
# `fn f() -> super::error::Result<()>`, a `$crate::error` in a macro body, or a
# `crate::error::Result` in an expression. Those paths carry the same meaning as
# the import form, so they get the same depth-aware verdict. Every candidate is
# handed to `PurityUses::path_reaches_boundary`, which already understands
# `crate`, `$crate`, `self`, `super`, and the reserved member names; this module
# only locates the paths and computes each one's depth.
#
# The caller passes text that `PurityMask` has already masked, so a path in
# prose or a string literal never reaches here.
package PurityPaths;

use strict;
use warnings;

# `PurityUses` is loaded by the caller before this module; the two are always
# used together, and a `require` here would fail because the file is a path,
# not an installed module name.
our $VERSION = '1.0';

# Rust whitespace, the separators the reference allows between tokens. The
# class lists the UTF-8 byte sequences, not code points, because the scanner is
# byte-oriented and `\x{200E}` would need `use utf8` to match. This covers
# U+0085, U+200E, U+200F, U+2028, and U+2029 alongside the ASCII set.
my $WS = qr{(?:[\x09\x0A\x0B\x0C\x0D\x20]|\xC2\x85|\xE2\x80[\x8E\x8F]|\xE2\x80[\xA8\xA9])};

# Every qualified path whose leading segment can reach the crate root.
#
# Rust whitespace is allowed on both sides of every `::` so
# `super<U+200E>::error` is the same path as `super::error`. The left boundary
# is not a lookbehind: whether a match is a keyword rather than the tail of an
# identifier such as `my_super` is decided after the match, by decoding the
# preceding character and testing it with `PurityUses::is_identifier_material`
# (see `qualified_boundary_lines`), because a byte-class lookbehind cannot tell
# Rust whitespace from identifier material.
my $PATH = qr{
    (?:crate|\$crate|super|self)
    (?:(?:$WS)*::(?:$WS)*(?:r\#)?[A-Za-z_][A-Za-z0-9_]*)+
}x;

# Line numbers (one-based) of qualified boundary paths in masked text.
#
# `$depth` is the file's module depth. Inline `mod` blocks raise it, exactly as
# they do for `use` trees, so `super` inside one resolves against the enclosing
# module. A line is reported at most once, however many paths it holds.
sub qualified_boundary_lines {
    my ($text, $depth) = @_;
    $depth = 0 unless defined $depth;
    my $inline = PurityUses::inline_mod_depths($text);
    my %lines;
    while ($text =~ /$PATH/g) {
        my $at = $-[0];
        # Reject a match that is the tail of a longer identifier, such as
        # `my_super`. The character before it is decoded rather than byte-tested
        # so Rust whitespace there still admits the path.
        my $preceding = PurityUses::preceding_character($text, $at);
        next if PurityUses::is_identifier_material($preceding);
        # Normalize Rust whitespace in the path to ASCII spaces, as the `use`
        # classifier does, so `super<U+200E>::error` resolves its `super` chain
        # the same way `super::error` does.
        (my $path = $&) =~ s/$WS/ /g;
        my $effective_depth = $depth + ($inline->{$at} // 0);
        next unless PurityUses::path_reaches_boundary($path, $effective_depth);
        my $line = 1 + (() = substr($text, 0, $at) =~ /\n/g);
        $lines{$line} = 1;
    }
    return sort { $a <=> $b } keys %lines;
}

1;
