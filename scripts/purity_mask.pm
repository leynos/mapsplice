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
#
# Classifying the masked `use` trees is a separate concern; see
# `scripts/purity_uses.pm`, which this module does not load.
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
    # Rust strips one initial U+FEFF (the UTF-8 BOM) before tokenizing, so the
    # scanner blanks it rather than skipping it: a BOM left in place before
    # `use` would read as identifier material and hide the keyword.
    if (substr($s, 0, 3) eq "\xEF\xBB\xBF") {
        blank(\$out, 0, 3);
        $i = 3;
    }
    # A leading `#!` not followed by `[` is a shebang: Rust ignores the whole
    # first line, so a `#!/*` there must not start a block comment that would
    # swallow the rest of the file.
    if (substr($s, $i, 2) eq q{#!} && substr($s, $i + 2, 1) ne q{[}) {
        my $end = index($s, "\n", $i);
        $end = $n if $end < 0;
        blank(\$out, $i, $end);
        $i = $end;
    }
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

1;
