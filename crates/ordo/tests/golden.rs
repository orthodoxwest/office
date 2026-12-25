//! Ordo regression snapshots (`tests/fixtures/golden/ordo-YEAR.txt`).

use calendar::{CalendarData, MoveableDates, build_calendar};
use office::{Day, Engine, resolve_office_days};
use tools::fs::FsData;

const GOLDEN: &str = "../../tests/fixtures/golden";

#[test]
fn ordo_goldens_match() {
    let src = FsData::new("../../data");
    let engine = Engine::load(&src).unwrap();
    let data = CalendarData::load(&src).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(GOLDEN).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    let mut checked = 0;
    for name in names {
        let Some(year_str) = name.strip_prefix("ordo-").and_then(|s| s.strip_suffix(".txt")) else { continue };
        let year: i32 = year_str.parse().unwrap_or_else(|e| panic!("invalid ordo golden filename {name}: {e}"));
        let cal = build_calendar(year, &data).unwrap();
        let office = resolve_office_days(&cal);
        let days: Vec<Day> = cal.days.into_iter().zip(office).map(|(c, o)| Day::new(c, o)).collect();
        let got = ordo::format_calendar(&days, Some(&engine), &MoveableDates::compute(year));
        let want = std::fs::read_to_string(format!("{GOLDEN}/{name}")).unwrap();
        if got != want {
            let line = got.lines().zip(want.lines()).position(|(a, b)| a != b).unwrap_or(got.lines().count().min(want.lines().count()));
            panic!(
                "ordo-{year} differs at line {} (if it should, run make golden):\n  got:  {:?}\n  want: {:?}",
                line + 1,
                got.lines().nth(line),
                want.lines().nth(line)
            );
        }
        checked += 1;
    }
    assert!(checked >= 2, "only {checked} ordo goldens found in {GOLDEN}");
}
