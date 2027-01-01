.PHONY: help all clean test build release lint lint-clippy lint-whitaker fmt check-fmt markdownfmt \
	markdownlint markdownlint-paths nixie typecheck test-workflow-contracts \
	spelling interrogate install-build-tools check-build-tools check-ripgrep \
	check-markdown-tools check-verification-ledger check-verification-manifest \
	check-domain-purity check-prover-tools \
	verus-install verus verus-selftest verus-mutation verus-mutation-all \
	verus-mutation-controls

# A composite gate must not overlap its Cargo invocations under `make -j`.
.NOTPARALLEL:


TARGET ?= mapsplice

CARGO ?= cargo
# The manifest gate and the Verus outcomes classifier are standard-library
# Python 3.11+ programs. `make lint` runs before the workflow-contract uv setup
# in CI, so this is the system interpreter rather than a uv-managed one.
PYTHON ?= python3
VERIFICATION_GATE ?= $(PYTHON) -I scripts/verification_gate.py
VERUS_CLASSIFY_TIMEOUT ?= 900
# A mutation control compiles the exported copy from cold, so its Cargo timeout
# is wider than the proof timeout. Raise either value on a slower host.
VERUS_MUTATION_TIMEOUT_VERUS ?= 900
VERUS_MUTATION_TIMEOUT_CARGO ?= 1800
WHITAKER ?= whitaker
WHITAKER_PACKAGES ?= mapsplice
WHITAKER_LIBRARY ?= whitaker_suite
WHITAKER_ENV = RUSTFLAGS="-D warnings" CARGO_UNSTABLE_CODEGEN_BACKEND=true \
	CARGO_PROFILE_DEV_CODEGEN_BACKEND=llvm CARGO_PROFILE_TEST_CODEGEN_BACKEND=llvm
