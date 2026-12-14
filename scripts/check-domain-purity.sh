#!/usr/bin/env bash
# Verify that the roadmap domain reaches no infrastructure.
#
# The roadmap domain owns the Markdown model, the splice, and the rendering.
# Whatever reads a file, reads an environment variable, or walks the filesystem
# belongs to an adapter that calls the domain, never to the domain itself. That
# is what keeps the dependency direction inward: a domain module naming
# `std::fs` or `std::env` would have to change when the host changed, and any
# proof about it would be a proof about the host.
#
# The gate exists because the rule is otherwise invisible. Nothing in the
# compiler stops a `use std::env;` from landing in `src/roadmap`, and the
# temptation is concrete: the resolved kernel is spliced with a macro, and the
# obvious way to locate a file for `include!` is `env!("CARGO_MANIFEST_DIR")`.
# An earlier revision of this repository did exactly that, which is why the
# check is a gate rather than a note in a style guide.
#
# Five shapes are matched, and the import shape is deliberately structural
# rather than a model of Rust's use-tree grammar. An earlier revision modelled
# that grammar — one alternative for a plain declaration, another for a brace
# group — and the model was defeated three times by forms it did not enumerate:
# first `use std::{fs};`, then `use std::{fs as files};` (the alias hid the call
# site from the module-path alternative too), and then
# `use std::{fmt::{self, Display}, fs as files};`, where an *inner* brace made
# the group alternative's single `\{[^}]*` run stop before `fs`. Each fix added
# an alternative and each was defeated again, because every brace group is a
# fresh opportunity to nest.
#
# So the import shape no longer models braces at all. It asks only whether the
# infrastructure name appears in a `use` statement as a whole path segment, and
# whether that statement is still open — the name is guarded on both sides
# (`(^|[^alnum_])` before, `(::|[,;}]|$)` after) so a longer identifier such as
# `fs_helpers`, `paths`, `processes`, or `env_vars` is not a segment and does
# not match. Nesting depth, aliasing, member order, and the root spelling all
# stop mattering, because none of them is represented. The shape is also
# root-agnostic, so `use crate::fs;` is caught alongside `use std::fs;`: the
# dependency is on infrastructure, not on which root names it.
#
# Matching is not anchored to the crate root, so `use foo::fs;` also matches. That
# is the same breadth the `qualified` alternative already has, where
# `crate::roadmap::path::Route` matches on the `path` segment without knowing
# where the road map keeps its own modules. The gate is therefore name-based
# rather than resolution-based, which is the conservative direction and the
# price of not modelling: `src/roadmap` defines no module named after an
# infrastructure crate today, so nothing legitimate is caught today, but a
# future roadmap module that shadowed one of those names would be. That is
# recorded as a known limit rather than left implicit.
#
# A module path or call is matched wherever it appears, so a path qualified in
# place rather than imported is caught too.
#
# The fifth shape enforces error ownership. The roadmap domain returns its own
# `RoadmapError`; the crate-wide command error and the export-contract error
# belong to the boundaries that convert them. A domain module that names
# `MapspliceError` or `ExportError` has reached outward for an adapter-facing
# type, and `crate::error` reaches the module that defines both of them. The
# identifiers are guarded on both sides so a longer name such as
# `RoadmapError`, `MapspliceErrorKind`, or `ExportErrors` is not a match. A
# `use crate::{ error::..., ... }` reaches the same module, so two more
# alternatives match `error` as a first-level member of the group (with or
# without a preceding member), including a bare or renamed import such as
# `use crate::{error};` or `use crate::{error as boundary};`. The first-member
# alternative stops at a brace, so the common
# `use crate::{ roadmap::{ error::... } }` grouping is not caught. The
# later-member alternative scans the whole open statement, so it also catches
# `use crate::{ roadmap::{ RoadmapResult }, error as boundary }`; the
# conservative cost is that a nested `roadmap::error` following another nested
# member can match too. Aliasing the crate root is also rejected, in the plain
# form (`use crate as boundary;`) and in the grouped form wherever `self` sits
# (`use crate::{self as boundary};` or
# `use crate::{roadmap::RoadmapDocument, self as boundary};`), because the
# alias can reach `crate::error` without naming it. Rust accepts whitespace
# around the path separator, so the scanned text is normalized before matching:
# every run of whitespace becomes one space and every `::` loses its surrounding
# whitespace. A spaced `use crate :: error as boundary;`,
# `use crate::{error :: Result};`, or `use crate :: { self as root };` is
# therefore the same import and is rejected too, without a spaced variant of
# each shape.
# That is the same name-based breadth the infrastructure shapes already accept:
# an aliased `use boundary::fs;` is caught by the import shape. Matching is
# textual rather than resolved: a path spelled as a string or built from
# separate pieces is not caught, which is the price of not parsing Rust.
#
# The scan runs under `--multiline` on the normalized text. A real `use` may
# span lines — `src/roadmap/render.rs` has one — so a line-at-a-time scan cannot
# see the terminator that separates a member list from the next statement, and
# would miss the multi-line spelling of every shape above. Normalization joins
# a `::` split across lines and collapses horizontal whitespace, so a
# multi-line `use` matches the same shapes as a single-line one.
#
# Comments and string literals are replaced with spaces before matching, so
# prose that names a rejected type does not fail the gate. Only code does.
# What the check guarantees is that a genuine `use std::process;` or
# `crate::error` import cannot land in a production domain module without the
# gate reporting it.
#
# Test files are exempt by name, because `src/roadmap/render_tests.rs` drives
# the rendering path through the built binary and legitimately names
# `std::process`. The exemption is by file rather than by region so that no
# brace count has to be trusted; a file is test-only or it is production, with
# nothing in between for a scan to get wrong.
#
# Usage: check-domain-purity.sh [SCAN_DIR]
#
# Exit status:
#   0  no roadmap source reaches infrastructure or an adapter-facing error
#   1  a roadmap source does, or no source was scanned
#   *  a file, tool, or ripgrep failure is propagated
set -euo pipefail

