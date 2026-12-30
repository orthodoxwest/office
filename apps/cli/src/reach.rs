//! `office reach`: one line of short hashes for every day and every composed hour, so
//! `scripts/reach.py` can say which days, hours and prayer forms a change moved. Hours are hashed
//! straight from the document model; the exhaustive patterns in `hash_hour` make a new document
//! field a compile error until it is assigned a group.
use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash as _, Hasher};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

use calendar::{CalendarData, Date, Decision};
use liturgy::{
    ChantScore, ElementType, OfficeElement, OfficeHour, OfficeSection, PostureAnchor, PostureCue, PrayerForm, RubricSpan, ScoreSpan,
    Unrepeated, VoiceSpan,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::args::{Flags, split_list};
use crate::dump::{PRAYER_FORMS, PRIME_MARTYROLOGY, Record, Selection, check_record, generate_year, hour_record};
use tools::fs::FsData;

mod merges;
use merges::{FORMAT, write_merges};

const USAGE: &str = "usage: office reach [-data DIR] -start YEAR [-years N]
       office reach [-data DIR] -show CELL,...

The first prints, tab-separated, a line per year (YEAR, year, hash), a line per day (DATE, day,
calendar hash, office hash, merge count), a line per fuzzy commemoration merge (DATE, merge,
surface, optional principal, rule, kept ID, kept key, dropped ID, dropped key) and a line per
hour (DATE, HOUR, FORM, then the hashes of its words, presentation, sources and decisions,
plus a sampling key). prime-martyrology is Prime with the optional reading enabled.
-show prints whole records, one JSON line per cell
(DATE/HOUR/FORM, DATE/day/calendar, DATE/day/office or YEAR/year/calendar).
-data overrides the default data directory.";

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
    /// The first 64 bits, enough to tell a cell's two sides apart across the 28-year sweep.
    fn short(self) -> String {
        self.state.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect()
    }
}

fn score_span_str(span: ScoreSpan) -> &'static str {
    match span {
        ScoreSpan::FirstStanza => "first-stanza",
        ScoreSpan::WholeHymn => "whole-hymn",
        ScoreSpan::Antiphon => "antiphon",
    }
}

