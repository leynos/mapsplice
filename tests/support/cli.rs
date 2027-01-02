//! Shared fixtures for behavioural CLI tests.

#[path = "workspace.rs"]
mod workspace_support;

pub use workspace_support::{TestResult, Workspace, create_workspace};

pub const TARGET_TWO_PHASES: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n\n",
    "## 2. Phase two\n\n",
    "### 2.1. Step two\n\n",
    "- [ ] 2.1.1. Second task. Requires 2.1.1.\n",
);

pub const TARGET_TWO_TASKS: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
    "- [ ] 1.1.2. Second task. Depends on 1.1.1 and 1.1.2.\n",
);

pub const TARGET_THREE_PHASES: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n\n",
    "## 2. Phase two\n\n",
    "### 2.1. Step two\n\n",
    "- [ ] 2.1.1. Middle task.\n\n",
    "## 3. Phase three\n\n",
    "### 3.1. Step three\n\n",
    "- [ ] 3.1.1. Final task. Requires 3.1.1.\n",
);

/// A task whose body carries a numbered addendum before two unnumbered
/// details.
///
/// Placing the numbered addendum first proves that detail selection skips it:
/// ordinal 1 must resolve to `First obligation`, not the addendum, and the
/// unnumbered count stays 2. A selector that indexed all checkbox children
/// would fail these checks.
pub const TARGET_WITH_DETAILS: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Parent task.\n",
    "  - [ ] 1.1.1.1. Numbered addendum.\n",
    "  - [ ] First obligation.\n",
    "  - [ ] Second obligation.\n",
);

pub const TARGET_COMPLETED_TASK: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [x] 1.1.1. First task.\n",
    "- [ ] 1.1.2. Later task.\n",
);

pub const TARGET_DANGLING_DEPENDENCY: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task. Requires 99.1.1.\n",
);

pub const PHASE_FRAGMENT: &str = concat!(
    "## 9. Inserted phase\n\n",
    "### 9.1. Added step\n\n",
    "- [ ] 9.1.1. Added task. Requires 9.1.1.\n",
);

pub const TASK_FRAGMENT: &str = "- [ ] 9.9.9. Inserted task. Requires 9.9.9.\n";

pub const REPLACEMENT_FRAGMENT: &str = concat!(
    "## 7. Replacement phase A\n\n",
    "### 7.1. Step A\n\n",
    "- [ ] 7.1.1. Replacement task A.\n\n",
    "## 8. Replacement phase B\n\n",
    "### 8.1. Step B\n\n",
    "- [ ] 8.1.1. Replacement task B. Requires 8.1.1.\n",
);

/// Target with an anchor-free `Requires` bullet under task 1.1.2.
///
/// The keyword sits on line 10, column 5, so warnings about it can pin exact
/// source coordinates.
pub const TARGET_ANCHORLESS_CLAUSE: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
    "- [ ] 1.1.2. Second task.\n\n",
    "  - Requires none.\n",
);

/// Target combining an anchor-free clause with a dangling dependency.
pub const TARGET_ANCHORLESS_AND_DANGLING: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task. Requires none.\n",
    "- [ ] 1.1.2. Second task. Requires 99.1.1.\n",
);

/// Task fragment whose summary carries an anchor-free `Requires` clause.
pub const TASK_FRAGMENT_ANCHORLESS: &str = "- [ ] 1.1.1. Inserted task. Requires none.\n";

/// Roadmap whose title carries multibyte text so its character column and
/// byte column diverge, with a citation whose bytes must survive.
pub const TARGET_MULTIBYTE_HANGING_TITLE: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Café résumé naïve façade über piñata Ångström wraps the scope.\n",
    "- [ ] 1.1.2. Second task citing.[^a]\n\n",
    "[^a]: Owned citation definition with its own bytes.\n",
);

/// Roadmap whose wrapped title line ends in CRLF while a later definition and
/// task end in LF, so mixed endings must be retained byte for byte.
pub const TARGET_MIXED_FOOTNOTE_ENDINGS: &str = concat!(
    "# Example\r\n\r\n",
    "## 1. Phase one\r\n\r\n",
    "### 1.1. Step one\r\n\r\n",
    "- [ ] 1.1.1. A wrapped task title that continues keeps the cited reference[^a].\r\n",
    "- [ ] 1.1.2. Second task citing.[^b]\r\n\r\n",
    "[^a]: A citation definition ending in CRLF.\r\n\r\n",
    "[^b]: A second definition ending in LF\n",
    "    with an LF continuation.\n",
);

impl Workspace {
    pub fn read_target(&self) -> TestResult<String> { Ok(self.dir.read_to_string("target.md")?) }
}
