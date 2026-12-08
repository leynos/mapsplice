//! `rstest` coverage for several nested lists and literal numbering.

#[path = "support/assertions.rs"]
mod assertions;
#[path = "support/sub_tasks.rs"]
mod sub_task_support;

use assertions::assert_contains;
use mapsplice::{parse_roadmap_text, render_roadmap};
use rstest::rstest;
use sub_task_support::{assert_render_order, sub_task_numbers};

#[rstest]
fn several_nested_lists_keep_sub_task_ordinals_and_body_order() {
    let roadmap = parse_roadmap_text(concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent.\n",
        "  - Body A.\n",
        "  - [ ] 1.1.1.1. First.\n\n",
        "  Between lists.\n\n",
        "  - Body B.\n",
        "  - [ ] 1.1.1.2. Second.\n",
    ))
    .expect("several nested lists should parse");
    let task = roadmap
        .phases
        .first()
        .and_then(|phase| phase.steps.first())
        .and_then(|step| step.tasks().first())
        .expect("the parent task should parse");

    assert_eq!(
        sub_task_numbers(task.sub_tasks()),
        "1.1.1.1, 1.1.1.2",
        "sub-task ordinals must continue across separate nested lists"
    );
    let rendered = render_roadmap(&roadmap).expect("the roadmap should render");
    assert_render_order(
        &rendered,
        &[
            "Body A.",
            "1.1.1.1. First.",
            "Between lists.",
            "Body B.",
            "1.1.1.2. Second.",
        ],
    );
}

#[rstest]
fn unicode_and_literal_numbered_bullets_remain_body() {
    let roadmap = parse_roadmap_text(concat!(
        "## 1. Phase α\n\n",
        "### 1.1. Step α\n\n",
        "- [ ] 1.1.1. Task α.\n",
        "  - 1.2.3. Literal numbered prose.\n",
        "  - [ ] 1.1.1.1. Sub-task α.\n",
    ))
    .expect("Unicode titles and literal numbered prose should parse");
    let task = roadmap
        .phases
        .first()
        .and_then(|phase| phase.steps.first())
        .and_then(|step| step.tasks().first())
        .expect("the parent task should parse");

    assert_eq!(
        sub_task_numbers(task.sub_tasks()),
        "1.1.1.1",
        "a non-checkbox numbered bullet must not become a sub-task"
    );
    let rendered = render_roadmap(&roadmap).expect("the roadmap should render");
    assert_contains(&rendered, "1.2.3. Literal numbered prose.");
}
