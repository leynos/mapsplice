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
# type; those two identifiers are guarded on both sides, so `RoadmapError` and
# `ExportErrors` do not match. A written `crate::error` or `crate::Result` path
# is the same reach, because the crate root re-exports both error types and the
# `Result` alias.
#
# Crate-root `use` trees are classified by depth in `scripts/purity_uses.pm`
# rather than by a regex. A brace group may nest, and a pattern cannot tell a
# root-level `error` member from a nested `roadmap::error` one: an earlier
# revision tried, and either missed
# `use crate::{roadmap::Document, error as boundary}` or wrongly rejected the
# valid `use crate::{roadmap::{Document, error::RoadmapError}}`. The scanner
# splits each root group on commas at depth zero and rejects any root member
# whose head is `error`, `self`, `Result`, `MapspliceError`, or `ExportError`.
# It also rejects a crate-root alias (`use crate as boundary;`) and a
# crate-root glob (`use crate::*;`), which would expose the same names without
# spelling them. A nested domain path such as `use crate::roadmap::error::…` is
# accepted. Rust accepts whitespace, including a newline, around a path
# separator and around a `use` path's braces, so the scanner normalizes
# whitespace before classifying.
#
# That is the same name-based breadth the infrastructure shapes already accept:
# an aliased `use boundary::fs;` is caught by the import shape. Matching is
# textual rather than resolved: a path built from separate runtime pieces,
# rather than written literally, is not caught, which is the price of not
# parsing Rust.
#
# The scan runs under `--multiline`. A real `use` may span lines —
# `src/roadmap/render.rs` has one — so a line-at-a-time scan cannot see the
# terminator that separates a member list from the next statement, and would
# miss the multi-line spelling of every shape above; the shapes match across
# newlines, so they do not need the text joined.
#
# Comments and string literals are replaced with spaces before matching, one
# lexical pass that keeps each newline, so prose that names a rejected type does
# not fail the gate and a finding still reports its true source line. A `//`
# inside a string is therefore a string, not the start of a comment. Only code
# fails the gate. What the check guarantees is that a genuine
# `use std::process;` or `crate::error` import cannot land in a production
# domain module without the gate reporting it.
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
# Strip trailing separators so the prefix match below sees one canonical form.
while [[ "${scan_dir}" == */ && "${scan_dir}" != / ]]; do
    scan_dir="${scan_dir%/}"
done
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
# The boundary shapes that are not `use` trees stay as patterns: a written
# `MapspliceError`, `ExportError`, `crate::error`, or `crate::Result` anywhere
# in code. `use` trees are classified by depth in `scripts/purity_uses.pm`
# (`boundary_use_lines`), because a group may nest and a regex cannot tell a
# root-level `error` member from a nested `roadmap::error` one.
w='[[:space:]]'
boundary_names="(^|[^[:alnum:]_])(MapspliceError|ExportError)([^[:alnum:]_]|$)"
boundary_paths="(^|[^[:alnum:]_])crate${w}*::${w}*(r#)?(error|Result)([^[:alnum:]_]|$)"
boundary_errors="${boundary_names}|${boundary_paths}"

pattern="${import}|${qualified}|${build_time}|${process_calls}|${boundary_errors}"

