# Classify Rust `use` trees for the domain-purity gate.
#
# Copyright (c) 2026 df12 Productions.
#
# SPDX-License-Identifier: MIT
#
# The gate rejects a roadmap source that names the crate-root boundary. Most
# shapes are plain patterns, but a `use` tree cannot be one: a brace group may
# nest, and a `super` chain is a violation only when it reaches the crate root.
# This module owns that classification. It reads text that `PurityMask` has
# already masked, so a name in prose or a string never reaches it.
#
# The rules it encodes:
#
# - a crate-root member named `error`, `self`, `Result`, `MapspliceError`, or
#   `ExportError` is a violation, including an alias or a glob that would
#   expose the same names without spelling them;
# - a `super` chain is rooted only when it takes as many steps as the source
#   has modules below the crate root, which is the caller's depth;
# - an inline `mod` block adds a level, so a `super` inside one resolves
#   against the enclosing module;
# - each member of a brace group is judged exactly as its ungrouped spelling.
package PurityUses;

use strict;
use warnings;

our $VERSION = '1.0';

# The boundary names a crate-root path must not bind: the error module, the
# `Result` alias, the two error types, and `self` (the crate root itself).
my %BOUNDARY_MEMBER = map { $_ => 1 } qw(error self Result MapspliceError ExportError);

# The number of `super` steps from a roadmap source's module to the crate root.
#
# `$relative` is the source path relative to `src/roadmap`, so the answer
# depends on the source's place in the tree and never on where the checkout
# lives. A file under `src/roadmap` names a module one level below the roadmap
# module, so it needs one step per directory plus two; a `mod.rs` names its own
# directory's module, so it is one step shallower than a sibling file.
#
# `anchor.rs` is `crate::roadmap::anchor` (depth 2), `ops/mod.rs` is
# `crate::roadmap::ops` (depth 2), and `ops/lookup.rs` is
# `crate::roadmap::ops::lookup` (depth 3).
sub module_depth {
    my ($relative) = @_;
    return 0 unless defined $relative && length $relative;
    my $dirs = () = $relative =~ m{/}g;
    my $is_mod = $relative =~ m{(?:^|/)mod\.rs\z};
    return $dirs + 2 - ($is_mod ? 1 : 0);
}

# Split a brace-group body on commas at depth zero, so a nested group stays one
# member.
sub split_top_level {
    my ($body) = @_;
    my @members;
    my $depth = 0;
    my $current = '';
    for my $ch (split //, $body) {
        if ($ch eq '{') { $depth++; $current .= $ch }
        elsif ($ch eq '}') { $depth--; $current .= $ch }
        elsif ($ch eq ',' && $depth == 0) { push @members, $current; $current = '' }
        else { $current .= $ch }
    }
    push @members, $current;
    return @members;
}

# Consume a path's leading `crate`, `$crate`, `self`, and `super` segments.
#
# `$remaining` is how many `super` steps still separate the current position
# from the crate root, starting at the file's module depth. A `crate::` or
# `$crate::` segment roots the path immediately; `self::` leaves the count
# unchanged, because it names the current module; each `super::` decrements it.
# Returning the count rather than a boolean lets a group member inherit its
# parent's progress, so `super::{super::error}` counts both steps and reaches
# the root exactly as `super::super::error` does.
sub resolve_prefixes {
    my ($path, $remaining) = @_;
    while (1) {
        $path =~ s/^\s+//;
        if ($path =~ /^(?:crate|\$crate)\s*::\s*/) {
            $path =~ s/^(?:crate|\$crate)\s*::\s*//;
            $remaining = 0;
            next;
        }
        if ($path eq 'crate' || $path eq '$crate') {
            $remaining = 0;
            $path = '';
            last;
        }
        if ($path =~ /^(?:crate|\$crate)\s+as\b/) {
            $path =~ s/^(?:crate|\$crate)\s+/as /;
            $remaining = 0;
            last;
        }
        if ($path =~ /^super\s*::\s*/) {
            $path =~ s/^super\s*::\s*//;
            $remaining--;
            next;
        }
        if ($path eq 'super') {
            $remaining--;
            $path = '';
            last;
        }
        if ($path =~ /^super\s+as\b/) {
            $path =~ s/^super\s+/as /;
            $remaining--;
            last;
        }
        # `self::` names the current module, so it does not change the count.
        # A bare `self` is left in place: at the crate root it aliases the root
        # and is caught as a boundary member below.
        if ($path =~ /^self\s*::\s*/) {
            $path =~ s/^self\s*::\s*//;
            next;
        }
        last;
    }
    return ($path, $remaining);
}

