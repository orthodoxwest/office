//! Only installed in an archived pre-Reach parent. Its calendar recorded just the
//! dropped ID. Keep the original evidence without guessing the other participant.
use std::fmt::Write as _;

use calendar::Decision;
use serde_json::Value;

pub(super) const FORMAT: &str = "office-reach/2";

pub(super) fn write_merges(out: &mut String, date: &str, surface: &str, feast: &Value, decisions: &[Decision]) -> Result<(), String> {
    let principal = feast["id"].as_str().unwrap_or("");
    for decision in decisions {
        let rule = &decision.rule;
        if matches!(rule.as_str(), "commemoration:matches-winner" | "commemoration:duplicate-name") {
            let dropped = decision.detail.as_deref().unwrap_or("");
            writeln!(out, "{date}\tmerge\t{surface}\t{principal}\t{rule}\t{dropped}").map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
