//! Shared assertions for nested roadmap sub-task tests.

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
