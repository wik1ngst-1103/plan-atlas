//! Spec-driven workflow: feature folders (`<project>/NNN-slug/`).

pub mod layout;
pub mod load;
pub mod model;
pub mod ops;
pub mod parse;
pub mod state;
pub mod write;

pub use load::{Feature, FeatureSummary, load_feature};
pub use model::*;
pub use parse::{parse_checklist, parse_doc, parse_spec};
pub use state::{Derived, StepFlag, StepState, StepView, derive, tasks_hash};
pub use write::{
    ChecklistError, append_checklist, feature_dir_name, next_feature_number, set_checklist_item,
    with_spec_frontmatter,
};
