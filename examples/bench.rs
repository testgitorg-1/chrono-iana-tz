//! Rough timing: `cargo run --release --example bench`
use chrono::{DateTime, NaiveDateTime, TimeZone};
use std::time::Instant;
fn main() {
    let mut x = 0x9e37_79b9u64;
    let instants: Vec<NaiveDateTime> = (0..1_000_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            DateTime::from_timestamp(946_684_800 + (x % 1_000_000_000) as i64, 0)
                .unwrap()
                .naive_utc()
        })
        .collect();
    let zones = ["Europe/Berlin", "America/New_York", "Asia/Kolkata", "Australia/Sydney"];
    for z in zones {
        let old: chrono_tz::Tz = z.parse().unwrap();
        let new: chrono_iana_tz::Tz = z.parse().unwrap();
        let t = Instant::now();
        let mut s = 0i64;
        for i in &instants {
            s += old.from_utc_datetime(i).naive_local().and_utc().timestamp();
        }
        let a = t.elapsed();
        let t = Instant::now();
        let mut s2 = 0i64;
        for i in &instants {
            s2 += new.from_utc_datetime(i).naive_local().and_utc().timestamp();
        }
        let b = t.elapsed();
        let t = Instant::now();
        let mut c1 = 0usize;
        for i in &instants {
            c1 += old.from_local_datetime(i).earliest().is_some() as usize;
        }
        let c = t.elapsed();
        let t = Instant::now();
        let mut c2 = 0usize;
        for i in &instants {
            c2 += new.from_local_datetime(i).earliest().is_some() as usize;
        }
        let d = t.elapsed();
        assert_eq!((s, c1), (s2, c2));
        println!(
            "{z:18} utc->local: chrono-tz {:>5.1} ns, ours {:>5.1} ns | local->utc: chrono-tz {:>5.1} ns, ours {:>5.1} ns",
            a.as_nanos() as f64 / 1e6,
            b.as_nanos() as f64 / 1e6,
            c.as_nanos() as f64 / 1e6,
            d.as_nanos() as f64 / 1e6
        );
    }
}
