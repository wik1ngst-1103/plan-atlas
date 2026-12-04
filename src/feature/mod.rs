//! Spec-driven workflow: feature folders (`<project>/NNN-slug/`).

pub mod brief;
pub mod coverage;
pub mod layout;
pub mod load;
pub mod model;
pub mod ops;
pub mod parse;
pub mod state;
pub mod write;

pub use load::{Feature, FeatureSummary, FixPlanSummary, load_feature, load_feature_with};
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

/// Like [`local_rfc3339`] with milliseconds, e.g.
/// `2026-12-03T10:21:44.123+07:00`. Completions and spec changes use it so a
/// change made in the same second as a completion still orders after it
/// (spec-lineage §6).
pub fn local_rfc3339_millis(ms: i64) -> String {
    let s = local_rfc3339(ms);
    let (time, offset) = s.split_at(19);
    format!("{time}.{:03}{offset}", ms.rem_euclid(1000))
}

/// Unix milliseconds as RFC 3339 in the local offset (UTC if not
/// initialised), e.g. `2026-12-03T10:21:44+07:00`.
pub fn local_rfc3339(ms: i64) -> String {
    let offset = LOCAL_OFFSET.get().copied().unwrap_or(time::UtcOffset::UTC);
    let t = time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .unwrap_or(time::OffsetDateTime::UNIX_EPOCH)
        .to_offset(offset);
    let (h, m, _) = offset.as_hms();
    let sign = if offset.is_negative() { '-' } else { '+' };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{:02}:{:02}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
        h.unsigned_abs(),
        m.unsigned_abs()
    )
}