BUILD_TOOLS_PREFIX ?= $(HOME)/.local
BUILD_JOBS ?=
RUST_FLAGS ?=
RUST_FLAGS := -D warnings $(RUST_FLAGS)
# Cargo selects one rustflags source. Recipe-level RUSTFLAGS therefore repeat
# the auto-discovered development flags as well as the warning policy.
HOST_OS := $(shell uname -s)
HOST_ARCH := $(shell uname -m)
# Cargo only has committed `mold` linker routes for these Linux targets. Parse
# command-line, environment and --config target selectors. Conflicting input
# fails closed so an uncertain effective target never receives the ELF linker.
SUPPORTED_LINKER_TARGETS = x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu
CARGO_CONFIG_BUILD_TARGET := $(shell python3 scripts/resolve-cargo-build-target.py 2>&1)
ifeq ($(origin .SHELLSTATUS),undefined)
$(error GNU Make 4.2 or later is required (found $(MAKE_VERSION)); use gmake on macOS)
endif
ifneq ($(.SHELLSTATUS),0)
CARGO_CONFIG_BUILD_TARGET := $(error $(CARGO_CONFIG_BUILD_TARGET))
endif
targets_from_words = $(if $(strip $(1)),$(if $(filter --target,$(firstword $(1))),$(word 2,$(1)) $(call targets_from_words,$(wordlist 3,$(words $(1)),$(1))),$(if $(filter --target=%,$(firstword $(1))),$(patsubst --target=%,%,$(firstword $(1))) $(call targets_from_words,$(wordlist 2,$(words $(1)),$(1))),$(call targets_from_words,$(wordlist 2,$(words $(1)),$(1))))))
config_targets_from_words = $(if $(strip $(1)),$(if $(filter --config,$(firstword $(1))),$(patsubst build.target=%,%,$(filter build.target=%,$(word 2,$(1)))) $(call config_targets_from_words,$(wordlist 3,$(words $(1)),$(1))),$(if $(filter --config=build.target=%,$(firstword $(1))),$(patsubst --config=build.target=%,%,$(firstword $(1))) $(call config_targets_from_words,$(wordlist 2,$(words $(1)),$(1))),$(call config_targets_from_words,$(wordlist 2,$(words $(1)),$(1))))))
target_input_present = $(strip $(filter --target --target=%,$(1)) $(filter --config=build.target=%,$(1)) $(call config_targets_from_words,$(1)) $(CARGO_BUILD_TARGET) $(CARGO_CONFIG_BUILD_TARGET))
requested_targets = $(strip $(call targets_from_words,$(1)) $(call config_targets_from_words,$(1)) $(CARGO_BUILD_TARGET) $(CARGO_CONFIG_BUILD_TARGET))
native_linker_flag = $(if $(filter Linux,$(HOST_OS)),$(if $(filter x86_64 aarch64,$(HOST_ARCH)),-Clink-arg=-fuse-ld=mold))
linker_flag_for = $(if $(call target_input_present,$(1)),$(if $(filter 1,$(words $(sort $(call requested_targets,$(1))))),$(if $(filter $(SUPPORTED_LINKER_TARGETS),$(call requested_targets,$(1))),-Clink-arg=-fuse-ld=mold)),$(native_linker_flag))
# The gate recipes restate the development flags as variables rather than a
# function call, so each assignment stays statically readable. Where a target
# is requested, only the supported Linux triples keep the `mold` linker.
GATE_RUSTFLAGS_BASE = $(RUST_FLAGS) -Zthreads=8 $(if $(call target_input_present,$(empty)),$(call linker_flag_for,$(empty)),$(if $(filter Linux,$(HOST_OS)),$(if $(filter x86_64 aarch64,$(HOST_ARCH)),-Clink-arg=-fuse-ld=mold)))
GATE_RUSTFLAGS_TEST = $(RUST_FLAGS) -Zthreads=8 $(if $(call target_input_present,$(TEST_FLAGS)),$(call linker_flag_for,$(TEST_FLAGS)),$(if $(filter Linux,$(HOST_OS)),$(if $(filter x86_64 aarch64,$(HOST_ARCH)),-Clink-arg=-fuse-ld=mold)))
GATE_RUSTFLAGS_CARGO = $(RUST_FLAGS) -Zthreads=8 $(if $(call target_input_present,$(CARGO_FLAGS)),$(call linker_flag_for,$(CARGO_FLAGS)),$(if $(filter Linux,$(HOST_OS)),$(if $(filter x86_64 aarch64,$(HOST_ARCH)),-Clink-arg=-fuse-ld=mold)))
GATE_RUSTFLAGS_CLIPPY = $(RUST_FLAGS) -Zthreads=8 $(if $(call target_input_present,$(CLIPPY_FLAGS)),$(call linker_flag_for,$(CLIPPY_FLAGS)),$(if $(filter Linux,$(HOST_OS)),$(if $(filter x86_64 aarch64,$(HOST_ARCH)),-Clink-arg=-fuse-ld=mold)))
empty :=
space := $(empty) $(empty)
unit_separator := $(shell printf '\037')
encode_rust_flags = $(subst $(space),$(unit_separator),$(strip $(1)))
# Keep caller policy flags, but remove only development-owned arguments before
# selecting a route. This prevents a caller's encoded Rust flags from leaking
# Cranelift, the parallel frontend, or `mold` into release and verification.
filter_encoded_rust_flags = $$(bash -c 'set -euo pipefail; encoded=$${CARGO_ENCODED_RUSTFLAGS-}; separator=$$(printf "\\037"); arguments=(); if [[ -n $$encoded ]]; then IFS=$$separator read -r -a arguments <<< "$$encoded"; fi; pending=; kept=(); for current in "$${arguments[@]}"; do if [[ -n $$pending ]]; then case "$$pending:$$current" in -Z:threads=8|-Z:codegen-backend=cranelift|-C:link-arg=-fuse-ld=mold) pending=; continue;; *) kept+=("$$pending"); pending=;; esac; fi; case $$current in -Z|-C) pending=$$current;; -Zthreads=8|-Zcodegen-backend=cranelift|-Clink-arg=-fuse-ld=mold) ;; *) kept+=("$$current");; esac; done; if [[ -n $$pending ]]; then kept+=("$$pending"); fi; (IFS=$$separator; printf "%s" "$${kept[*]}")')
append_filtered_encoded_rust_flags = $$(filtered=$(call filter_encoded_rust_flags); if [ -n "$$filtered" ]; then printf '%s$(unit_separator)%s' "$$filtered" "$(call encode_rust_flags,$(1))"; else printf '%s' "$(call encode_rust_flags,$(1))"; fi)
RUSTDOC_FLAGS ?=
override RUSTDOC_FLAGS := --cfg docsrs -D warnings $(RUSTDOC_FLAGS)
CARGO_FLAGS ?= --workspace --all-targets --all-features
CLIPPY_FLAGS ?= $(CARGO_FLAGS) -- $(RUST_FLAGS)
TEST_FLAGS ?= $(CARGO_FLAGS)
# What the nested-build warm-up builds with: CARGO_FLAGS, the build shape every
# cargo gate here shares (packages, features, profile, target), without
# `--all-targets`, which would select every test target. Build options belong in
# CARGO_FLAGS. TEST_FLAGS only selects tests (a name, `--`), and a selection must
# not reach the warm-up: it would fail it or select nothing.
WARM_FLAGS ?= $(filter-out --all-targets,$(CARGO_FLAGS))
NEXTTEST_CMD := nextest run --no-tests pass
TEST_CMD := $(if $(shell $(CARGO) nextest --version 2>/dev/null),$(NEXTTEST_CMD),test)
CARGO_FMT_WORKSPACE_FLAG := $(if $(shell $(CARGO) fmt --help 2>/dev/null | grep -q -- '--workspace' && echo yes),--workspace,--all)
JQ ?= jq
DOC_TEST_TARGETS ?= $(shell if command -v $(JQ) >/dev/null 2>&1; then $(CARGO) metadata --no-deps --format-version 1 2>/dev/null | $(JQ) -r 'any(.packages[].targets[]; (.kind | index("lib")) or (.kind | index("proc-macro")))' 2>/dev/null; else echo jq-missing; fi)
MDLINT ?= markdownlint-cli2
MARKDOWN_TEST_TOOLS ?= mdtablefix markdownlint-cli2
MDTABLEFIX_REQUIRED_VERSION ?=
MARKDOWNLINT_CLI2_REQUIRED_VERSION ?=
# Git selection includes tracked and unignored untracked Markdown, including
# documents before they are staged. Fixture data with intentionally unusual
# Markdown is stored as .txt so it is not mistaken for maintainable prose.
# Both modes need mdtablefix 0.6.0 or later; CI pins the installed binary.
MDTABLEFIX ?= mdtablefix
MDTABLEFIX_SELECT = --git --include-untracked
MDTABLEFIX_RULES = --wrap --renumber --breaks --ellipsis --fences
MDFIX ?= $(MDTABLEFIX)
MARKDOWN_PATHS ?=
MARKDOWN_FORMAT_FLAGS ?= $(MDTABLEFIX_RULES) --in-place
MERMAN ?= merman-cli
NIXIE_RENDERER_THREADS ?= 1
NIXIE_MAX_CONCURRENCY ?= 1
NIXIE_FLAGS ?= -j $(NIXIE_MAX_CONCURRENCY)
NIXIE_PATHS ?= $(shell git ls-files '*.md')
# Every uv call goes through the vendored helper, which cleans the environment,
# uses the global uv cache, runs offline first and goes online at most once. See
# https://github.com/leynos/shared-actions/tree/main/uv_gate for the contract.
# Called directly: typos-config-builder at a release tag, which the spelling
# baseline requires.
UV_GATE ?= python3 scripts/uv_gate.py
UV ?= uv
# The helper finds uv on PATH, so a caller's UV=/path/to/uv is honoured by putting
# that uv's directory first on PATH for every recipe.
export PATH := $(if $(findstring /,$(UV)),$(patsubst %/,%,$(dir $(UV))):)$(PATH)
TYPOS_CONFIG_BUILDER_VERSION ?= v0.1.3
TYPOS_CONFIG_BUILDER = $(UV) tool run --python 3.14 --from \
	"git+https://github.com/leynos/typos-config-builder.git@$(TYPOS_CONFIG_BUILDER_VERSION)" \
	typos-config-builder
