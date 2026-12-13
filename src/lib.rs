//! IANA time zones for [chrono], with current time zone data.
//!
//! [`Tz`] implements [`chrono::TimeZone`] for every zone in the IANA time zone
//! database, such as `Europe/Berlin` or `America/Winnipeg`:
//!
//! ```
//! use chrono::{TimeZone, Utc};
//! use chrono_iana_tz::Tz;
//!
//! let tz: Tz = "America/Winnipeg".parse().unwrap();
//! let utc = Utc.with_ymd_and_hms(2026, 12, 1, 12, 0, 0).unwrap();
//! // Manitoba stays on -05 (EST) year-round from November 2026 (IANA 2026e).
//! // chrono-tz 0.10.4 (IANA 2025b) gives "2026-12-01 06:00:00 CST" here.
//! assert_eq!(utc.with_timezone(&tz).to_string(), "2026-12-01 07:00:00 EST");
//! ```
//!
//! The API is that of [chrono-tz] 0.10 (`Tz`, `Tz::Europe__Berlin`,
//! `Europe::Berlin`, `TZ_VARIANTS`, `TzOffset`, `OffsetName`,
//! `OffsetComponents`, `GapInfo`, `ParseError`, the `serde` feature), so
//! switching is usually a matter of renaming the crate. chrono-tz is archived
//! and its data stopped at IANA 2025b. Here the offsets come from the
//! [jiff-tzdb] crate, which jiff's maintainer updates for every IANA release;
//! see [`tzdb_version`].
//!
//! [chrono]: https://docs.rs/chrono
//! [chrono-tz]: https://docs.rs/chrono-tz
//! [jiff-tzdb]: https://docs.rs/jiff-tzdb

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;
use std::sync::{Mutex, OnceLock};

use chrono::{DateTime, FixedOffset, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeDelta, TimeZone};
use jiff::tz::{AmbiguousOffset, TimeZone as JiffTimeZone};

mod generated;
#[cfg(feature = "serde")]
mod serde;

pub use generated::directory::*;
pub use generated::{IANA_TZDB_VERSION, TZ_VARIANTS, Tz};

/// The version of the IANA time zone database that offsets are computed
/// from, such as `"2026f"`. This is the data bundled in the `jiff-tzdb`
/// version that Cargo selected, so `cargo update -p jiff-tzdb` picks up new
/// IANA releases without a new release of this crate.
pub fn tzdb_version() -> &'static str {
    jiff_tzdb::VERSION
}

/// Error returned when parsing an unknown time zone name.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ParseError(());

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("failed to parse timezone")
    }
}

impl std::error::Error for ParseError {}

impl FromStr for Tz {
    type Err = ParseError;

    /// Parses an IANA zone name such as `Europe/Berlin` (case-sensitive).
    fn from_str(s: &str) -> Result<Tz, ParseError> {
        generated::NAMES
            .binary_search(&s)
            .map(|i| TZ_VARIANTS[i])
            .map_err(|_| ParseError(()))
    }
}

impl Tz {
    /// The IANA name of the zone, such as `"Europe/Berlin"`.
    pub fn name(self) -> &'static str {
        generated::NAMES[self as usize]
    }

    /// Parses a zone name ignoring ASCII case: `"europe/berlin"` gives
    /// `Tz::Europe__Berlin`. (In chrono-tz this needs the `case-insensitive`
    /// feature; here it is always available.)
    pub fn from_str_insensitive(s: &str) -> Result<Tz, ParseError> {
        generated::NAMES
            .iter()
            .position(|name| name.eq_ignore_ascii_case(s))
            .map(|i| TZ_VARIANTS[i])
            .ok_or(ParseError(()))
    }

    fn zone(self) -> &'static JiffTimeZone {
        static ZONES: [OnceLock<JiffTimeZone>; TZ_VARIANTS.len()] = [const { OnceLock::new() }; TZ_VARIANTS.len()];
        ZONES[self as usize].get_or_init(|| {
            let (_, data) = jiff_tzdb::get(self.name()).expect("every Tz variant is in jiff-tzdb");
            JiffTimeZone::tzif(self.name(), data).expect("jiff-tzdb contains valid TZif data")
        })
    }

    fn offset_at(self, instant: i64) -> TzOffset {
        let instant = clamp_instant(instant);
        let offset = self.zone().to_offset(timestamp(instant)).seconds();
        TzOffset {
            tz: self,
            instant,
            offset,
        }
    }
}