/// Feeds one composed hour into its group hashes. Every field is length- or count-prefixed, so
/// the encoding is unambiguous; the date is part of every group and the section and element
/// structure of every group but decisions.
fn hash_hour(h: &OfficeHour, hashes: &mut [Hash; 4], display_text: impl Fn(&OfficeElement) -> String) {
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
    // The separate merge inventory checks the matching evidence at occurrence and Vespers.
    for Decision { rule, outcome, detail, .. } in decisions {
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
            // A display rule can change without touching the underlying words. Preserve the
            // announced opening, but keep ordinary wording edits confined to the words group.
            let displayed = display_text(e);
            let derived = (*kind == ElementType::Antiphon && *announce) || displayed != *text;
            presentation.opt(derived.then_some(displayed.as_str()));
            presentation.bool(*announce);
            match unrepeated {
                None => presentation.bool(false),
                Some(Unrepeated { words, named }) => {
                    presentation.bool(true);
                    presentation.count(*words);
                    presentation.str(named);
                }
            }
            presentation.str(leader_slot);
            match score {
                None => presentation.bool(false),
                Some(ChantScore { gabc, sets }) => {
                    presentation.bool(true);
                    presentation.str(gabc);
                    presentation.str(score_span_str(*sets));
                }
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

/// A hint for picking examples only. Subtracting two sums cancels unchanged elements,
/// so a rare lesson edit can stand out alongside a widespread rubric insertion.
/// The four ordered hashes above alone determine whether the hour changed.
fn sample_key(hour: &OfficeHour) -> u64 {
    let mut sum = 0u64;
    for e in hour.sections.iter().flat_map(|s| &s.elements) {
        let mut hash = DefaultHasher::new();
        (e.kind.as_str(), &e.label, &e.text, &e.rubric, &e.source_ref).hash(&mut hash);
        sum = sum.wrapping_add(hash.finish());
    }
    sum
}

/// The lines of one year.
fn year_lines(sel: &Selection, data: &CalendarData, engine: &office::Engine, year: i32) -> Result<String, String> {
    let mut out = String::new();
    // A day's calendar record comes just before its office record; they share a line.
    let mut calendar_day: Option<(String, String, String)> = None;
    let fmt_err = |e: std::fmt::Error| e.to_string();
    generate_year(sel, data, Some(engine), year, None, &mut |record| match record {
        Record::Value(v, decisions) => {
            check_record(&v)?;
            match v["kind"].as_str() {
                Some("calendar_year") => writeln!(out, "{year}\tyear\t{}", hash_record(&v)).map_err(fmt_err),
                Some("calendar_day") => {
                    let date = v["date"].as_str().ok_or("calendar_day without a date")?.to_string();
                    let mut merges = String::new();
                    write_merges(&mut merges, &date, "occurrence", &v["celebration"], decisions)?;
                    calendar_day = Some((date, hash_record(&v), merges));
                    Ok(())
                }
                Some("office_day") => {
                    let date = v["date"].as_str().ok_or("office_day without a date")?;
                    let (cal_date, cal_hash, mut merges) =
                        calendar_day.take().ok_or_else(|| format!("office_day without calendar_day for {date}"))?;
                    if cal_date != date {
                        return Err(format!("calendar_day {cal_date} paired with office_day {date}"));
                    }
                    write_merges(&mut merges, date, "vespers", &v["vespers"]["feast"], decisions)?;
                    writeln!(out, "{date}\tday\t{cal_hash}\t{}\t{}", hash_record(&v), merges.lines().count()).map_err(fmt_err)?;
                    out.push_str(&merges);
                    Ok(())
                }
                kind => Err(format!("unexpected record {kind:?}")),
            }
        }
        Record::Hour { name, hour } => {
            let mut hashes = Default::default();
            hash_hour(hour, &mut hashes, OfficeElement::display_text);
            let [content, presentation, sources, decisions] = hashes.map(Hash::short);
            writeln!(
                out,
                "{}\t{name}\t{}\t{content}\t{presentation}\t{sources}\t{decisions}\t{:016x}",
                hour.date,
                hour.form.as_str(),
                sample_key(hour)
            )
            .map_err(fmt_err)
        }
    })?;
    if let Some((date, _, _)) = calendar_day {
        return Err(format!("calendar_day without office_day for {date}"));
    }
    Ok(out)
}

/// The whole record of one cell.
fn show(cell: &str, data: &CalendarData, engine: &office::Engine) -> Result<Value, String> {
    let bad = || format!("invalid cell (use DATE/HOUR/FORM, DATE/day/calendar, DATE/day/office or YEAR/year/calendar): {cell}");
    let [when, hour, form] = cell.split('/').collect::<Vec<_>>()[..] else { return Err(bad()) };
    if hour == "year" && form == "calendar" {
        let year: i32 = when.parse().map_err(|_| bad())?;
        if year < 1 {
            return Err(bad());
        }
        let sel = selection(&["calendar"], &[], &[]);
        let mut found = None;
        generate_year(&sel, data, None, year, Some(&[]), &mut |record| {
            if let Record::Value(v, _) = record
                && v["kind"] == "calendar_year"
            {
                check_record(&v)?;
                found = Some(v);
            }
            Ok(())
        })?;
        return found.ok_or_else(|| format!("nothing composed for {cell}"));
    }
    let date = Date::parse(when).ok_or_else(bad)?;
    let sel = match (hour, form) {
        ("day", "calendar" | "office") => selection(&[form], &[], &[]),
        _ if !form.is_empty() && (office::COMPOSABLE_HOURS.contains(&hour) || hour == PRIME_MARTYROLOGY) => {
            selection(&["hours"], &[hour], &[PrayerForm::parse(form)?.as_str()])
        }
        _ => return Err(bad()),
    };
    let mut found = None;
    generate_year(&sel, data, Some(engine), date.year(), Some(&[date]), &mut |record| {
        match record {
            // The calendar group also emits its year's record.
            Record::Value(v, _) if v["kind"] == "calendar_year" => {}
            Record::Value(v, _) => {
                check_record(&v)?;
                found = Some(v);
            }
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
                        v["sections"][s]["elements"][e]["score"] = json!({"gabc": score.gabc, "sets": score_span_str(score.sets)});
                    }
                }
                found = Some(v);
            }
        }
        Ok(())
    })?;
    found.ok_or_else(|| format!("nothing composed for {cell}"))
}

