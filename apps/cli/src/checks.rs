//! `validate`, `audit`, and `lint`.

use std::io::Write;

use tools::fs::FsData;
use tools::review::provenance;

/// The findings are already written, so the command fails without a further message.
pub const REPORTED: &str = "";

/// `validate`: every data layer, the hour definitions, and text provenance. Every corpus
/// entry must carry a verified attestation of its current text.
pub fn cmd_validate(data: &FsData, args: &[String], out: &mut dyn Write) -> Result<(), String> {
    if !args.is_empty() {
        return Err("usage: office validate".into());
    }
    let mut errs = tools::validate::validate_calendar(data);
    errs.extend(office::validate::validate_hour_definitions(data));
    errs.extend(tools::validate::validate_texts(data));
    match provenance::scan_provenance(data) {
        Err(e) => errs.push(format!("review provenance: {e}")),
        Ok(inventory) => {
            errs.extend(provenance::unverified_entries(&inventory).into_iter().map(|e| format!("review provenance: {e}")));
        }
    }
    let io = |e: std::io::Error| e.to_string();
    if errs.is_empty() {
        writeln!(out, "All data files valid.").map_err(io)?;
        return Ok(());
    }
    writeln!(out, "Validation errors found:\n").map_err(io)?;
    for e in &errs {
        writeln!(out, "  {e}").map_err(io)?;
    }
    Err(REPORTED.into())
}

/// `audit [-year N] [--include-matins]`: placeholders and missing propers, then the composition
/// sweep of one year (and Matins coverage when `--include-matins` is passed).
pub fn cmd_audit(data: &FsData, args: &[String], out: &mut dyn Write) -> Result<(), String> {
    let flags = crate::args::Flags::parse_with_bools(args, &["year"], &["include-matins"])?;
    let year = flags.int("year", crate::commands::today().year())?;
    let report = tools::audit::run(data)?;
    write!(out, "{}", tools::audit::format_report(&report)).map_err(|e| e.to_string())?;
    let sweep = tools::audit::sweep::sweep_year(data, year).map_err(|e| format!("running sweep: {e}"))?;
    write!(out, "{}", tools::audit::sweep::format_sweep(&sweep)).map_err(|e| e.to_string())?;
    if flags.bool("include-matins") {
        let matins = tools::audit::sweep::sweep_matins_year(data, year).map_err(|e| format!("running matins sweep: {e}"))?;
        write!(out, "{}", tools::audit::sweep::format_matins_coverage(&matins)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// `lint`: mechanical findings fail; advisory ones are printed for triage.
pub fn cmd_lint(data: &FsData, args: &[String], out: &mut dyn Write) -> Result<(), String> {
    if !args.is_empty() {
        return Err("usage: office lint".into());
    }
    let report = tools::audit::lint::lint(data)?;
    let (text, failed) = tools::audit::lint::format_lint(&report);
    write!(out, "{text}").map_err(|e| e.to_string())?;
    if failed { Err(REPORTED.into()) } else { Ok(()) }
}