status=0
# Rust accepts whitespace, including a newline, anywhere whitespace may appear
# around `::` and around a `use` path's braces, so the shapes above accept any
# whitespace rather than normalizing the text. Before matching, one lexical pass
# replaces comments and string literals with spaces while keeping every newline:
# a name in prose is not a violation, and masking in a single pass means a `//`
# inside a string cannot start a comment. The masker lives in
# `scripts/purity_mask.pm` and the use-tree classifier in `scripts/purity_uses.pm`;
# neither adds or removes a newline, so each finding reports its true source line.
#
# Each file's masked copy is scanned on standard input; ripgrep then prints
# `LINE:MATCH` without a file name, so the source path is prefixed here.
read -r -a perl_cmd <<<"${PERL:-perl}"
# The lexical rules live in `scripts/purity_mask.pm` and the use-tree rules in
# `scripts/purity_uses.pm`, which `scripts/purity_mask.t` exercises directly.
# Keeping them out of this script means a masking bug is a test failure there
# rather than a review finding here.
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
mask_module="${script_dir}/purity_mask.pm"
uses_module="${script_dir}/purity_uses.pm"
paths_module="${script_dir}/purity_paths.pm"
# The module paths arrive through @ARGV, not interpolated into this source: a
# checkout directory containing a `}` would otherwise close the `q{...}` quote
# early and abort the command before any source is scanned. The `use`-tree
# classifier and the qualified-path classifier each report their own line set,
# joined by a space in one footer line so a single parse recovers both.
mask_command="my (\$module, \$uses, \$paths, \$path, \$relative) = @ARGV; do \$module or die qq{cannot load \$module: \$@ \$!}; do \$uses or die qq{cannot load \$uses: \$@ \$!}; do \$paths or die qq{cannot load \$paths: \$@ \$!}; local \$/; open my \$fh, q{<:raw}, \$path or die qq{cannot read \$path: \$!}; my \$text = <\$fh>; my \$read_error = \$fh->error; die qq{cannot read \$path: \$read_error} if \$read_error; die qq{cannot read \$path: \$!} unless defined \$text; my \$masked = PurityMask::mask_text(\$text); my \$depth = PurityUses::module_depth(\$relative); print \$masked; print qq{\nBOUNDARY_USE_MARKER }, join(q{,}, PurityUses::boundary_use_lines(\$masked, \$depth)), qq{ }, join(q{,}, PurityPaths::qualified_boundary_lines(\$masked, \$depth)), qq{\n}"
# The masked copy is written to a real file, not a process-substitution pipe:
# scan an fd path and ripgrep reports `/dev/fd/63` as the file, losing the source
# name on Linux runners. A per-file temp file keeps the source path in the
# finding. The trap removes the directory on any exit, including a failure.
scan_scratch="$(mktemp -d)"
trap 'rm -rf "${scan_scratch}"' EXIT
# The inventory is one checked write, used for both the non-empty guard and the
# scan, so a failed walk cannot look like a clean tree.
inventory="${scan_scratch}/inventory"
walk_status=0
"${rg_cmd[@]}" --files --glob '*.rs' --glob '!*_tests.rs' "${domain_dir}" \
    > "${inventory}" || walk_status=$?
if [[ "${walk_status}" -ne 0 ]]; then
    echo "failed to list the roadmap domain (rg exit ${walk_status})" >&2
    exit "${walk_status}"
fi
production_scanned="$(wc -l < "${inventory}" | tr -d '[:space:]')"
if [[ "${production_scanned}" -eq 0 ]]; then
    echo "roadmap domain states no production sources to scan: ${domain_dir}" >&2
    exit 1
fi

matched=""
index=0
while IFS= read -r source; do
    index=$((index + 1))
    masked="${scan_scratch}/masked-${index}.rs"
    # The module depth is derived from the source's place under the domain
    # directory, so the checkout's own location cannot change the verdict. A
    # path outside the domain directory would silently scan at depth 0, which
    # is the wrong answer rather than a safe one, so fail the scan instead.
    if [[ "${source}" != "${domain_dir}/"* ]]; then
        echo "scanned source is outside the domain directory: ${source}" >&2
        exit 1
    fi
    relative="${source#"${domain_dir}/"}"
    mask_status=0
    masked_output="$("${perl_cmd[@]}" -e "${mask_command}" "${mask_module}" "${uses_module}" "${paths_module}" "${source}" "${relative}")" || mask_status=$?
    if [[ "${mask_status}" -ne 0 ]]; then
        # An unreadable or unparsable source is a scan failure, not a finding.
        echo "failed to mask ${source} (perl exit ${mask_status})" >&2
        exit "${mask_status}"
    fi
    # The footer is the last line; take only it, so a matcher or masked text
    # that happens to contain the marker cannot split the file early. It holds
    # two comma-separated line sets separated by one space: the `use`-tree
    # findings, then the qualified-path findings.
    last_line="${masked_output##*$'\n'}"
    use_lines=""
    path_lines=""
    if [[ "${last_line}" == BOUNDARY_USE_MARKER* ]]; then
        footer="${last_line#BOUNDARY_USE_MARKER }"
        use_lines="${footer%% *}"
        path_lines="${footer#* }"
        masked_output="${masked_output%$'\n'*}"
    fi
    printf '%s' "${masked_output}" > "${masked}"
    hits="$("${rg_cmd[@]}" -U --multiline --line-number --no-heading --with-filename \
        --color never -e "${pattern}" "${masked}")" || hit_status=$?
    case "${hit_status:-0}" in
        0) matched+="${hits//${masked}/${source}}"$'\n' ;;
        1) ;;
        *) status="${hit_status}" ;;
    esac
    unset hit_status
    for line in ${use_lines//,/ }; do
        matched+="${source}:${line}:crate-root boundary use"$'\n'
    done
    for line in ${path_lines//,/ }; do
        matched+="${source}:${line}:crate-root boundary path"$'\n'
    done
done < "${inventory}"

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
