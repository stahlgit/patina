use chrono::{DateTime, SubsecRound, Utc};

/// Returns the current time with millisecond precision.
///
/// Storage keeps milliseconds only, so finer precision would make a loaded
/// value differ from the saved one.
pub(crate) fn now() -> DateTime<Utc> {
    Utc::now().trunc_subsecs(3)
}
