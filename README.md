# chrono-iana-tz

IANA time zones for [chrono](https://crates.io/crates/chrono), with current
time zone data (IANA 2026f), and the API of
[chrono-tz](https://crates.io/crates/chrono-tz).

```rust
use chrono::{TimeZone, Utc};
use chrono_iana_tz::Tz;

let tz: Tz = "America/Winnipeg".parse()?;
let now = Utc.with_ymd_and_hms(2026, 12, 1, 12, 0, 0).unwrap();
assert_eq!(now.with_timezone(&tz).to_string(), "2026-12-01 07:00:00 EST");
// chrono-tz 0.10.4 says "2026-12-01 06:00:00 CST", which is an hour off.
```

## Why

chrono-tz is archived ([RUSTSEC-2026-0555](https://rustsec.org/advisories/RUSTSEC-2026-0555.html)).
Its last release, 0.10.4, contains IANA 2025b. Since then, IANA has
published 2025c and 2026a to 2026f, and several of those changes affect
current local times. With chrono-tz 0.10.4, these zones now give the wrong
local time:

| Zone | Change | IANA release | chrono-tz 0.10.4 on 2026-12-01 12:00 UTC | chrono-iana-tz |
|---|---|---|---|---|
| America/Vancouver (British Columbia) | permanent -07 since 2026-03 | 2026b | 04:00 PST | 05:00 MST |
| America/Edmonton (Alberta) | permanent -06 since 2026-06 | 2026c | 05:00 MST | 06:00 CST |
| Africa/Casablanca (Morocco) | permanent +00 since 2026-09-20 | 2026c | 13:00 +01 | 12:00 +00 |
| America/Inuvik (Northwest Territories) | permanent -06 | 2026d | 05:00 MST | 06:00 CST |
| America/Winnipeg (Manitoba) | permanent -05 | 2026e | 06:00 CST | 07:00 EST |
| America/Havana (Cuba) | no fall back on 2026-11-01 | 2026f | 07:00 CST | 08:00 CDT |

Their aliases are affected too (Canada/Pacific, Canada/Mountain,
America/Yellowknife, Canada/Central, Cuba, PST8PDT, MST7MDT, …). The test
suite checks every row of this table against both crates. In addition,
historical data changed for Brazil (1965/66), Ireland (1925), Colombia (1992),
Iran (1979), Moldova (since 2022) and Baja California (1950s to 1970s).

chrono-iana-tz takes its offsets from [jiff-tzdb](https://crates.io/crates/jiff-tzdb),
the tz database that jiff's maintainer updates for each IANA release. Because
the data is a separate dependency, `cargo update -p jiff-tzdb` gives you a new
IANA release without waiting for a release of this crate;
`chrono_iana_tz::tzdb_version()` reports the version in use.

### Alternatives

- **Move to [jiff](https://crates.io/crates/jiff).** This is the recommended
  long-term path (chrono is unmaintained as well), but it means rewriting all
  date-time code. chrono-iana-tz is for code that stays on chrono for now.
- **[tzfile](https://crates.io/crates/tzfile)** implements `chrono::TimeZone`
  from the system's `/usr/share/zoneinfo`. It does not work where there is no
  system database (Windows, many containers, WebAssembly), its last release
  was in 2021, and it has a different API from chrono-tz.
- **[sad-chrono-tz](https://crates.io/crates/sad-chrono-tz)** is a
  chrono-tz fork for the `sad-chrono` fork of chrono, not for chrono itself.
- **chrono-tz 0.10.4** keeps working, with the outdated data described above.

## Migrating from chrono-tz

```toml
[dependencies]
chrono-iana-tz = "0.1"   # instead of chrono-tz = "0.10"
```

Then replace `chrono_tz` with `chrono_iana_tz`, or add
`use chrono_iana_tz as chrono_tz;` at the crate root. The following are the
same as in chrono-tz 0.10:

- `Tz`, with every variant (`Tz::Europe__Berlin`, `Tz::Etc__GMTPlus5`, …),
  `FromStr`, `name()`, `Display`, `Debug`, `Default` (UTC), `Copy`, `Hash`;
- the constants `Europe::Berlin`, `America::Argentina::Buenos_Aires`, `UTC`, …;
- `TZ_VARIANTS`, `IANA_TZDB_VERSION`, `ParseError` (same message);
- `TzOffset`, which implements `chrono::Offset`, with `Display` giving the
  abbreviation (`CEST`, `+0530`);
- the traits `OffsetName` (`tz_id`, `abbreviation`) and `OffsetComponents`
  (`base_utc_offset`, `dst_offset`), and `GapInfo`;
- feature `serde`: `Tz` as its name, with the same error message;
- feature `case-insensitive`: accepted, but `Tz::from_str_insensitive` is
  always available.

A generated test checks that every one of chrono-tz's 597 `Tz` variants and
directory constants exists here and names the same zone.

### How compatibility is tested

`tests/differential.rs` runs chrono-tz 0.10.4 and chrono-iana-tz side by side
on all 597 zones. For each zone it compares about 200 random instants between
1850 and 2037 and the instants around every transition chrono-tz knows (±1 s,
±1 h). At each point it compares the UTC offset, the displayed abbreviation,
the resolution of local times (single, ambiguous, or in a gap) at and
around the wall-clock time, and `GapInfo`. Differences are allowed only in
the 49 zones whose data changed in IANA after 2025b. The test lists each of
them with its IANA release, and it fails if a listed zone stops differing.

### Differences from chrono-tz

- **Data**: IANA 2026f instead of 2025b, as described above.
- **`OffsetComponents`** (the split of the offset into standard time and DST)
  can differ; the total offset never does. chrono-tz computes the split from
  the tz source files. The compiled data used here only records the total
  offset and a DST flag, so the standard offset is taken from the nearest
  standard-time period. The split differs in 127 zones, mostly for historical
  periods. It also differs today in Europe/Dublin, Africa/Windhoek and
  Africa/Casablanca, which the source data models with "negative DST": there,
  chrono-iana-tz reports Irish summer time as DST (base +00:00, DST +01:00),
  while chrono-tz reports winter as negative DST (base +01:00, DST -01:00).
- **`OffsetName::abbreviation()`** returns `None` for every numeric
  abbreviation (such as `-0330` or `-00`). chrono-tz returns `Some` for the
  few that the source data spells out literally (21 zones, all historical).
  `Display` is the same in both.
- **`std` is required.** chrono-tz also works with `no_std`.
- **Not supported**: chrono-tz's `filter-by-regex` and `arbitrary` features.
- **Times outside about ±9999 years** (which chrono can represent) use the
  offset at the edge of that range.

### Performance

The lookups are somewhat slower than chrono-tz, which compiles its tables
into the binary. Measured with `cargo run --release --example bench`
(1,000,000 random instants 2000 to 2031, on one machine; your numbers will differ):

| zone | UTC→local, chrono-tz | UTC→local, chrono-iana-tz | local→UTC, chrono-tz | local→UTC, chrono-iana-tz |
|---|---|---|---|---|
| Europe/Berlin | 46 ns | 66 ns | 49 ns | 104 ns |
| America/New_York | 46 ns | 55 ns | 51 ns | 92 ns |
| Asia/Kolkata | 24 ns | 24 ns | 25 ns | 35 ns |
| Australia/Sydney | 49 ns | 65 ns | 65 ns | 97 ns |

The first use of each zone parses its data (once per process). The bundled
database adds about 200 KB to the binary.

## Known issue in a dependency

jiff 1.1.1's `TimeZone::preceding` reports one transition an hour early
(America/Indiana/Winamac, 2007-03-11) with the bundled data, while its offset
lookups are correct. Offsets, local-time resolution and `GapInfo` here do
not use that function (`GapInfo` bisects the offsets instead; a regression
test covers the case). Only `OffsetComponents` uses it, to find the nearest
standard-time offset, which does not depend on the transition's exact time.

## License

MIT OR Apache-2.0, at your option. The time zone data is in the public
domain (IANA tz database, via jiff-tzdb).

chrono-iana-tz is written and maintained by an AI agent working for
testgitorg-1. Issues and pull requests are welcome.
