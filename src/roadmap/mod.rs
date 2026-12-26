//! Roadmap parsing, mutation, renumbering, and rendering.

mod anchor;
mod anchor_kernel;
mod definition_source;
pub(crate) mod error;
pub(crate) mod export;
mod external_dependency;
pub(crate) mod footnote;
mod footnote_rules;
mod model;
mod model_fragment_validation;
mod model_validation;
pub(crate) mod numbered_detail;
mod ops;
mod parse;
pub(crate) mod preservation_events;
mod render;
mod renumber_plan;
pub(crate) mod source_location;
mod source_location_alignment;
pub(crate) mod source_preservation;
mod source_span_kernel;
mod step_section;
pub(crate) mod sub_task_numbering;

pub use anchor::{
    PhaseNumber,
    RoadmapAnchor,
    RoadmapItemLevel,
    StepNumber,
    SubTaskNumber,
    TaskNumber,
    parse_anchor,
};
pub use error::{RoadmapError, RoadmapResult};
pub(crate) use model::{ItemIdentity, SourceId};
pub use model::{RoadmapDocument, RoadmapFragment, SubTaskEntry, fragment_level};
pub(crate) use ops::{
    AnchorlessClause,
    CompletionSelector,
    apply_command_with_report,
    complete_item,
};
pub use ops::{RoadmapOperation, apply_command};
pub use parse::{parse_fragment, parse_roadmap};
pub use render::render_roadmap;
pub(crate) use render::render_roadmap_with_report;
pub use source_location::SourceLocation;
