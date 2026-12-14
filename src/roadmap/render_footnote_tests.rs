//! Round-trip rendering of GFM footnote references and definitions.
//!
//! A citation is content, not structure: the renderer must return the exact
//! source it was given, whatever marker spelling or definition placement the
//! author used. These cases keep that promise separate from the general
//! renderer suite so both modules stay within the repository's file-size limit.

use rstest::rstest;

use super::render_roadmap;
use crate::roadmap::parse_roadmap;

/// Footnote references and definitions survive a parse/render round trip at
/// every position the grammar accepts them.
#[rstest]
#[case::task_title_and_trailing_definition(concat!(
    "# Roadmap\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Cited task.[^1]\n\n",
    "[^1]: Background reference.\n",
))]
#[case::phase_and_step_titles(concat!(
    "# Roadmap\n\n",
    "## 1. Cited phase.[^1]\n\n",
    "### 1.1. Cited step.[^2]\n\n",
    "- [ ] 1.1.1. Task.\n\n",
    "[^1]: Phase note.\n\n",
    "[^2]: Step note.\n",
))]
#[case::task_body_and_indented_definition(concat!(
    "# Roadmap\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Task.[^1]\n\n",
    "  A cited body sentence.[^2]\n\n",
    "  [^2]: Definition owned by the task.\n",
))]
#[case::worded_label(concat!(
    "# Roadmap\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Cites a source.[^background]\n\n",
    "[^background]: A worded reference.\n",
))]
fn footnote_citations_round_trip_byte_exact(#[case] source: &str) {
    let roadmap = parse_roadmap(source).expect("a cited roadmap should parse");

    let rendered = render_roadmap(&roadmap).expect("a cited roadmap should render");

    assert_eq!(
        rendered, source,
        "citations must survive rendering byte for byte"
    );
}
