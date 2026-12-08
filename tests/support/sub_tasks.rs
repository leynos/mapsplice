//! Shared fixtures and assertions for nested roadmap sub-task tests.

use mapsplice::SubTaskEntry;

/// Render a sub-task vector's numbers as a comma-separated string.
pub fn sub_task_numbers(sub_tasks: &[SubTaskEntry]) -> String {
    sub_tasks
        .iter()
        .map(|sub_task| sub_task.number.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Assert that each marker appears once and in the supplied order.
pub fn assert_render_order(rendered: &str, markers: &[&str]) {
    let positions = markers
        .iter()
        .map(|marker| {
            assert_eq!(
                rendered.matches(marker).count(),
                1,
                "each expected rendered marker should appear exactly once: {marker}\n{rendered}"
            );
            rendered
                .match_indices(*marker)
                .map(|(position, _)| position)
                .next()
                .unwrap_or_default()
        })
        .collect::<Vec<_>>();
    assert!(
        positions
            .iter()
            .zip(positions.iter().skip(1))
            .all(|(previous, next)| previous < next),
        "canonical rendering should preserve mixed child order:\n{rendered}"
    );
}

pub const TARGET_WITH_SUB_TASKS: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Parent task. Requires 1.1.1.1.\n",
    "  - [ ] 1.1.1.1. First sub-task. Requires 1.1.1.\n",
    "  - [x] 1.1.1.2. Second sub-task.\n",
    "- [ ] 1.1.2. Sibling task. Requires 1.1.1.2.\n",
);