RG ?= rg
# `rust-prover-tools` is pinned to a commit, not a release: it resolves the
# Verus download, checksum, and invocation, and CI must get the same runner the
# proofs were developed against. `uvx` runs it from a cached environment.
PROVER_TOOLS ?= $(UV_GATE) tool --from git+https://github.com/leynos/rust-prover-tools@$(shell cat tools/rust-prover-tools/REF) -- prover-tools
# The pinned Verus release refuses to run under a rustup-managed toolchain
# override, and this repository pins `nightly-2026-03-26` in
# `rust-toolchain.toml`. The override is cleared for the proof run only; cargo
# builds keep the repository toolchain.
#
# The pinned Verus release uses the solver at `VERUS_Z3_PATH`, which is where
# `install-prover-tools` in CI and `make verus-install` locally both put it.
# `verus` and `verus-selftest` install no prover: CI installs through the shared
# action, and a developer runs `make verus-install` once. `verus run` still
# ensures the Rust toolchain Verus builds with, through `rustup`.
VERUS_Z3_PATH ?= $(CURDIR)/.verus/z3/z3
VERUS_RUN ?= env -u RUSTUP_TOOLCHAIN VERUS_Z3_PATH="$(VERUS_Z3_PATH)" $(PROVER_TOOLS) verus run --repo-root . --no-install-missing

