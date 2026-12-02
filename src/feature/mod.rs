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

static LOCAL_OFFSET: std::sync::OnceLock<time::UtcOffset> = std::sync::OnceLock::new();

/// Read the local UTC offset; call while still single-threaded (`time`
/// refuses to read it once other threads exist). Without it `local_today`
/// uses UTC.
pub fn init_local_offset() {
    let _ =
        LOCAL_OFFSET.set(time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC));
}

/// Today's date as `YYYY-MM-DD` in the local offset (UTC if not initialised).
pub fn local_today() -> String {
    let offset = LOCAL_OFFSET.get().copied().unwrap_or(time::UtcOffset::UTC);
    let d = time::OffsetDateTime::now_utc().to_offset(offset).date();
    format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day())
}
