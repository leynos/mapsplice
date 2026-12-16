# Mask Rust comments and literals for the domain-purity gate.
#
# Copyright (c) 2026 df12 Productions.
#
# SPDX-License-Identifier: MIT
#
# The gate matches textual patterns against source, so prose and string content
# must be blanked first or a name in a comment would fail the build. This module
# is the one place that knows Rust's lexical rules for comments and literals:
#
# - line comments run to the end of the line;
# - block comments nest, so depth is tracked;
# - raw strings close only at a delimiter repeating the opening hash count;
# - strings honour backslash escapes;
# - character literals are an opening quote, one escaped or plain character,
#   and a closing quote, so a lifetime (`'a`, which never closes) is untouched.
#
# Masking replaces bytes with spaces but never with a newline, so a reported
# line is always the source line.
package PurityMask;

use strict;
use warnings;

our $VERSION = '1.0';

sub blank {
    my ($out, $from, $to) = @_;
    substr($$out, $from, $to - $from) =~ s/[^\n]/ /g;
}

sub mask_text {
    my ($s) = @_;
    my $out = $s;
    my $n = length $s;
    my $i = 0;
    my $quote = chr(39);
    while ($i < $n) {
        my $c = substr($s, $i, 1);
        if ($c eq q{/} && substr($s, $i + 1, 1) eq q{/}) {
            my $end = index($s, "\n", $i);
            $end = $n if $end < 0;
            blank(\$out, $i, $end);
            $i = $end;
        } elsif ($c eq q{/} && substr($s, $i + 1, 1) eq q{*}) {
            my ($depth, $j) = (1, $i + 2);
            while ($j < $n && $depth > 0) {
                if (substr($s, $j, 2) eq q{/*}) { $depth++; $j += 2 }
                elsif (substr($s, $j, 2) eq q{*/}) { $depth--; $j += 2 }
                else { $j++ }
            }
            blank(\$out, $i, $j);
            $i = $j;
        } elsif ($c eq q{r} && substr($s, $i + 1, 1) =~ /^[#"]$/) {
            my $j = $i + 1;
            my $hashes = 0;
            while (substr($s, $j, 1) eq q{#}) { $hashes++; $j++ }
            if (substr($s, $j, 1) eq q{"}) {
                my $close = q{"} . (q{#} x $hashes);
                my $end = index($s, $close, $j + 1);
                $end = $n if $end < 0;
                $end += length $close;
                blank(\$out, $i, $end);
                $i = $end;
            } else {
                $i++;
            }
        } elsif ($c eq q{"}) {
            my $j = $i + 1;
            while ($j < $n) {
                my $d = substr($s, $j, 1);
                if ($d eq q{\\}) { $j += 2 }
                elsif ($d eq q{"}) { $j++; last }
                else { $j++ }
            }
            blank(\$out, $i, $j);
            $i = $j;
        } elsif ($c eq $quote) {
            # A character literal is a quote, at most one character, and a
            # quote. The one character is plain or an escape, and an escape has
            # a known width, so the closing quote sits at one of a few offsets.
            # A lifetime has no closing quote within one character, so it never
            # matches and the code between two lifetimes is never masked.
            my $j = $i + 1;
            my $closed = 0;
            if ($j < $n) {
                my $d = substr($s, $j, 1);
                if ($d eq q{\\}) {
                    # Locate the closing brace of a braced escape without a
                    # fixed window: an escape's body may be arbitrarily long
                    # (underscores between hex digits are permitted).
                    my $rest = substr($s, $j + 1, 2);
                    if ($rest =~ /^u\{/) {
                        my $close = index($s, '}', $j + 3);
                        $j = ($close < 0 ? $n : $close + 1);
                    } else {
                        my $rest = substr($s, $j + 1, 3);
                        my $width = 1;
                        if ($rest =~ /^x([0-9a-fA-F]{2})/) { $width = 3 }
                        elsif ($rest =~ /^[0-9a-fA-F]{2}/) { $width = 2 }
                        $j += 1 + $width;
                    }
                } elsif ($d ne "\n" && $d ne $quote) {
                    # Advance over the whole UTF-8 character, not one byte: the
                    # closing quote follows the character, so stopping inside a
                    # multibyte sequence would miss it and let the scanner read
                    # the comma and the next literal as this one.
                    my $bytes = ord($d) < 0x80 ? 1
                              : ord($d) >= 0xF0 ? 4
                              : ord($d) >= 0xE0 ? 3
                              : 2;
                    $j += $bytes;
                }
                if ($j < $n && substr($s, $j, 1) eq $quote) {
                    $j++;
                    $closed = 1;
                }
            }
            if ($closed) {
                blank(\$out, $i, $j);
                $i = $j;
            } else {
                $i++;
            }
        } else {
            $i++;
        }
    }
    return $out;
}

# The boundary names a crate-root path must not bind: the error module, the
# `Result` alias, the two error types, and `self` (the crate root itself).
my %BOUNDARY_MEMBER = map { $_ => 1 } qw(error self Result MapspliceError ExportError);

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

# Whether a `use` path reaches the crate-root boundary.
#
# `$path` is one member of a use tree, already whitespace-normalized. `$rooted`
# says the path already starts at the crate root. A relative member may carry
# its own `crate`/`super` prefix, which re-roots it. Returns 1 on a violation.
sub path_reaches_boundary {
    my ($path, $rooted) = @_;
    $path =~ s/^\s+|\s+$//g;
    return 0 unless length $path;

    # A leading `crate` roots the path; a leading `super` is relative and only
    # re-roots when the caller already rooted it (roadmap-root `super`).
    if ($path =~ /^crate\b/) {
        $rooted = 1;
        $path =~ s/^crate\s*::\s*//;
        $path =~ s/^crate\s+/as /;
    } elsif ($path =~ /^super\b/ && $rooted) {
        $path =~ s/^super\s*::\s*//;
        $path = 'as' if $path eq 'super';
        $path =~ s/^super\s+/as /;
    }
    $path =~ s/^\s+|\s+$//g;
    return 0 unless length $path;

    # A group after a prefix, or a prefix-free group, is walked member by
    # member under the prefix's root state. A member that starts with `super`
    # is rooted here (the caller supplied the file's inline-module depth), so
    # `use {super::error::RoadmapError}` matches its ungrouped form.
    if (substr($path, 0, 1) eq '{') {
        my $body = substr($path, 1, length($path) - 2);
        for my $member (split_top_level($body)) {
            (my $trimmed = $member) =~ s/^\s+|\s+$//g;
            my $member_rooted = $rooted;
            if ($trimmed =~ /^super\b/) {
                # The caller passes depth via $rooted already; count one super
                # as the file's relationship, then let this member's own
                # prefixes be handled recursively.
                $member_rooted = 1;
            }
            return 1 if path_reaches_boundary($member, $member_rooted);
        }
        return 0;
    }

    return 0 unless $rooted;
    return 1 if $path =~ /^\*/;
    return 1 if $path =~ /^as\b/;
    # The identifier must end at a separator (end of string, `::`, ` as `, or
    # a group close/comma). A non-ASCII or word byte continues it, so `erroré`
    # is a different name and is not the boundary member `error`.
    my ($head) = $path =~ /^(?:r#)?([A-Za-z_][A-Za-z0-9_]*)(?=$|::|\s|[,}])/;
    return 1 if defined $head && $BOUNDARY_MEMBER{$head};
    return 0;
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

# Decode the character starting at `$index`, or undef at the end of the text.
# Return the codepoint of the last non-whitespace character before `$index`.
sub preceding_significant_character {
    my ($text, $index) = @_;
    my $i = $index;
    while ($i > 0) {
        my $cp = preceding_character($text, $i);
        return undef unless defined $cp;
        return $cp unless $RUST_WHITESPACE{$cp} || ($cp < 0x80 && chr($cp) =~ /\s/);
        $i -= $cp < 0x80 ? 1 : ($cp >= 0x10000 ? 4 : $cp >= 0x800 ? 3 : 2);
    }
    return undef;
}

sub character_at {
    my ($text, $index) = @_;
    return undef if $index >= length $text;
    my $lead = ord(substr($text, $index, 1));
    my $len = $lead < 0x80 ? 1 : $lead >= 0xF0 ? 4 : $lead >= 0xE0 ? 3 : 2;
    return $lead if $len == 1;
    return utf8_decode(substr($text, $index, $len));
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
            # Is this brace opened by `mod <name>`? Look back for `mod name`.
            my $before = substr($text, 0, $i);
            my $is_mod = $before =~ /\bmod\s+[A-Za-z_]\w*\s*$/;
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
        my $before_before = preceding_character($text, $start - (defined $before && $before >= 0x80 ? 2 : 1));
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
        # `crate`, `{`, or `*`. A macro matcher such as `(use)` leaves a
        # statement that begins with punctuation, so it is not a declaration:
        # resume after this token rather than consuming the next real import.
        # A declaration's path is an identifier or group followed by `::`, a
        # terminator, or an alias; a macro matcher such as `(use token)`
        # leaves `token) => {}` first, which has a stray `=>` and no `::`.
        my $looks_declaration =
            $stmt =~ /^(?:[A-Za-z_\x80-\xFF]|\{|\*)/
            && $stmt !~ /=>/
            && $stmt !~ /\)/;
        unless ($looks_declaration) {
            $offset = $start + 3;
            next;
        }
        # `$depth` is the number of `super` steps from this file's module to
        # the crate root. Count the leading `super` segments; the path is
        # rooted only when the chain reaches the root. A glob is left
        # unclassified, because it may be a parent-module glob inside an inline
        # `mod`; the written boundary names it would expose are still caught
        # when spelled.
        my $effective_depth = $depth + ($inline->{$start} // 0);
        my $steps = 0;
        while ($stmt =~ s/^super\s*::\s*//) { $steps++ }
        if ($stmt eq 'super') { $steps++; $stmt = '' }
        elsif ($stmt =~ /^super\s+/) { $steps++; $stmt =~ s/^super\s+/as / }
        my $rooted = ($steps >= $effective_depth) ? 1 : 0;
        $stmt =~ s/^\s+|\s+$//g;
        if (path_reaches_boundary($stmt, $rooted)) {
            my $line = 1 + (() = substr($text, 0, $start) =~ /\n/g);
            push @lines, $line;
        }
        $offset = $semi + 1;
    }
    return @lines;
}

1;