define require_markdown_paths
$(if $(strip $(MARKDOWN_PATHS)),,$(error set MARKDOWN_PATHS='docs/users-guide.md [more.md...]'))
endef

define require_markdown_in_place
$(if $(filter --in-place,$(MARKDOWN_FORMAT_FLAGS)),,$(error set MARKDOWN_FORMAT_FLAGS with --in-place for markdownfmt))
endef

build: target/debug/$(TARGET) ## Build debug binary
release: target/release/$(TARGET) ## Build release binary

all: check-fmt lint typecheck test spelling ## Perform a comprehensive check of code and prose

clean: ## Remove build artefacts
	$(CARGO) clean

test: check-build-tools ## Run tests with warnings treated as errors
	@if [ "$(DOC_TEST_TARGETS)" = "jq-missing" ]; then \
		echo "error: jq is required to detect doctest-capable packages; install jq or set DOC_TEST_TARGETS=true/false" >&2; \
		exit 2; \
	fi
	CARGO_ENCODED_RUSTFLAGS="$(call append_filtered_encoded_rust_flags,$(GATE_RUSTFLAGS_TEST))" RUSTFLAGS="$(GATE_RUSTFLAGS_TEST)" $(CARGO) fetch --locked
	# Pay for the nested builds before the timed run: build the test binaries
	# under the run's own flags, then run the trybuild binary once, because a plain
	# `--no-run` leaves trybuild's own build tree (<target>/tests/trybuild) empty.
	CARGO_ENCODED_RUSTFLAGS="$(call append_filtered_encoded_rust_flags,$(GATE_RUSTFLAGS_TEST))" RUSTFLAGS="$(GATE_RUSTFLAGS_TEST)" $(CARGO) test --no-run --all-targets $(WARM_FLAGS) $(BUILD_JOBS)
	CARGO_ENCODED_RUSTFLAGS="$(call append_filtered_encoded_rust_flags,$(GATE_RUSTFLAGS_TEST))" RUSTFLAGS="$(GATE_RUSTFLAGS_TEST)" $(CARGO) test --test compile_time $(WARM_FLAGS) $(BUILD_JOBS)
	CARGO_ENCODED_RUSTFLAGS="$(call append_filtered_encoded_rust_flags,$(GATE_RUSTFLAGS_TEST))" RUSTFLAGS="$(GATE_RUSTFLAGS_TEST)" $(CARGO) $(TEST_CMD) $(TEST_FLAGS) $(BUILD_JOBS)
ifeq ($(DOC_TEST_TARGETS),true)
	CARGO_ENCODED_RUSTFLAGS="$(call append_filtered_encoded_rust_flags,$(GATE_RUSTFLAGS_BASE))" RUSTFLAGS="$(GATE_RUSTFLAGS_BASE)" RUSTDOCFLAGS="$(RUSTDOC_FLAGS)" $(CARGO) test --doc --workspace --all-features
endif