// Not derived: the enum is generated, and UTC is the default as in chrono-tz.
#[allow(clippy::derivable_impls)]
impl Default for Tz {
    fn default() -> Tz {
        Tz::UTC
    }
}

impl fmt::Debug for Tz {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl fmt::Display for Tz {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Seconds since the Unix epoch, limited to the range jiff supports (about
/// the years -9999 to 9999). Times beyond it get the offset at its ends.
fn clamp_instant(secs: i64) -> i64 {
    secs.clamp(jiff::Timestamp::MIN.as_second(), jiff::Timestamp::MAX.as_second())
}

fn timestamp(secs: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_second(clamp_instant(secs)).expect("clamped to jiff's range")
}

/// The offset of a [`Tz`] at some instant: what chrono stores in a
/// `DateTime<Tz>`.
#[derive(Copy, Clone)]
pub struct TzOffset {
    tz: Tz,
    /// The instant this offset applies to (seconds since the epoch, UTC).
    instant: i64,
    /// Total offset from UTC in seconds.
    offset: i32,
}

impl TzOffset {
    fn info(&self) -> jiff::tz::TimeZoneOffsetInfo<'static> {
        self.tz.zone().to_offset_info(timestamp(self.instant))
    }

    /// The standard (non-daylight-saving) offset in effect at this instant.
    ///
    /// The compiled tz data only records the total offset and a DST flag, so
    /// for a DST offset this is the offset of the nearest preceding (or else
    /// following) standard-time period.
    fn base_seconds(&self) -> i32 {
        if !self.info().dst().is_dst() {
            return self.offset;
        }
        let zone = self.tz.zone();
        let at = timestamp(self.instant);
        zone.preceding(at)
            .chain(zone.following(at))
            .take(64)
            .find(|t| !t.dst().is_dst())
            .map(|t| t.offset().seconds())
            .unwrap_or(self.offset)
    }
}

impl PartialEq for TzOffset {
    fn eq(&self, other: &TzOffset) -> bool {
        self.tz == other.tz
            && self.offset == other.offset
            && self.info().dst() == other.info().dst()
            && self.info().abbreviation() == other.info().abbreviation()
    }
}

impl Eq for TzOffset {}

impl Offset for TzOffset {
    fn fix(&self) -> FixedOffset {
        FixedOffset::east_opt(self.offset).expect("tz offsets are less than a day")
    }
}

/// Writes the abbreviation, such as `CET`, or a numeric one such as `+0530`.
impl fmt::Display for TzOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.info().abbreviation())
    }
}

impl fmt::Debug for TzOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// The zone name and abbreviation of an offset.
pub trait OffsetName {
    /// The IANA name of the zone, such as `"Europe/Berlin"`.
    fn tz_id(&self) -> &str;
    /// The abbreviation, such as `"CEST"`, or `None` where the tz database
    /// uses a numeric one (such as `+0530`).
    fn abbreviation(&self) -> Option<&str>;
}

fn intern(s: &str) -> &'static str {
    static SEEN: OnceLock<Mutex<BTreeSet<&'static str>>> = OnceLock::new();
    let mut seen = SEEN
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(&known) = seen.get(s) {
        return known;
    }
    // The set of abbreviations in the tz database is small and fixed, so
    // this leaks a bounded amount of memory.
    let leaked: &'static str = Box::leak(s.to_owned().into_boxed_str());
    seen.insert(leaked);
    leaked
}

impl OffsetName for TzOffset {
    fn tz_id(&self) -> &str {
        self.tz.name()
    }

    fn abbreviation(&self) -> Option<&str> {
        let info = self.info();
        let abbreviation = info.abbreviation();
        if abbreviation.starts_with(['+', '-']) {
            None
        } else {
            Some(intern(abbreviation))
        }
    }
}

/// The standard and daylight-saving parts of an offset.
pub trait OffsetComponents {
    /// The standard offset from UTC.
    fn base_utc_offset(&self) -> TimeDelta;
    /// The additional daylight-saving offset (zero in standard time).
    fn dst_offset(&self) -> TimeDelta;
}

impl OffsetComponents for TzOffset {
    fn base_utc_offset(&self) -> TimeDelta {
        TimeDelta::seconds(i64::from(self.base_seconds()))
    }

    fn dst_offset(&self) -> TimeDelta {
        TimeDelta::seconds(i64::from(self.offset - self.base_seconds()))
    }
}

