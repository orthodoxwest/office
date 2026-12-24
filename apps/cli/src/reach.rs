//! `office reach`: one line of short hashes for every day and every composed hour, so
//! `scripts/reach.py` can say which days, hours and prayer forms a change moved. Hours are hashed
//! straight from the document model; the exhaustive patterns in `hash_hour` make a new document
//! field a compile error until it is assigned a group.
use std::fmt::Write as _;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

use calendar::{CalendarData, Date, Decision};
use liturgy::{OfficeElement, OfficeHour, OfficeSection, PostureAnchor, PostureCue, PrayerForm, RubricSpan, VoiceSpan};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::args::{Flags, split_list};
use crate::dump::{PRAYER_FORMS, Record, Selection, generate_year, hour_record};
use tools::fs::FsData;

/// Bump it when a hash covers different fields: reach.py then says the two sides cannot be
/// compared instead of reporting every cell as moved.
const FORMAT: &str = "office-reach/1";

const USAGE: &str = "usage: office reach [-data DIR] -start YEAR [-years N]
       office reach [-data DIR] -show DATE/HOUR/FORM,...

The first prints, tab-separated, a line per year (YEAR, year, hash), a line per day (DATE, day,
calendar hash, office hash, celebration) and a line per hour (DATE, HOUR, FORM, then the hashes of
its words, presentation, sources and decisions). -show prints whole records, one JSON line each:
an hour's, or with DATE/day/calendar or DATE/day/office a day's. -data names the data/ to read,
which is otherwise the one beside the program.";

#[derive(Default)]
struct Hash {
    state: Sha256,
    buf: Vec<u8>,
}

impl Hash {
    /// A dump record in its canonical JSON encoding.
    fn record(&mut self, v: &Value) {
        self.buf.clear();
        serde_json::to_writer(&mut self.buf, v).expect("JSON value");
        self.buf.push(b'\n');
        self.state.update(&self.buf);
    }
    fn count(&mut self, n: usize) {
        self.state.update((n as u64).to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.count(s.len());
        self.state.update(s.as_bytes());
    }
    fn opt(&mut self, s: Option<&str>) {
        match s {
            None => self.state.update([0]),
            Some(s) => {
                self.state.update([1]);
                self.str(s);
            }
        }
    }
    fn bool(&mut self, b: bool) {
        self.state.update([u8::from(b)]);
    }
    /// The first 32 bits, enough to tell a cell's two sides apart.
    fn short(self) -> String {
        self.state.finalize().iter().take(4).map(|b| format!("{b:02x}")).collect()
    }
}

/// Feeds one composed hour into its group hashes. Every field is length- or count-prefixed, so
/// the encoding is unambiguous; the date is part of every group and the section and element
/// structure of every group but decisions.
fn hash_hour(h: &OfficeHour, hashes: &mut [Hash; 4]) {
    let OfficeHour { form: _, date, hour: label, title, season, feast, rank, color, paschaltide, bare, sections, decisions } = h;
    let [content, presentation, sources, rules] = hashes;
    let date = date.to_string();
    for hash in [&mut *content, &mut *presentation, &mut *sources, &mut *rules] {
        hash.str(&date);
    }
    content.str(label);
    content.str(title);
    content.opt(season.map(|s| s.as_str()));
    content.str(feast);
    content.opt(color.map(|c| c.as_str()));
    // What a front draws from: the headpiece, the initials and the festal frame.
    presentation.opt(rank.map(|r| r.as_str()));
    presentation.bool(*paschaltide);
    presentation.bool(*bare);
    rules.count(decisions.len());
    for Decision { rule, outcome, detail } in decisions {
        rules.str(rule);
        rules.str(outcome);
        rules.opt(detail.as_deref());
    }
    for hash in [&mut *content, &mut *presentation, &mut *sources] {
        hash.count(sections.len());
    }
    for OfficeSection { label, collapsible, bare, elements } in sections {
        content.str(label);
        content.bool(*collapsible);
        presentation.bool(*bare);
        for hash in [&mut *content, &mut *presentation, &mut *sources] {
            hash.count(elements.len());
        }
        for e in elements {
            let OfficeElement {
                kind,
                text,
                label,
                incipit,
                rubric,
                voice,
                announce,
                leader_slot,
                rubric_spans,
                postures,
                slot_ref,
                source_ref,
                source_refs,
                commemoration_owner_id,
                is_commemoration,
                unrepeated,
                score,
            } = e;
            content.str(kind.as_str());
            content.str(text);
            content.str(label);
            content.str(incipit);
            content.str(rubric);
            presentation.str(&e.display_text());
            presentation.bool(*announce);
            presentation.opt(unrepeated.as_ref().map(|u| format!("{}:{}", u.words, u.named)).as_deref());
            presentation.str(leader_slot);
            // Only a scored element hashes its score, so digests of hours without chant stand.
            if let Some(score) = score {
                presentation.str(&score.gabc);
                presentation.str(&format!("{:?}", score.sets));
            }
            presentation.count(rubric_spans.len());
            for RubricSpan { text, prayed } in rubric_spans {
                presentation.str(text);
                presentation.bool(*prayed);
            }
            presentation.count(postures.len());
            for PostureCue { posture, at } in postures {
                presentation.str(posture.as_str());
                match at {
                    PostureAnchor::AfterMediant(n) => presentation.str(&format!("after-mediant:{n}")),
                    PostureAnchor::BeforeVerse(n) => presentation.str(&format!("before-verse:{n}")),
                }
            }
            sources.str(slot_ref);
            sources.str(source_ref);
            sources.count(source_refs.len());
            for r in source_refs {
                sources.str(r);
            }
            sources.str(commemoration_owner_id);
            sources.bool(*is_commemoration);
            content.count(voice.len());
            presentation.count(voice.len());
            for VoiceSpan { text, spoken, role } in voice {
                content.str(text);
                content.bool(*spoken);
                presentation.opt(role.map(|r| r.as_str()));
            }
        }
    }
}

/// Runs `work` on every year of `plan`, one worker a core, and returns the results in the plan's
/// order, or the first error in it.
fn per_year<T: Send>(plan: &[i32], work: impl Fn(i32) -> Result<T, String> + Sync) -> Result<Vec<T>, String> {
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(plan.len().max(1));
    let mut parts: Vec<(usize, Result<T, String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&year) = plan.get(i) else { return done };
                        let result = work(year);
                        if result.is_err() {
                            // Later years are moot once one fails.
                            next.store(plan.len(), Ordering::Relaxed);
                        }
                        done.push((i, result));
                    }
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().expect("reach worker panicked")).collect()
    });
    parts.sort_by_key(|(i, _)| *i);
    parts.into_iter().map(|(_, part)| part).collect()
}