test-workflow-contracts: ## Validate the mutation-testing caller contract
	uv run --with 'pytest>=8' --with 'pyyaml>=6' --with 'hypothesis>=6' pytest tests/workflow_contracts -q

target/debug/$(TARGET): | check-build-tools ## Build the development binary
	CARGO_ENCODED_RUSTFLAGS="$(call append_filtered_encoded_rust_flags,$(GATE_RUSTFLAGS_BASE))" RUSTFLAGS="$(GATE_RUSTFLAGS_BASE)" $(CARGO) build $(BUILD_JOBS) --bin $(TARGET)

target/release/$(TARGET): ## Build the production binary with LLVM
	CARGO_ENCODED_RUSTFLAGS="$(call append_filtered_encoded_rust_flags,$(RUST_FLAGS))" RUSTFLAGS="$(RUST_FLAGS)" CARGO_PROFILE_RELEASE_CODEGEN_BACKEND=llvm \
		$(CARGO) build $(BUILD_JOBS) --release --bin $(TARGET)

lint: check-verification-ledger check-verification-manifest check-domain-purity lint-clippy lint-whitaker yamllint actionlint ## Run Clippy, then the Whitaker Dylint suite

lint-clippy: check-build-tools ## Check Rust documentation and run Clippy
	CARGO_ENCODED_RUSTFLAGS="$(call append_filtered_encoded_rust_flags,$(GATE_RUSTFLAGS_BASE))" RUSTFLAGS="$(GATE_RUSTFLAGS_BASE)" RUSTDOCFLAGS="$(RUSTDOC_FLAGS)" $(CARGO) doc --workspace --no-deps
	CARGO_ENCODED_RUSTFLAGS="$(call append_filtered_encoded_rust_flags,$(GATE_RUSTFLAGS_CLIPPY))" RUSTFLAGS="$(GATE_RUSTFLAGS_CLIPPY)" $(CARGO) clippy $(CLIPPY_FLAGS)

# Whitaker uses its installer-managed toolchain. A warnings-only RUSTFLAGS
# assignment keeps its route separate from the parallel development frontend
# and linker; explicit profile overrides also reject inherited backend input.
#
# Select the suite library by name rather than with `--all`. The suite already
# registers every lint it publishes, while `--all` loads whatever else the
# installer staged beside it. Whitaker installer v0.2.11 prunes staged
# libraries by a compiled-in crate list that predates newer lints, so a rolling
# bundle can leave a standalone copy of a lint the suite also registers;
# loading both trips rustc's duplicate-lint assertion before any workspace
# crate compiles. leynos/whitaker#565 tracks the installer fix, after which
# this selector can return to `--all`.
lint-whitaker: ## Run the rolling Whitaker suite over every workspace package
	unset CARGO_ENCODED_RUSTFLAGS; $(WHITAKER_ENV) $(WHITAKER) --lib $(WHITAKER_LIBRARY) $(foreach package,$(WHITAKER_PACKAGES),--package $(package)) -- $(CARGO_FLAGS)

typecheck: check-build-tools ## Type-check without building
	CARGO_ENCODED_RUSTFLAGS="$(call append_filtered_encoded_rust_flags,$(GATE_RUSTFLAGS_CARGO))" RUSTFLAGS="$(GATE_RUSTFLAGS_CARGO)" $(CARGO) check $(CARGO_FLAGS)

install-build-tools: ## Install the pinned nightly and Linux linker
	@bash scripts/install-build-tools.sh

check-build-tools: ## Check the development compiler and linker prerequisites
	@bash scripts/check-build-tools.sh

fmt: ## Format Rust and Markdown sources
	$(CARGO) fmt $(CARGO_FMT_WORKSPACE_FLAG)
	$(MDTABLEFIX) --in-place $(MDTABLEFIX_SELECT) $(MDTABLEFIX_RULES)
	$(MDLINT) --fix "**/*.md"

check-fmt: ## Verify formatting
	$(CARGO) fmt $(CARGO_FMT_WORKSPACE_FLAG) -- --check
	$(MDTABLEFIX) --check $(MDTABLEFIX_SELECT) $(MDTABLEFIX_RULES)