pub fn cmd_reach(default_data: &FsData, args: &[String], out: &mut dyn Write) -> Result<(), String> {
    let flags = Flags::parse(args, &["data", "start", "years", "show"]).map_err(|e| format!("{e}\n{USAGE}"))?;
    let start = flags.int("start", 0)?;
    let years = flags.int("years", 1)?;
    let cells = split_list(flags.str("show"));
    if !flags.rest.is_empty() || (start < 1) == cells.is_empty() || years < 1 {
        return Err(USAGE.to_string());
    }
    let named = Some(flags.str("data")).filter(|dir| !dir.is_empty()).map(FsData::new);
    let data = named.as_ref().unwrap_or(default_data);
    let engine = office::Engine::load(data).map_err(|e| format!("creating office engine: {e}"))?;
    let data = CalendarData::load(data)?;
    if !cells.is_empty() {
        for cell in cells {
            writeln!(out, "{}", show(&cell, &data, &engine)?).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let end = start.checked_add(years).ok_or("year range overflows")?;
    let mut sel = selection(&["calendar", "office", "hours"], &office::COMPOSABLE_HOURS, &PRAYER_FORMS);
    sel.hours.push(PRIME_MARTYROLOGY.into());
    let plan: Vec<i32> = (start..end).collect();
    writeln!(out, "{FORMAT}\t{start}\t{years}").map_err(|e| e.to_string())?;
    for lines in per_year(&plan, |year| year_lines(&sel, &data, &engine, year))? {
        out.write_all(lines.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use calendar::Rank;
    use liturgy::VoiceRole;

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
        hash_hour(h, &mut hashes, OfficeElement::display_text);
        hashes.map(Hash::short)
    }

    fn repo_data() -> FsData {
        FsData::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"))
    }

    #[test]
    fn a_display_only_edit_to_a_repeated_antiphon_changes_presentation() {
        let mut h = hour();
        let antiphon = OfficeElement::new(ElementType::Antiphon, "Come * let us adore.");
        assert!(!antiphon.announce);
        h.sections[0].elements[0] = antiphon;
        let before = digest(&h);

        // Simulate a change to display_text() with the same composed document.
        let mut hashes = Default::default();
        hash_hour(&h, &mut hashes, |_| "Come.".into());
        let after = hashes.map(Hash::short);
        assert_ne!(before[1], after[1]);
        assert_eq!(before[0], after[0]);
        assert_eq!(before[2..], after[2..]);
    }

    #[test]
    fn groups_are_independent_and_keep_positions() {
        let before = digest(&hour());
        assert!(before.iter().all(|h| h.len() == 16), "expected 64-bit hex hashes: {before:?}");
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
        assert_eq!(changed(|h| h.sections[0].elements[0].text = "other prayer".into()), ["content"]);
        assert_eq!(changed(|h| h.rank = Some(Rank::Double)), ["presentation"]);
        assert_eq!(changed(|h| h.paschaltide = true), ["presentation"]);
        assert_eq!(changed(|h| h.bare = true), ["presentation"]);
        assert_eq!(changed(|h| h.sections[0].bare = true), ["presentation"]);
        assert_eq!(changed(|h| h.sections[0].elements[0].leader_slot = "officiant".into()), ["presentation"]);
        assert_eq!(
            changed(|h| {
                h.sections[0].elements[0].unrepeated = Some(Unrepeated { words: 2, named: "Praise ye".into() });
            }),
            ["presentation"]
        );
        assert_eq!(
            changed(|h| {
                h.sections[0].elements[0].score = Some(ChantScore { gabc: "(c4) A(f)".into(), sets: ScoreSpan::FirstStanza });
            }),
            ["presentation"]
        );
        assert_eq!(changed(|h| h.sections[0].elements[0].source_refs = vec!["x".into()]), ["sources"]);
        assert_eq!(changed(|h| h.sections[0].elements[0].voice[0].text = "other".into()), ["content"]);
        assert_eq!(changed(|h| h.decisions.push(Decision::new("r", "o", ""))), ["decisions"]);
        // An announced antiphon's opening affects both words and presentation.
        assert_eq!(
            changed(|h| {
                let mut ant = OfficeElement::new(ElementType::Antiphon, "Come * let us adore.");
                ant.announce = true;
                h.sections[0].elements[0] = ant;
            }),
            ["content", "presentation", "sources"]
        );
        let mut ant_hour = hour();
        ant_hour.sections[0].elements[0] = OfficeElement::new(ElementType::Antiphon, "Come * let us adore.");
        ant_hour.sections[0].elements[0].announce = true;
        let ant_before = digest(&ant_hour);
        ant_hour.sections[0].elements[0].text = "Come * let us sing.".into();
        let ant_after_tail = digest(&ant_hour);
        // Changing text after the mediant keeps the announced incipit unchanged.
        assert_ne!(ant_before[0], ant_after_tail[0]);
        assert_eq!(ant_before[1], ant_after_tail[1]);
        ant_hour.sections[0].elements[0].text = "Arise * let us sing.".into();
        let ant_after_head = digest(&ant_hour);
        assert_ne!(ant_after_tail[1], ant_after_head[1]);
        // Score presence and span are framed unambiguously.
        let mut scored = hour();
        scored.sections[0].elements[0].score = Some(ChantScore { gabc: "(c4) A(f)".into(), sets: ScoreSpan::FirstStanza });
        let first_stanza = digest(&scored);
        scored.sections[0].elements[0].score = Some(ChantScore { gabc: "(c4) A(f)".into(), sets: ScoreSpan::WholeHymn });
        assert_ne!(first_stanza[1], digest(&scored)[1]);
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

    #[test]
    fn show_uses_explicit_data_and_includes_optional_prime() {
        let dir = repo_data().dir;
        let args: Vec<String> =
            ["-data", dir.to_str().unwrap(), "-show", "2026/year/calendar,2026-01-01/day/calendar,2026-01-01/lauds/private,2026-01-01/prime/private,2026-01-01/prime-martyrology/private"]
                .into_iter()
                .map(str::to_string)
                .collect();
        let mut buf = Vec::new();
        cmd_reach(&FsData::new("missing"), &args, &mut buf).unwrap();
        let out = String::from_utf8(buf).unwrap();
        let records: Vec<Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(records.len(), 5);
        assert_ne!(records[3]["sections"], records[4]["sections"]);
        assert_eq!(records[0]["kind"], "calendar_year");
        assert_eq!(records[1]["kind"], "calendar_day");
        assert_eq!(records[2]["kind"], "hour");

        // Empty prayer form must be rejected rather than defaulting to private.
        let bad: Vec<String> = ["-data", dir.to_str().unwrap(), "-show", "2026-01-01/lauds/"].into_iter().map(str::to_string).collect();
        let mut err_buf = Vec::new();
        assert!(cmd_reach(&FsData::new("missing"), &bad, &mut err_buf).is_err());
    }

    #[test]
    fn year_lines_emits_year_day_merge_and_hour_records() {
        let src = repo_data();
        let engine = office::Engine::load(&src).unwrap();
        let data = CalendarData::load(&src).unwrap();
        let sel = selection(&["calendar", "office", "hours"], &["lauds"], &["private"]);
        let lines = year_lines(&sel, &data, &engine, 2026).unwrap();
        assert!(lines.lines().any(|l| l.starts_with("2026\tyear\t")));
        assert!(lines.lines().any(|l| l.starts_with("2026-01-01\tday\t")));
        assert!(lines.lines().any(|l| l.starts_with("2026-01-01\tlauds\tprivate\t")));
        assert!(lines.lines().any(|l| l.contains("\tmerge\t")));
    }
}