fn selection(groups: &[&str], hours: &[&str], forms: &[&str]) -> Selection {
    let own = |list: &[&str]| list.iter().map(|s| s.to_string()).collect();
    Selection { hours: own(hours), forms: own(forms), groups: own(groups), ..Selection::default() }
}

fn hash_record(v: &Value) -> String {
    let mut hash = Hash::default();
    hash.record(v);
    hash.short()
}

/// The lines of one year.
fn year_lines(sel: &Selection, data: &CalendarData, engine: &office::Engine, year: i32) -> Result<String, String> {
    let mut out = String::new();
    // A day's calendar record comes just before its office record; they share a line.
    let mut calendar_hash = (String::new(), String::new());
    generate_year(sel, data, Some(engine), year, None, &mut |record| {
        match record {
            Record::Value(v) => match v["kind"].as_str() {
                Some("calendar_year") => writeln!(out, "{year}\tyear\t{}", hash_record(&v)),
                Some("calendar_day") => {
                    calendar_hash =
                        (hash_record(&v), v["celebration"]["name"].as_str().or(v["tempora"].as_str()).unwrap_or("").to_string());
                    Ok(())
                }
                Some("office_day") => {
                    let date = v["date"].as_str().ok_or("office_day without a date")?;
                    writeln!(out, "{date}\tday\t{}\t{}\t{}", calendar_hash.0, hash_record(&v), calendar_hash.1)
                }
                kind => return Err(format!("unexpected record {kind:?}")),
            },
            Record::Hour { name, hour } => {
                let mut hashes = Default::default();
                hash_hour(hour, &mut hashes);
                let [content, presentation, sources, decisions] = hashes.map(Hash::short);
                writeln!(out, "{}\t{name}\t{}\t{content}\t{presentation}\t{sources}\t{decisions}", hour.date, hour.form.as_str())
            }
        }
        .map_err(|e| e.to_string())
    })?;
    Ok(out)
}