fn civil(local: &NaiveDateTime) -> Option<jiff::civil::DateTime> {
    use chrono::{Datelike, Timelike};
    let year = i16::try_from(local.year()).ok()?;
    jiff::civil::DateTime::new(
        year,
        local.month() as i8,
        local.day() as i8,
        local.hour() as i8,
        local.minute() as i8,
        local.second().min(59) as i8,
        0,
    )
    .ok()
}

impl TimeZone for Tz {
    type Offset = TzOffset;

    fn from_offset(offset: &TzOffset) -> Tz {
        offset.tz
    }

    #[allow(deprecated)]
    fn offset_from_local_date(&self, local: &NaiveDate) -> LocalResult<TzOffset> {
        let earliest = self.offset_from_local_datetime(&local.and_time(NaiveTime::MIN));
        let latest = self.offset_from_local_datetime(&local.and_hms_opt(23, 59, 59).expect("valid time"));
        match (earliest, latest) {
            (result @ LocalResult::Single(_), _) => result,
            (_, result @ LocalResult::Single(_)) => result,
            (LocalResult::Ambiguous(offset, _), _) => LocalResult::Single(offset),
            (_, LocalResult::Ambiguous(offset, _)) => LocalResult::Single(offset),
            (LocalResult::None, LocalResult::None) => LocalResult::None,
        }
    }

    fn offset_from_local_datetime(&self, local: &NaiveDateTime) -> LocalResult<TzOffset> {
        let local_secs = local.and_utc().timestamp();
        let Some(civil) = civil(local) else {
            // Outside jiff's range: use the offset at the end of the range.
            let offset = self.offset_at(local_secs);
            return LocalResult::Single(self.offset_at(local_secs.saturating_sub(i64::from(offset.offset))));
        };
        let at = |offset: jiff::tz::Offset| TzOffset {
            tz: *self,
            instant: clamp_instant(local_secs - i64::from(offset.seconds())),
            offset: offset.seconds(),
        };
        match self.zone().to_ambiguous_timestamp(civil).offset() {
            AmbiguousOffset::Unambiguous { offset } => LocalResult::Single(at(offset)),
            AmbiguousOffset::Gap { .. } => LocalResult::None,
            AmbiguousOffset::Fold { before, after } => LocalResult::Ambiguous(at(before), at(after)),
        }
    }

    #[allow(deprecated)]
    fn offset_from_utc_date(&self, utc: &NaiveDate) -> TzOffset {
        self.offset_from_utc_datetime(&utc.and_time(NaiveTime::MIN))
    }

    fn offset_from_utc_datetime(&self, utc: &NaiveDateTime) -> TzOffset {
        self.offset_at(utc.and_utc().timestamp())
    }
}

/// Where a local time that does not exist (because clocks jumped forward)
/// lies: the last valid local time before the gap and the first instant
/// after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GapInfo {
    /// The local time at which the gap starts, with the offset before the gap.
    pub begin: Option<(NaiveDateTime, TzOffset)>,
    /// The first instant after the gap.
    pub end: Option<DateTime<Tz>>,
}

impl GapInfo {
    /// Returns where the gap around `local` lies, or `None` if `local` is
    /// not in a gap of `tz`.
    pub fn new(local: &NaiveDateTime, tz: &Tz) -> Option<GapInfo> {
        let civil = civil(local)?;
        let zone = tz.zone();
        let AmbiguousOffset::Gap { before, after } = zone.to_ambiguous_timestamp(civil).offset() else {
            return None;
        };
        let local_secs = local.and_utc().timestamp();
        // The transition instant t satisfies local - after < t <= local - before.
        // Find it by bisection on the offsets (more robust than iterating
        // transitions, see tests/regressions.rs).
        let offset_secs = |secs: i64| zone.to_offset_info(timestamp(secs)).offset().seconds();
        let (mut lo, mut hi) = (
            local_secs - i64::from(after.seconds()),
            local_secs - i64::from(before.seconds()) + 1,
        );
        if offset_secs(lo) != before.seconds() || offset_secs(hi) == before.seconds() {
            return None;
        }
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if offset_secs(mid) == before.seconds() {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let transition = hi;
        let begin = DateTime::from_timestamp(transition + i64::from(before.seconds()), 0)
            .map(|start| (start.naive_utc(), tz.offset_at(transition - 1)));
        let end = DateTime::from_timestamp(transition, 0).map(|end| end.with_timezone(tz));
        Some(GapInfo { begin, end })
    }
}