markdownfmt: ## Format Markdown files listed in MARKDOWN_PATHS
	$(call require_markdown_paths)
	$(call require_markdown_in_place)
	$(MDFIX) $(MARKDOWN_FORMAT_FLAGS) $(MARKDOWN_PATHS)
	$(MDLINT) --fix --no-globs -- $(MARKDOWN_PATHS)

markdownlint: ## Lint Markdown files
	$(MDLINT) '**/*.md'

spelling: ## Enforce en-GB-oxendict spelling
	$(TYPOS_CONFIG_BUILDER) gate --repository . --scope all

# Interrogate scans each target recursively, subject to its default exclusions
# (check a new file against the verbose report). Add a new Python directory to
# the targets.
INTERROGATE_VERSION ?= 1.7.0
INTERROGATE_TARGETS ?= scripts tests
# Level 2 prints a MISSED row per undocumented definition, which the
# `interrogate` target fails on: the rounded percentage alone passes a lone gap.
INTERROGATE_FLAGS ?= -vv --no-color --ext pyi --fail-under 100
INTERROGATE = $(UV_GATE) tool --python 3.13 --from 'interrogate==$(INTERROGATE_VERSION)' -- interrogate

# CI runs this target after its uv setup step, since the Rust lint job has no
# uv. `grep` reads the whole report, so an early exit cannot break the pipe.
interrogate: ## Enforce complete Python docstring coverage
	@report="$$($(INTERROGATE) $(INTERROGATE_FLAGS) $(INTERROGATE_TARGETS))"; \
	  status=$$?; \
	  printf '%s\n' "$$report"; \
	  test "$$status" -eq 0 || exit "$$status"; \
	  found=0; \
	  printf '%s\n' "$$report" | grep '| *MISSED *|' >/dev/null || found=$$?; \
	  if test "$$found" -ne 1; then \
	    printf '%s\n' 'interrogate: undocumented definitions remain (or the MISSED check failed); see above' >&2; \
	    exit 1; \
	  fi

markdownlint-paths: ## Lint Markdown files listed in MARKDOWN_PATHS
	$(call require_markdown_paths)
	$(MDLINT) --no-globs -- $(MARKDOWN_PATHS)

check-ripgrep: ## Verify ripgrep is available
	@command -v "$(firstword $(RG))" >/dev/null 2>&1 || { \
		echo "ripgrep (rg) is required for the verification-ledger and domain-purity checks" >&2; \
		exit 1; \
	}

check-markdown-tools: ## Verify formatters used by the golden round-trip tests
	@MARKDOWN_TEST_TOOLS='$(MARKDOWN_TEST_TOOLS)' \
		MDTABLEFIX_REQUIRED_VERSION='$(MDTABLEFIX_REQUIRED_VERSION)' \
		MARKDOWNLINT_CLI2_REQUIRED_VERSION='$(MARKDOWNLINT_CLI2_REQUIRED_VERSION)' \
		bash scripts/check-markdown-tools.sh

check-verification-ledger: check-ripgrep ## Verify verification-ledger symbols exist
	@RG='$(RG)' scripts/check-verification-ledger.sh .

check-verification-manifest: ## Verify the obligation manifest and production linkage
	$(VERIFICATION_GATE) check-manifest

check-domain-purity: check-ripgrep ## Verify the roadmap domain reaches no infrastructure
	@command -v $${PERL:-perl} >/dev/null 2>&1 || { \
		echo "perl is required by the domain-purity masker" >&2; \
		exit 1; \
	}
	@$${PERL:-perl} scripts/purity_mask.t
	@RG='$(RG)' scripts/check-domain-purity.sh .

check-prover-tools: ## Verify the configured prover-tools runner is available
	@command -v "$(firstword $(PROVER_TOOLS))" >/dev/null 2>&1$(if $(findstring $(UV_GATE),$(PROVER_TOOLS)), && command -v "$(UV)" >/dev/null 2>&1 && test -f "$(lastword $(UV_GATE))") || { \
		echo "prover-tools runner ($(firstword $(PROVER_TOOLS))) is required for Verus verification" >&2; \
		exit 1; \
	}