read -r -a rg_cmd <<<"${RG:-rg}"
scan_dir="${1:-.}"
domain_dir="${scan_dir}/src/roadmap"

if [[ ! -d "${domain_dir}" ]]; then
    echo "roadmap domain directory is missing: ${domain_dir}" >&2
    exit 1
fi

# Infrastructure a domain module must not name: the crates that reach outside
# the process, and the build-time functions that read the build environment.
infrastructure='fs|path|io|process|env|net|thread'

visibility='(pub(\([^)]*\))?[[:space:]]+)?'
# The infrastructure name as a whole path segment anywhere inside an open `use`
# statement. The leading optional group consumes any prefix without reaching the
# name's own leading character, so the preceding guard sees a real boundary; the
# optional alias absorbs `fs as files`; the trailing group is the terminator,
# either a further segment (`fs::read`) or the end of the statement, where `$`
# covers a `use` whose terminator is not on the same line as the name.
import="^[[:space:]]*${visibility}use([^;]*[^[:alnum:]_])?(${infrastructure})([[:space:]]+as[[:space:]]+[[:alnum:]_]+)?[[:space:]]*(::([[:space:]]*[,;}])?|[,;}]|\$)"
qualified="(^|[^[:alnum:]_])(std::|crate::|self::|super::)?(${infrastructure})::"
build_time='include_str!|include_bytes!|option_env!|(^|[^[:alnum:]_])env!'
process_calls='(^|[^[:alnum:]_])(current_dir|current_exe|std::env::args)[[:space:]]*\('
# The text is whitespace-normalized before matching (see the scan below), so a
# path separator is exactly `::` and a `use` keyword is followed by one space.
# Normalizing beats enumerating spaces in each shape: `use crate :: error`,
# `error :: Result`, and `crate :: { self as root }` all reduce to one spelling.
first_error_member='use crate::\{ *error(::| as [[:alnum:]_]+| *[,}])'
later_error_member='use crate::\{[^;]*, *error(::| as [[:alnum:]_]+| *[,}])'
first_self_member='use crate::\{ *self( as [[:alnum:]_]+)? *[,}]'
later_self_member='use crate::\{[^;]*, *self( as [[:alnum:]_]+)? *[,}]'
boundary_errors="(^|[^[:alnum:]_])(MapspliceError|ExportError)([^[:alnum:]_]|$)|(^|[^[:alnum:]_])crate::error([^[:alnum:]_]|$)|use crate as [[:alnum:]_]+|${first_error_member}|${later_error_member}|${first_self_member}|${later_self_member}"

