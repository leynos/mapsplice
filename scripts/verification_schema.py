"""Schema constants shared by the obligation manifest and its validators.

Keeping the result-class map and the required field sets out of the validator
lets the manifest, the linkage checks, and the tests agree on one definition
without importing the validator itself.
"""

from __future__ import annotations

import re

SCHEMA_VERSION = 1
EVIDENCE_ID = re.compile(r"^E-[A-Z0-9-]+$")
WITNESS_ID = re.compile(r"^W-[A-Z0-9-]+$")
MUTATION_ID = re.compile(r"^[a-z][a-z0-9-]+$")

RESULT_CLASSES = {
    "executable_body_refinement": "proven",
    "local_correctness": "proven",
    "cross_stage_preservation": "proven",
    "whole_pipeline_composition": "proven",
    "checked_output": "checked_output",
    "type_enforced": "type_enforced",
    "sampled": "sampled",
    "open": "open",
}

PROOF_FIELDS = (
    "proof_module",
    "proof_include",
    "proof_expansion",
    "shared_body_file",
    "shared_macro",
    "specification_function",
    "ensures_file",
    "ensures_contains",
    "theorems",
)

PROVEN_FIELDS = (
    "executable_file",
    "executable_function",
    "shared_body_file",
    "shared_macro",
    "proof_module",
    "proof_include",
    "proof_expansion",
    "production_module",
    "production_include",
    "production_expansion",
    "production_registration",
    "production_registration_marker",
    "specification_function",
    "ensures_file",
    "ensures_contains",
    "theorems",
    "input_domain",
    "prerequisites",
    "argument_preparation",
    "production_callers",
    "trust_dependencies",
    "witnesses",
    "mutations",
    "evidence",
    "reviewed_by",
    "recorded_result",
)

CATEGORY_FIELDS = {
    "type_enforced": ("type_enforced_by", "input_domain"),
    "checked_output": ("check_description", "input_domain"),
    "sampled": ("input_domain", "prerequisites", "witnesses"),
    "open": ("completion_issue", "description"),
}

RECORDED_RESULTS = {
    "proven": "verified",
    "type_enforced": "type_enforced",
    "checked_output": "checked_output",
    "sampled": "sampled",
    "open": "open",
}