verus-install: check-prover-tools ## Install the pinned Verus release and Z3 solver for local runs
	$(PROVER_TOOLS) verus install --repo-root .
	$(PROVER_TOOLS) z3 install --repo-root . --install-dir .verus/z3 --cache-dir .verus/z3-archive

verus: check-prover-tools ## Verify the production-used Verus proof entry point
	$(VERIFICATION_GATE) classify --expect verified --module verus/lib.rs \
		--timeout $(VERUS_CLASSIFY_TIMEOUT) -- $(VERUS_RUN) --proof-file verus/lib.rs

# The controls mutate only a production-used shared body in a temporary
# `git archive` copy and require the verifier, then the production witnesses,
# to reject the defect. They install no prover, like the targets above, and
# they are deliberately not dependencies of `make verus`: a full run needs a
# Cargo build as well as a verifier, so CI invokes them explicitly.
# `verus-mutation-controls` is the scoped continuous-integration set;
# `verus-mutation` keeps the source-span controls available by hand, and
# `verus-mutation-all` runs every registered mutation.
verus-mutation-controls: check-prover-tools ## Confirm the mandatory production-body mutation is rejected
	@VERUS_RUN='$(VERUS_RUN)' CARGO='$(CARGO)' \
		$(VERIFICATION_GATE) mutate --mandatory \
		--timeout-verus $(VERUS_MUTATION_TIMEOUT_VERUS) \
		--timeout-cargo $(VERUS_MUTATION_TIMEOUT_CARGO)

verus-mutation: check-prover-tools ## Confirm the source-span body mutations are rejected
	@VERUS_RUN='$(VERUS_RUN)' CARGO='$(CARGO)' \
		$(VERIFICATION_GATE) mutate \
		--id source-span-cr-terminator-dropped \
		--id source-span-return-index-advanced \
		--timeout-verus $(VERUS_MUTATION_TIMEOUT_VERUS) \
		--timeout-cargo $(VERUS_MUTATION_TIMEOUT_CARGO)

verus-mutation-all: check-prover-tools ## Confirm every manifest mutation is rejected
	@VERUS_RUN='$(VERUS_RUN)' CARGO='$(CARGO)' $(VERIFICATION_GATE) mutate --all \
		--timeout-verus $(VERUS_MUTATION_TIMEOUT_VERUS) \
		--timeout-cargo $(VERUS_MUTATION_TIMEOUT_CARGO)

verus-selftest: check-prover-tools ## Confirm Verus rejects the deliberately false smoke proof
	$(VERIFICATION_GATE) classify --expect expected_rejection --module verus/smoke.rs \
		--obligation smoke_must_fail --timeout $(VERUS_CLASSIFY_TIMEOUT) -- \
		$(VERUS_RUN) --proof-file verus/smoke.rs

nixie: ## Validate Mermaid diagrams
	set -e; artefacts_dir="$$(mktemp -d)"; trap 'rm -rf "$$artefacts_dir"' EXIT; \
	for path in $(NIXIE_PATHS); do \
		RAYON_NUM_THREADS="$(NIXIE_RENDERER_THREADS)" $(MERMAN) batch $(NIXIE_FLAGS) \
			-o "$$(mktemp -d "$$artefacts_dir/XXXXXX")" "$$path"; \
	done

help: ## Show available targets
	@grep -E '^[a-zA-Z_-]+:.*?##' $(MAKEFILE_LIST) | \
	awk 'BEGIN {FS=":"; printf "Available targets:\n"} {printf "  %-20s %s\n", $$1, $$2}'

YAMLLINT ?= yamllint
ACTIONLINT ?= actionlint

.PHONY: yamllint actionlint

# yamllint reads `.yamllint.yml`, which extends `.yamllint-estate.yml`, and
# resolves that path against the current directory, so run it from the root.
yamllint: SHELL := bash
yamllint: .SHELLFLAGS := -eo pipefail -c
yamllint: ## Lint every tracked YAML file strictly
	git ls-files -z '*.yml' '*.yaml' | xargs -0 -r $(YAMLLINT) --strict --

actionlint: ## Lint the GitHub Actions workflows (and their shell scripts when ShellCheck is on PATH)
	$(ACTIONLINT)
