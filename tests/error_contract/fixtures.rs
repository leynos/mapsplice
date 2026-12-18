//! Fixture documents for the public error contract cases.

/// A minimal valid roadmap used by scenarios that need a target document.
pub(crate) const MINIMAL_ROADMAP: &str = concat!(
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
);

/// A phase fragment accepted by append.
pub(crate) const PHASE_FRAGMENT: &str = concat!(
    "## 2. Phase two\n\n",
    "### 2.1. Step two\n\n",
    "- [ ] 2.1.1. Second task.\n",
);

/// A task fragment used to provoke a level mismatch.
pub(crate) const TASK_FRAGMENT: &str = "- [ ] 9.1.1. Task.\n";

/// A roadmap whose task body carries an unresolved dependency.
pub(crate) const DANGLING_TARGET: &str = concat!(
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task. Requires 99.1.1.\n",
);

/// A roadmap whose punctuated task title cannot take an inline link suffix.
///
/// The completion path refuses to place the suffix rather than rewriting the
/// title, which is the fail-closed behaviour under contract.
pub(crate) const UNSAFE_COMPLETION_TARGET: &str = concat!(
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Finish the scope.\n",
);

/// A roadmap whose task owns exactly one unnumbered checkbox detail, so
/// requesting detail 2 is out of range.
pub(crate) const ONE_DETAIL_TARGET: &str = concat!(
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. A task.\n",
    "  - [ ] Unnumbered detail.\n",
);

/// A roadmap rejected during parsing: a numbered checkbox nested under another
/// checkbox detail.
pub(crate) const NESTED_NUMBERED_DETAIL: &str = concat!(
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Parent task.\n",
    "  - [ ] Unnumbered detail.\n",
    "    - [ ] 1.1.1.1. Nested numbered detail.\n",
);

/// The renderer-failure golden fixture.
pub(crate) const RENDER_FAILURE_TARGET: &str =
    include_str!("../fixtures/golden/f5_render_failure_in_place/target.md");
