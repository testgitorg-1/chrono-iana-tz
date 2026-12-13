//! Compares jiff-tzdb's bundled TZif data with /usr/share/zoneinfo (same IANA version expected).
fn main() {
    let (mut zones, mut differing) = (0, Vec::new());
    for name in jiff_tzdb::available() {
        let Ok(sys) = std::fs::read(format!("/usr/share/zoneinfo/{name}")) else {
            continue;
        };
        let (_, bundled) = jiff_tzdb::get(name).unwrap();
        let a = jiff::tz::TimeZone::tzif(name, &sys).unwrap();
        let b = jiff::tz::TimeZone::tzif(name, bundled).unwrap();
        zones += 1;
        let mut points: Vec<i64> = Vec::new();
        let start: jiff::Timestamp = "1970-01-01T00:00:00Z".parse().unwrap();
        for tz in [&a, &b] {
            for t in tz
                .following(start)
                .take_while(|t| t.timestamp().as_second() < 4_102_444_800)
            {
                let s = t.timestamp().as_second();
                points.extend([s - 1, s, s + 1]);
            }
        }
        let mut first = None;
        for s in points.into_iter().filter(|s| *s >= 0) {
            let ts = jiff::Timestamp::from_second(s).unwrap();
            let (x, y) = (a.to_offset_info(ts), b.to_offset_info(ts));
            if x.offset() != y.offset() || x.dst() != y.dst() || x.abbreviation() != y.abbreviation() {
                first.get_or_insert(format!(
                    "{ts}: system {} {} vs bundled {} {}",
                    x.offset(),
                    x.abbreviation(),
                    y.offset(),
                    y.abbreviation()
                ));
            }
        }
        if let Some(f) = first {
            differing.push(format!("{name}: {f}"));
        }
    }
    println!("compared {zones} zones, {} differ", differing.len());
    for d in &differing {
        println!("  {d}");
    }
}
