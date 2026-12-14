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
            # A character literal closes at the next quote after one character.
            # The character is escaped or plain; an escape skips its payload.
            my $j = $i + 1;
            my $closed = 0;
            while ($j < $n) {
                my $d = substr($s, $j, 1);
                if ($d eq "\n") { last }
                if ($d eq q{\\}) {
                    $j++;
                    $j += 2 while $j < $n && substr($s, $j, 2) =~ /^[0-9a-fA-F]{2}$/;
                    $j += 4 if substr($s, $j, 1) eq q{u};
                    $j++ if $j < $n;
                } elsif ($d eq $quote) {
                    $j++;
                    $closed = 1;
                    last;
                } else {
                    $j++;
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
