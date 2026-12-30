//! Corpus completeness and sweep invariants that `office audit` checks, including Matins.

use std::collections::HashSet;
use std::path::Path;

use calendar::{CalendarData, MoveableDates};
use liturgy::PrayerForm;
use office::Engine;
use tools::audit::sweep::{format_matins_coverage, format_sweep, sweep_matins_year, sweep_year};
use tools::audit::{format_report, run};
use tools::fs::FsData;

fn repo_data() -> FsData {
    FsData::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"))
}

#[test]
fn audit_invariants_hold() {
    let src = repo_data();
    let report = run(&src).expect("running audit");
    let formatted = format_report(&report);
    assert!(report.placeholders.is_empty(), "placeholder corpus entries found:\n{formatted}");
    assert!(report.gaps.is_empty(), "missing propers or unsuppressed commons fallbacks found:\n{formatted}");
    assert!(report.missing_prop_name.is_empty(), "feasts missing ProperName found:\n{formatted}");
    assert!(report.flat_proper_antiphons.is_empty(), "flat proper psalm antiphons found:\n{formatted}");
    assert!(report.flat_common_antiphons.is_empty(), "flat common psalm antiphons found:\n{formatted}");
    assert!(report.mixed_register.is_empty(), "mixed-register corpus entries found:\n{formatted}");
    assert!(report.modern_collects.is_empty(), "modern-pronoun collects found:\n{formatted}");
}

#[test]
fn composition_sweep_2026_is_clean() {
    let src = repo_data();
    let sweep = sweep_year(&src, 2026).expect("sweeping 2026");
    assert!(sweep.ordinary_fallbacks.is_empty(), "unexpected ordinary fallbacks on Double+ days in 2026:\n{}", format_sweep(&sweep));
    let matins = sweep_matins_year(&src, 2026).expect("sweeping matins 2026");
    let summary = format_matins_coverage(&matins);
    assert_eq!(matins.total_days, 365, "{summary}");
    assert_eq!(matins.nocturn1_lessons_days + matins.nocturn1_rubric_days, 365, "every day must account for Nocturn I:\n{summary}");
    assert_eq!(matins.nocturn2_rubric_days, 0, "unexpected Nocturn II rubric fallback:\n{summary}");
    assert_eq!(matins.nocturn3_rubric_days, 0, "unexpected Nocturn III rubric fallback:\n{summary}");
    assert_eq!(matins.gospel_populated_days, matins.twelve_lesson_days, "every 12-lesson day must have a Matins Gospel:\n{summary}");
    assert_eq!(matins.gospel_rubric_days, 0, "unexpected Matins Gospel rubric fallback:\n{summary}");
    assert_eq!(matins.responsory_rubric_days, 0, "unexpected Matins responsory placeholder:\n{summary}");
}

/// Sweeps Matins across ordinary, leap, early/late Easter, and Sunday-All-Souls years in all three
/// prayer forms so regressions in non-2026 calendars cannot slip into release.
#[test]
fn matins_invariants_hold_across_calendar_shapes() {
    let src = repo_data();
    let engine = Engine::load(&src).expect("engine");
    let data = CalendarData::load(&src).expect("calendar data");
    for year in [2026, 2027, 2028, 2031, 2032] {
        let days = tools::year::office_days(&data, year).expect("office days");
        let moveable = MoveableDates::compute(year);
        for day in &days {
            for form in PrayerForm::ALL {
                let hour = engine.compose_hour("matins", day, &moveable, form).unwrap_or_else(|e| panic!("{} {form:?}: {e}", day.date));
                let mut labels = HashSet::new();
                for sec in &hour.sections {
                    assert!(sec.label.is_empty() || labels.insert(&sec.label), "{} {form:?}: duplicate section {}", day.date, sec.label);
                    for el in &sec.elements {
                        assert!(!el.text.contains("[Text not found"), "{} {form:?}: {}", day.date, el.text);
                        assert!(!el.text.contains("[Preview TODO"), "{} {form:?}: {}", day.date, el.text);
                        assert!(
                            !el.text.contains("(N.)") && !el.text.contains(" N.") && !el.text.starts_with("N."),
                            "{} {form:?}: unresolved N. in {}: {}",
                            day.date,
                            el.source_ref,
                            el.text
                        );
                        assert!(
                            !el.text.lines().any(|l| l.trim().starts_with('#')),
                            "{} {form:?}: leaked comment in {}",
                            day.date,
                            el.source_ref
                        );
                        assert_ne!(el.source_ref, "ordinary/matins/gospel-rubric", "{} {form:?}: missing Gospel", day.date);
                        assert_ne!(el.source_ref, "ordinary/matins/responsory-placeholder", "{} {form:?}: missing responsory", day.date);
                    }
                }
            }
        }
    }
}