# Whether a `use` path reaches the crate-root boundary.
#
# `$path` is one member of a use tree. `$remaining` is how many `super` steps
# still separate it from the crate root; at `<= 0` the path has reached (or
# passed) the root, so its head is a crate-root member. A member may carry its
# own prefix, which re-resolves it against the same count, so a grouped path
# gets the verdict of its flattened spelling. Returns 1 on a violation.
sub path_reaches_boundary {
    my ($path, $remaining) = @_;
    $path =~ s/^\s+|\s+$//g;
    return 0 unless length $path;

    if ($path =~ /^(?:crate|\$crate|self|super)\b/) {
        ($path, $remaining) = resolve_prefixes($path, $remaining);
        $path =~ s/^\s+|\s+$//g;
        return 0 unless length $path;
    }

    # A group after a prefix, or a prefix-free group, is walked member by
    # member under the parent's remaining count.
    if (substr($path, 0, 1) eq '{') {
        my $body = substr($path, 1, length($path) - 2);
        for my $member (split_top_level($body)) {
            return 1 if path_reaches_boundary($member, $remaining);
        }
        return 0;
    }

    return 0 unless $remaining <= 0;
    return 1 if $path =~ /^\*/;
    return 1 if $path =~ /^as\b/;
    # The identifier must end at a separator (end of string, `::`, ` as `, or
    # a group close/comma). A non-ASCII or word byte continues it, so `erroré`
    # is a different name and is not the boundary member `error`.
    my ($head) = $path =~ /^(?:r#)?([A-Za-z_][A-Za-z0-9_]*)(?=$|::|\s|[,}])/;
    return 1 if defined $head && $BOUNDARY_MEMBER{$head};
    return 0;
}

# Decode the character ending just before `$index`, returning its codepoint or
# undef at the start of the text.
sub preceding_character {
    my ($text, $index) = @_;
    return undef if $index <= 0;
    my $i = $index - 1;
    $i-- while $i > 0 && (ord(substr($text, $i, 1)) & 0xC0) == 0x80;
    my $lead = ord(substr($text, $i, 1));
    my $len = $lead < 0x80 ? 1 : $lead >= 0xF0 ? 4 : $lead >= 0xE0 ? 3 : 2;
    return $lead if $len == 1;
    return utf8_decode(substr($text, $i, $len));
}

# Decode raw UTF-8 bytes to a codepoint, or undef when malformed.
sub utf8_decode {
    my ($bytes) = @_;
    my @b = map { ord } split //, $bytes;
    my $lead = shift @b;
    my $cp = $lead < 0x80 ? $lead
           : $lead < 0xE0 ? ($lead & 0x1F)
           : $lead < 0xF0 ? ($lead & 0x0F)
           : ($lead & 0x07);
    for my $cont (@b) {
        return undef unless ($cont & 0xC0) == 0x80;
        $cp = ($cp << 6) | ($cont & 0x3F);
    }
    return $cp;
}

# Whether the character before a `use` keyword makes it part of a longer
# identifier. Rust accepts ASCII whitespace and the Unicode whitespace and
# format characters its reference lists as separators, and every other
# character (including `#` and non-ASCII letters) is identifier material.
my %RUST_WHITESPACE = map { $_ => 1 } (
    0x0009, 0x000A, 0x000B, 0x000C, 0x000D, 0x0020, 0x0085, 0x200E,
    0x200F, 0x2028, 0x2029,
);
sub is_identifier_material {
    my ($cp) = @_;
    return 0 unless defined $cp;
    # Rust whitespace and every ASCII non-identifier character ({, ;, (, etc.)
    # separate tokens. A raw identifier marker also precedes a keyword's
    # identifier form. Everything else, including non-ASCII letters, is
    # identifier material.
    return 0 if $RUST_WHITESPACE{$cp};
    if ($cp < 0x80) {
        my $ch = chr($cp);
        # `$` introduces a macro metavariable such as `$use`, and `#` is the
        # raw-identifier marker; both bind to the name, so neither separates
        # a keyword.
        return 1 if $ch eq '#' || $ch eq '$';
        return 0 unless $ch =~ /[A-Za-z0-9_]/;
    }
    return 1;
}

# The byte width of a codepoint's UTF-8 encoding.
sub char_width {
    my ($cp) = @_;
    return $cp < 0x80 ? 1 : $cp >= 0x10000 ? 4 : $cp >= 0x800 ? 3 : 2;
}

# Whether a codepoint separates tokens as whitespace.
sub is_whitespace {
    my ($cp) = @_;
    return 0 unless defined $cp;
    return 1 if $RUST_WHITESPACE{$cp};
    return $cp < 0x80 && chr($cp) =~ /\s/;
}

# The byte offset just past the last non-whitespace character before `$index`,
# or 0 when the text before it is all whitespace.
sub skip_whitespace_back {
    my ($text, $index) = @_;
    my $i = $index;
    while ($i > 0) {
        my $cp = preceding_character($text, $i);
        return $i unless is_whitespace($cp);
        $i -= char_width($cp);
    }
    return 0;
}

# The codepoint of the last non-whitespace character before `$index`.
sub preceding_significant_character {
    my ($text, $index) = @_;
    my $i = skip_whitespace_back($text, $index);
    return undef if $i <= 0;
    return preceding_character($text, $i);
}

sub character_at {
    my ($text, $index) = @_;
    return undef if $index >= length $text;
    my $lead = ord(substr($text, $index, 1));
    my $len = $lead < 0x80 ? 1 : $lead >= 0xF0 ? 4 : $lead >= 0xE0 ? 3 : 2;
    return $lead if $len == 1;
    return utf8_decode(substr($text, $index, $len));
}

# Whether the code before a `{` ends with an inline `mod` header.
#
# A `mod` name may be a raw identifier (`r#inner`) and may contain non-ASCII
# characters (`éinner`), and Rust token-separating whitespace may sit between
# the keyword and the name. Walking back over whole codepoints handles all of
# that, so `mod r#inner {` opens a module level exactly as `mod inner {` does.
#
# The keyword and the name must be separated by whitespace: without it, `modé`
# is one identifier, not a `mod` declaration of `é`.
sub opens_inline_mod {
    my ($text, $brace) = @_;
    my $name_end = skip_whitespace_back($text, $brace);
    return 0 if $name_end <= 0;
    my $name_start = $name_end;
    while ($name_start > 0) {
        my $previous = preceding_character($text, $name_start);
        last unless is_identifier_material($previous);
        $name_start -= char_width($previous);
    }
    return 0 if $name_start == $name_end;          # no name before the brace
    return 0 if $name_start <= 0;                  # the name reaches the start
    return 0 unless is_whitespace(preceding_character($text, $name_start));
    my $keyword_end = skip_whitespace_back($text, $name_start);
    return 0 if $keyword_end < 3;
    return 0 if substr($text, $keyword_end - 3, 3) ne 'mod';
    # `mod` must be a whole word, so `remod inner {` does not qualify.
    return 0 if is_identifier_material(preceding_character($text, $keyword_end - 3));
    return 1;
}

# Map each byte offset to the number of enclosing inline `mod` blocks. A `mod`
# appears as an identifier followed by an identifier and a brace; its body runs
# to the matching close brace. This is textual, so it assumes balanced braces in
# masked code, which the masker guarantees.
sub inline_mod_depths {
    my ($text) = @_;
    my %depth_at;
    my @opens;
    my $level = 0;
    my $i = 0;
    my $n = length $text;
    while ($i < $n) {
        my $ch = substr($text, $i, 1);
        if ($ch eq '{') {
            my $is_mod = opens_inline_mod($text, $i);
            push @opens, $is_mod ? 1 : 0;
            $level++ if $is_mod;
        } elsif ($ch eq '}') {
            my $was_mod = pop @opens;
            $level-- if $was_mod;
        }
        $depth_at{$i} = $level;
        $i++;
    }
    return \%depth_at;
}

sub boundary_use_lines {
    my ($text, $depth) = @_;
    $depth = 0 unless defined $depth;
    # Inline `mod name { ... }` blocks add a nesting level, so a `super` inside
    # one resolves to the enclosing module rather than the file's module. Track
    # the extra depth by scanning `mod` braces before each candidate.
    my $inline = inline_mod_depths($text);
    my @lines;
    my $offset = 0;
    while (1) {
        my $start = index($text, 'use', $offset);
        last if $start < 0;
        # Require `use` to be a whole word. A non-ASCII character may be
        # identifier material (`éuse`) or Rust whitespace (U+200E), so decode
        # the character before the keyword rather than testing one byte.
        my $before = preceding_character($text, $start);
        my $before_width = defined $before && $before >= 0x80 ? 2 : 1;
        my $before_before = preceding_character($text, $start - $before_width);
        # Scan back to the preceding significant character. Whitespace
        # separates tokens, but it may sit between a macro matcher's `$` and
        # its metavariable name (`$ use`), so the `$` is still binding.
        my $significance = preceding_significant_character($text, $start);
        my $dollar_before = defined $significance && $significance == 0x24;
        # `r#use` is one raw identifier, so a `#` preceded by `r` is not a
        # separator; any other `#` is.
        my $raw_marker = defined $before && $before == 0x23
            && defined $before_before && $before_before == ord('r');
        my $after_cp = character_at($text, $start + 3);
        my $after = defined $after_cp ? $after_cp : undef;
        if ($dollar_before
            || ($raw_marker || is_identifier_material($before) && $before != 0x23)
            || is_identifier_material($after)) {
            $offset = $start + 3;
            next;
        }
        my $semi = index($text, ';', $start);
        last if $semi < 0;
        my $stmt = substr($text, $start + 3, $semi - $start - 3);
        # The scan is byte-oriented, so replace each Rust whitespace code
        # point's UTF-8 byte sequence with a space. A member such as
        # `{<U+200E>error}` is then read as `{ error}`.
        for my $bytes (
            "\x09", "\x0A", "\x0B", "\x0C", "\x0D", "\x20",
            "\xC2\x85", "\xE2\x80\x8E", "\xE2\x80\x8F",
            "\xE2\x80\xA8", "\xE2\x80\xA9",
        ) {
            $stmt =~ s/\Q$bytes\E/ /g;
        }
        $stmt =~ s/\s*::\s*/::/g;
        $stmt =~ s/\s+/ /g;
        $stmt =~ s/^\s+|\s+$//g;
        # A real declaration's path begins with an identifier, `self`, `super`,
        # `crate`, `$crate`, `{`, or `*`. A macro matcher such as `(use)` leaves
        # a statement beginning with punctuation, so it is not a declaration:
        # resume after this token rather than consuming the next real import.
        # A declaration's path is an identifier or group followed by `::`, a
        # terminator, or an alias; a macro matcher such as `(use token)`
        # leaves `token) => {}` first, which has a stray `=>` and no `::`.
        my $looks_declaration =
            $stmt =~ /^(?:[A-Za-z_\x80-\xFF]|\{|\*|\$crate\b)/
            && $stmt !~ /=>/
            && $stmt !~ /\)/;
        unless ($looks_declaration) {
            $offset = $start + 3;
            next;
        }
        # `$depth` counts the `super` steps from this file's module to the
        # crate root, and an inline `mod` adds one per enclosing level, so the
        # classifier resolves every member against the same effective depth.
        my $effective_depth = $depth + ($inline->{$start} // 0);
        if (path_reaches_boundary($stmt, $effective_depth)) {
            my $line = 1 + (() = substr($text, 0, $start) =~ /\n/g);
            push @lines, $line;
        }
        $offset = $semi + 1;
    }
    return @lines;
}

1;
