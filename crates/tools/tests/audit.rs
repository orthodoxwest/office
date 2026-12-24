//! Corpus completeness and sweep invariants that `office audit` checks.

use std::path::Path;

use tools::audit::sweep::{format_sweep, sweep_matins_year, sweep_year};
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
    assert_eq!(matins.total_days, 365);
}
