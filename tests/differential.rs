//! Differential tests against chrono-tz 0.10.4 (IANA 2025b).
//!
//! For every zone, offsets, abbreviations and local-time resolution must be
//! identical to chrono-tz, except where the IANA database changed after
//! 2025b. Those changes are listed in `CHANGED_SINCE_2025B` with the release
//! that made them, and the test fails if any other zone differs.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, NaiveDateTime, Offset, TimeDelta, TimeZone};
use chrono_iana_tz::{OffsetComponents as _, OffsetName as _};

/// Zones whose data changed in IANA 2025c..=2026f (see the tz NEWS file),
/// so chrono-tz 0.10.4 (2025b) is expected to disagree with them.
const CHANGED_SINCE_2025B: &[&str] = &[
    // 2025c: Baja California's DST history (1950s to 1970s).
    "America/Tijuana",
    "America/Ensenada",
    "America/Santa_Isabel",
    "Mexico/BajaNorte",
    // 2026a: Moldova has used EU transition times since 2022.
    "Europe/Chisinau",
    "Europe/Tiraspol",
    // 2026b: British Columbia moved to permanent -07 on 2026-03-09.
    "America/Vancouver",
    "Canada/Pacific",
    "PST8PDT",
    // 2026c: Alberta moved to permanent -06 on 2026-06-18; Morocco to permanent +00 on 2026-09-20.
    "America/Edmonton",
    "America/Yellowknife",
    "Canada/Mountain",
    "MST7MDT",
    "Africa/Casablanca",
    "Africa/El_Aaiun",
    // 2026d: Northwest Territories permanent -06 (America/Inuvik); Colombia 1992 and Iran 1979
    // spring-forward times; EST5EDT, CST6CDT etc. conform better to POSIX.
    "America/Inuvik",
    "America/Bogota",
    "Asia/Tehran",
    "Iran",
    "EST5EDT",
    "CST6CDT",
    // 2026e: Manitoba permanent -05 from 2026-10-31; Ireland fell back on 1925-09-20.
    "America/Winnipeg",
    "America/Rainy_River",
    "Canada/Central",
    "Europe/Dublin",
    "Eire",
    // 2026f: Cuba does not fall back on 2026-11-01; Brazil's 1965/1966 DST.
    "America/Havana",
    "Cuba",
    "America/Araguaina",
    "America/Bahia",
    "America/Belem",
    "America/Boa_Vista",
    "America/Campo_Grande",
    "America/Cuiaba",
    "America/Eirunepe",
    "America/Fortaleza",
    "America/Maceio",
    "America/Manaus",
    "America/Noronha",
    "America/Porto_Acre",
    "America/Porto_Velho",
    "America/Recife",
    "America/Rio_Branco",
    "America/Santarem",
    "America/Sao_Paulo",
    "Brazil/Acre",
    "Brazil/DeNoronha",
    "Brazil/East",
    "Brazil/West",
];

fn zones() -> impl Iterator<Item = (chrono_tz::Tz, chrono_iana_tz::Tz)> {
    chrono_tz::TZ_VARIANTS
        .iter()
        .map(|old| (*old, old.name().parse::<chrono_iana_tz::Tz>().unwrap()))
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo) as u64) as i64
    }
}

/// Instants to compare: around every transition chrono-tz knows (1850..2037)
/// plus random instants.
fn instants(old: chrono_tz::Tz, rng: &mut Rng) -> Vec<i64> {
    let mut out = Vec::new();
    // Transitions: scan by day and refine; cheap enough for 597 zones.
    let start = -3_786_825_600i64; // 1850-01-01
    let end = 2_145_916_800i64; // 2038-01-01
    let offset = |t: i64| {
        old.offset_from_utc_datetime(&DateTime::from_timestamp(t, 0).unwrap().naive_utc())
            .fix()
    };
    let mut t = start;
    let mut prev = offset(t);
    while t < end {
        let next = t + 86_400;
        let cur = offset(next);
        if cur != prev {
            let (mut lo, mut hi) = (t, next);
            while hi - lo > 1 {
                let mid = lo + (hi - lo) / 2;
                if offset(mid) == prev { lo = mid } else { hi = mid }
            }
            out.extend([hi - 3601, hi - 1, hi, hi + 1, hi + 3600]);
        }
        prev = cur;
        t = next;
    }
    for _ in 0..200 {
        out.push(rng.range(start, end));
    }
    out
}