pattern="${import}|${qualified}|${build_time}|${process_calls}|${boundary_errors}"

production_scanned="$("${rg_cmd[@]}" --files \
    --glob '*.rs' --glob '!*_tests.rs' "${domain_dir}" | wc -l | tr -d '[:space:]')"
if [[ "${production_scanned}" -eq 0 ]]; then
    echo "roadmap domain states no production sources to scan: ${domain_dir}" >&2
    exit 1
fi

status=0
# Rust accepts whitespace, including a newline, anywhere whitespace may appear
# around `::` and around a `use` path's braces. Enumerating those spellings
# failed four times in review, so each file is normalized before matching:
#
# 1. Comments and string literals are replaced with spaces, keeping their
#    newlines. That is new behaviour: a domain comment that mentions
#    `MapspliceError` no longer trips the gate on its own, which is the honest
#    reading of a rule about code. The header's warning about prose is updated
#    to match.
# 2. Whitespace between the two halves of `::` is joined, so a separator split
#    across lines becomes `::` on the first line.
# 3. Runs of whitespace collapse to one space, and the trailing indentation of
#    each line is dropped.
# 4. Blank lines are removed. Because step 3 never removes a line that holds
#    text, a finding's normalized line number is still the source line number.
#
# Each file's normalized copy is scanned on standard input; ripgrep then prints
# `LINE:MATCH` without a file name, so the source path is prefixed here.
read -r -a perl_cmd <<<"${PERL:-perl}"
# Horizontal whitespace only: newlines are preserved so a finding's line number
# stays the source line number. The one exception is a `::` split across lines,
# whose joining newline is removed; the finding is then reported on the line
# holding the first half of the path.
normalize_script='
    s{(//[^\n]*|/\*.*?\*/)}{ my $m = $1; $m =~ s/[^\n]/ /g; $m }gse;
    s{("(?:\\.|[^"\\])*")}{ my $m = $1; $m =~ s/[^\n]/ /g; $m }gse;
    s/[ \t]*\n[ \t]*(?=::)//g;
    s/[ \t]*::[ \t]*/::/g;
    s/[ \t]+/ /g;
    s/^ //mg;
'
matched=""
while IFS= read -r source; do
    hits="$("${rg_cmd[@]}" -U --multiline --line-number --no-heading --color never \
        -e "${pattern}" <("${perl_cmd[@]}" -0777 -pe "${normalize_script}" "${source}"))" || hit_status=$?
    case "${hit_status:-0}" in
        0) matched+="${source}:${hits}"$'\n' ;;
        1) ;;
        *) status="${hit_status}" ;;
    esac
    unset hit_status
done < <("${rg_cmd[@]}" --files --glob '*.rs' --glob '!*_tests.rs' "${domain_dir}")

case "${status}" in
    0) ;;
    1) ;;
    *)
        echo "failed to scan the roadmap domain for infrastructure (rg exit ${status})" >&2
        exit "${status}"
        ;;
esac

# A finding is a file, a line, and the matched text. Only the file and line are
# printed, so the message is short and the reader can open the location.
findings="$(printf '%s' "${matched}" | sed -E 's/^([^:]+:[0-9]+):.*/\1/')"
if [[ -n "${matched}" ]]; then
    printf '%s\n' "${findings}" >&2
    echo "roadmap domain must not reach infrastructure or adapter-facing error types; move the access to an adapter" >&2
    exit 1
fi
