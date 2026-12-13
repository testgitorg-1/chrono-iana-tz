use chrono::{DateTime, LocalResult, NaiveDate, NaiveDateTime, Offset, TimeZone, Utc};
use chrono_iana_tz::{GapInfo, OffsetComponents, OffsetName, TZ_VARIANTS, Tz};

fn utc(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

fn local(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
}

#[test]
fn current_rules_after_2025b() {
    // (zone, instant, expected local time with abbreviation) for changes in IANA 2026b..2026f.
    // (zone, chrono-tz 0.10.4 / IANA 2025b, chrono-iana-tz) at 2026-12-01 12:00 UTC, as in the README.
    let cases = [
        ("America/Vancouver", "04:00 PST", "05:00 MST"), // 2026b
        ("America/Edmonton", "05:00 MST", "06:00 CST"),  // 2026c
        ("Africa/Casablanca", "13:00 +01", "12:00 +00"), // 2026c
        ("America/Inuvik", "05:00 MST", "06:00 CST"),    // 2026d
        ("America/Winnipeg", "06:00 CST", "07:00 EST"),  // 2026e
        ("America/Havana", "07:00 CST", "08:00 CDT"),    // 2026f
    ];
    let at = utc("2026-12-01T12:00:00Z");
    for (name, old_text, new_text) in cases {
        let tz: Tz = name.parse().unwrap();
        assert_eq!(at.with_timezone(&tz).format("%H:%M %Z").to_string(), new_text, "{name}");
        let old: chrono_tz::Tz = name.parse().unwrap();
        assert_eq!(
            at.with_timezone(&old).format("%H:%M %Z").to_string(),
            old_text,
            "{name}"
        );
    }
}

#[test]
fn names_parse_and_round_trip() {
    assert_eq!(TZ_VARIANTS.len(), 597);
    assert!(TZ_VARIANTS.windows(2).all(|w| w[0].name() < w[1].name()));
    for tz in TZ_VARIANTS {
        assert_eq!(tz.name().parse::<Tz>(), Ok(tz));
        assert_eq!(Tz::from_str_insensitive(&tz.name().to_uppercase()), Ok(tz));
        assert_eq!(tz.to_string(), tz.name());
        assert_eq!(format!("{tz:?}"), tz.name());
    }
    assert!("Europe/berlin".parse::<Tz>().is_err());
    assert!("Factory".parse::<Tz>().is_err());
    assert!("".parse::<Tz>().is_err());
    assert_eq!("x".parse::<Tz>().unwrap_err().to_string(), "failed to parse timezone");
    assert_eq!(Tz::default(), Tz::UTC);
    assert_eq!(chrono_iana_tz::Europe::Berlin, Tz::Europe__Berlin);
    assert_eq!(chrono_iana_tz::IANA_TZDB_VERSION, chrono_iana_tz::tzdb_version());
}

#[test]
fn every_zone_has_data() {
    for tz in TZ_VARIANTS {
        let off = tz.offset_from_utc_datetime(&utc("2026-06-01T00:00:00Z").naive_utc());
        assert!(off.fix().local_minus_utc().abs() < 15 * 3600, "{tz}");
        assert_eq!(off.tz_id(), tz.name());
    }
}

#[test]
fn local_times_in_gaps_and_folds() {
    let berlin = Tz::Europe__Berlin;
    assert_eq!(
        berlin.from_local_datetime(&local("2026-03-29 02:30:00")),
        LocalResult::None
    );
    match berlin.from_local_datetime(&local("2026-10-25 02:30:00")) {
        LocalResult::Ambiguous(a, b) => {
            assert_eq!(a.to_rfc3339(), "2026-10-25T02:30:00+02:00");
            assert_eq!(b.to_rfc3339(), "2026-10-25T02:30:00+01:00");
        }
        other => panic!("{other:?}"),
    }
    let gap = GapInfo::new(&local("2026-03-29 02:30:00"), &berlin).unwrap();
    let (begin, offset) = gap.begin.unwrap();
    assert_eq!(begin, local("2026-03-29 02:00:00"));
    assert_eq!(offset.to_string(), "CET");
    assert_eq!(gap.end.unwrap().to_rfc3339(), "2026-03-29T03:00:00+02:00");
    assert!(GapInfo::new(&local("2026-03-29 03:30:00"), &berlin).is_none());
}

/// jiff 1.1.1's `TimeZone::preceding` reports this transition an hour early
/// with the slim TZif data; GapInfo must not depend on it.
#[test]
fn winamac_2007_gap() {
    let tz = Tz::America__Indiana__Winamac;
    let gap = GapInfo::new(&local("2007-03-11 02:29:59"), &tz).unwrap();
    assert_eq!(gap.begin.unwrap().0, local("2007-03-11 02:00:00"));
    assert_eq!(gap.end.unwrap().timestamp(), utc("2007-03-11T08:00:00Z").timestamp());
}

#[test]
#[allow(deprecated)]
fn local_dates() {
    let tz = Tz::America__Sao_Paulo;
    // Brazil's 2018 DST began at midnight: 2018-11-04 00:00 did not exist.
    let date = NaiveDate::from_ymd_opt(2018, 11, 4).unwrap();
    assert!(matches!(tz.offset_from_local_date(&date), LocalResult::Single(_)));
    assert_eq!(tz.offset_from_utc_date(&date).fix().local_minus_utc(), -3 * 3600);
}

#[test]
fn abbreviations_and_components() {
    let berlin = Tz::Europe__Berlin;
    let summer = berlin.offset_from_utc_datetime(&utc("2026-07-01T00:00:00Z").naive_utc());
    assert_eq!(summer.abbreviation(), Some("CEST"));
    assert_eq!(summer.base_utc_offset().num_seconds(), 3600);
    assert_eq!(summer.dst_offset().num_seconds(), 3600);
    let winter = berlin.offset_from_utc_datetime(&utc("2026-01-01T00:00:00Z").naive_utc());
    assert_eq!(winter.abbreviation(), Some("CET"));
    assert_eq!(winter.dst_offset().num_seconds(), 0);
    assert_ne!(summer, winter);
    let kolkata = Tz::Asia__Kolkata.offset_from_utc_datetime(&utc("2026-01-01T00:00:00Z").naive_utc());
    assert_eq!(kolkata.abbreviation(), Some("IST"));
    let dubai = Tz::Asia__Dubai.offset_from_utc_datetime(&utc("2026-01-01T00:00:00Z").naive_utc());
    assert_eq!(dubai.abbreviation(), None);
    assert_eq!(dubai.to_string(), "+04");
}

#[test]
fn extreme_dates_do_not_panic() {
    let tz = Tz::America__New_York;
    for year in [-262_000, -10_000, -9_999, 1, 9_999, 10_000, 262_000] {
        let date = NaiveDate::from_ymd_opt(year, 6, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        let offset = tz.offset_from_utc_datetime(&date);
        assert!(offset.fix().local_minus_utc().abs() < 86_400);
        let _ = offset.to_string();
        assert!(matches!(tz.from_local_datetime(&date), LocalResult::Single(_)));
        let _ = GapInfo::new(&date, &tz);
    }
    assert!(
        DateTime::<Utc>::MAX_UTC
            .with_timezone(&tz)
            .to_string()
            .starts_with("+262")
    );
    assert!(
        DateTime::<Utc>::MIN_UTC
            .with_timezone(&tz)
            .to_string()
            .starts_with("-262")
    );
}

#[cfg(feature = "serde")]
#[test]
fn serde_like_chrono_tz() {
    let json = serde_json::to_string(&Tz::Europe__London).unwrap();
    assert_eq!(json, "\"Europe/London\"");
    assert_eq!(serde_json::from_str::<Tz>(&json).unwrap(), Tz::Europe__London);
    let ours = serde_json::from_str::<Tz>("\"Europe/L\"").unwrap_err().to_string();
    assert!(ours.starts_with("failed to parse timezone: 'Europe/L'"), "{ours}");
}