/// The whole record of one cell.
fn show(cell: &str, data: &CalendarData, engine: &office::Engine) -> Result<Value, String> {
    let bad = || format!("invalid cell (use DATE/HOUR/FORM, DATE/day/calendar or DATE/day/office): {cell}");
    let [date, hour, form] = cell.split('/').collect::<Vec<_>>()[..] else { return Err(bad()) };
    let date = Date::parse(date).ok_or_else(bad)?;
    let sel = match (hour, form) {
        ("day", "calendar" | "office") => selection(&[form], &[], &[]),
        _ if office::COMPOSABLE_HOURS.contains(&hour) => selection(&["hours"], &[hour], &[PrayerForm::parse(form)?.as_str()]),
        _ => return Err(bad()),
    };
    let mut found = None;
    generate_year(&sel, data, Some(engine), date.year(), Some(&[date]), &mut |record| {
        match record {
            // The calendar group also emits its year's record.
            Record::Value(v) if v["kind"] == "calendar_year" => {}
            Record::Value(v) => found = Some(v),
            Record::Hour { name, hour } => {
                let mut v = hour_record(name, hour);
                // What the dump leaves out and the presentation hash covers.
                v["rank"] = json!(hour.rank.map(|r| r.as_str()));
                v["paschaltide"] = json!(hour.paschaltide);
                v["bare"] = json!(hour.bare);
                for (s, sec) in hour.sections.iter().enumerate() {
                    v["sections"][s]["bare"] = json!(sec.bare);
                }
                let elements =
                    hour.sections.iter().enumerate().flat_map(|(s, sec)| sec.elements.iter().enumerate().map(move |(e, el)| (s, e, el)));
                for (s, e, el) in elements {
                    if let Some(score) = &el.score {
                        v["sections"][s]["elements"][e]["score"] = json!({"gabc": score.gabc, "sets": format!("{:?}", score.sets)});
                    }
                }
                found = Some(v);
            }
        }
        Ok(())
    })?;
    found.ok_or_else(|| format!("nothing composed for {cell}"))
}

pub fn cmd_reach(data: &FsData, args: &[String], out: &mut dyn Write) -> Result<(), String> {
    let flags = Flags::parse(args, &["data", "start", "years", "show"]).map_err(|e| format!("{e}\n{USAGE}"))?;
    let start = flags.int("start", 0)?;
    let years = flags.int("years", 1)?;
    let cells = split_list(flags.str("show"));
    if !flags.rest.is_empty() || (start < 1) == cells.is_empty() || years < 1 {
        return Err(USAGE.to_string());
    }
    let named = Some(flags.str("data")).filter(|dir| !dir.is_empty()).map(FsData::new);
    let data = named.as_ref().unwrap_or(data);
    let engine = office::Engine::load(data).map_err(|e| format!("creating office engine: {e}"))?;
    let data = CalendarData::load(data)?;
    if !cells.is_empty() {
        for cell in cells {
            writeln!(out, "{}", show(&cell, &data, &engine)?).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let sel = selection(&["calendar", "office", "hours"], &office::COMPOSABLE_HOURS, &PRAYER_FORMS);
    let plan: Vec<i32> = (start..start + years).collect();
    writeln!(out, "{FORMAT}\t{start}\t{years}").map_err(|e| e.to_string())?;
    for lines in per_year(&plan, |year| year_lines(&sel, &data, &engine, year))? {
        out.write_all(lines.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use liturgy::{ElementType, VoiceRole};

    fn hour() -> OfficeHour {
        let mut e = OfficeElement::new(ElementType::Prayer, "prayer");
        e.source_ref = "ordinary/shared".into();
        e.voice = vec![VoiceSpan::new("prayer", true, Some(VoiceRole::All))];
        OfficeHour {
            form: PrayerForm::Private,
            date: Date::parse("2026-01-01").unwrap(),
            hour: "Lauds".into(),
            title: String::new(),
            season: None,
            feast: String::new(),
            rank: None,
            color: None,
            paschaltide: false,
            bare: false,
            sections: vec![OfficeSection { label: String::new(), collapsible: false, bare: false, elements: vec![e] }],
            decisions: Vec::new(),
        }
    }

    fn digest(h: &OfficeHour) -> [String; 4] {
        let mut hashes = Default::default();
        hash_hour(h, &mut hashes);
        hashes.map(Hash::short)
    }

    #[test]
    fn groups_are_independent_and_keep_positions() {
        let before = digest(&hour());
        let changed = |edit: fn(&mut OfficeHour)| {
            let mut h = hour();
            edit(&mut h);
            let after = digest(&h);
            ["content", "presentation", "sources", "decisions"]
                .into_iter()
                .zip(before.iter().zip(&after))
                .filter(|(_, (a, b))| a != b)
                .map(|(group, _)| group)
                .collect::<Vec<_>>()
        };
        assert_eq!(changed(|h| h.sections[0].elements[0].leader_slot = "officiant".into()), ["presentation"]);
        assert_eq!(changed(|h| h.sections[0].elements[0].source_refs = vec!["x".into()]), ["sources"]);
        assert_eq!(changed(|h| h.sections[0].elements[0].voice[0].text = "other".into()), ["content"]);
        assert_eq!(changed(|h| h.decisions.push(Decision::new("r", "o", ""))), ["decisions"]);
        // Fields are length-prefixed: moving text between adjacent fields is a change.
        assert_eq!(
            changed(|h| {
                h.hour = "Laud".into();
                h.title = "s".into();
            }),
            ["content"]
        );
        let inserted = changed(|h| h.sections[0].elements.insert(0, OfficeElement::new(ElementType::Prayer, "first")));
        assert_eq!(inserted, ["content", "presentation", "sources"]);
    }
}