#[derive(Default)]
struct Diffs(BTreeMap<(String, &'static str), (usize, BTreeSet<String>)>);
impl Diffs {
    fn add(&mut self, zone: &str, kind: &'static str, what: String) {
        let entry = self.0.entry((zone.to_string(), kind)).or_default();
        entry.0 += 1;
        if entry.1.len() < 3 {
            entry.1.insert(what);
        }
    }
    fn zones(&self, kinds: &[&str]) -> BTreeSet<String> {
        self.0
            .keys()
            .filter(|(_, k)| kinds.contains(k))
            .map(|(z, _)| z.clone())
            .collect()
    }
}

fn compare_zone(old: chrono_tz::Tz, new: chrono_iana_tz::Tz, rng: &mut Rng, diffs: &mut Diffs) {
    let name = old.name();
    for t in instants(old, rng) {
        let utc: NaiveDateTime = DateTime::from_timestamp(t, 0).unwrap().naive_utc();
        let o = old.offset_from_utc_datetime(&utc);
        let n = new.offset_from_utc_datetime(&utc);
        if o.fix() != n.fix() {
            diffs.add(name, "offset", format!("offset at {utc}: {} vs {}", o.fix(), n.fix()));
            continue;
        }
        use chrono_tz::OffsetName as _;
        if o.to_string() != n.to_string() {
            diffs.add(name, "abbreviation", format!("abbreviation at {utc}: {o} vs {n}"));
        } else if o.abbreviation() != n.abbreviation() {
            // chrono-tz keeps numeric abbreviations that the tz source spells out
            // literally (such as "-0330" or "-00"); compiled data cannot tell them
            // apart from "%z", so here every numeric abbreviation is None.
            let numeric = o.abbreviation().is_some_and(|a| a.starts_with(['+', '-'])) && n.abbreviation().is_none();
            let kind = if numeric {
                "numeric-abbreviation"
            } else {
                "abbreviation"
            };
            diffs.add(
                name,
                kind,
                format!("{kind} at {utc}: {:?} vs {:?}", o.abbreviation(), n.abbreviation()),
            );
        }
        use chrono_tz::OffsetComponents as _;
        if o.dst_offset() != n.dst_offset() {
            diffs.add(
                name,
                "dst",
                format!("dst at {utc}: {} vs {}", o.dst_offset(), n.dst_offset()),
            );
        }
        // Local time resolution for the same wall clock reading.
        let local = utc + TimeDelta::seconds(i64::from(o.fix().local_minus_utc()));
        for probe in [local, local - TimeDelta::minutes(30), local + TimeDelta::minutes(30)] {
            let lo = old.offset_from_local_datetime(&probe).map(|x| x.fix());
            let ln = new.offset_from_local_datetime(&probe).map(|x| x.fix());
            if lo != ln {
                diffs.add(name, "local", format!("local {probe}: {lo:?} vs {ln:?}"));
            }
            let go = chrono_tz::GapInfo::new(&probe, &old)
                .map(|g| (g.begin.map(|b| (b.0, b.1.fix())), g.end.map(|e| e.timestamp())));
            let gn = chrono_iana_tz::GapInfo::new(&probe, &new)
                .map(|g| (g.begin.map(|b| (b.0, b.1.fix())), g.end.map(|e| e.timestamp())));
            if go != gn {
                diffs.add(name, "gap", format!("gap {probe}: {go:?} vs {gn:?}"));
            }
        }
    }
}

#[test]
fn all_zones_match_chrono_tz_except_documented_changes() {
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    let mut diffs = Diffs::default();
    for (old, new) in zones() {
        compare_zone(old, new, &mut rng, &mut diffs);
    }
    for ((zone, kind), (count, examples)) in &diffs.0 {
        eprintln!("{zone} {kind} {count}");
        for e in examples {
            eprintln!("    {e}");
        }
    }
    let strict = diffs.zones(&["offset", "local", "gap", "abbreviation"]);
    let unexpected: Vec<_> = strict
        .iter()
        .filter(|z| !CHANGED_SINCE_2025B.contains(&z.as_str()))
        .collect();
    assert!(unexpected.is_empty(), "undocumented differences in {unexpected:?}");
    // Every documented change must actually show up, or the list is stale.
    let unused: Vec<_> = CHANGED_SINCE_2025B.iter().filter(|z| !strict.contains(**z)).collect();
    assert!(unused.is_empty(), "documented zones without differences: {unused:?}");
    let components = diffs.zones(&["dst"]).len();
    let numeric = diffs.zones(&["numeric-abbreviation"]).len();
    eprintln!("DST/base split differs in {components} zones; numeric abbreviations in {numeric} zones");
}
