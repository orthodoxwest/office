//! Evidence for the reviewed commemoration inventory, independent of the dump hashes.
use std::fmt::Write as _;

use calendar::Decision;
use serde_json::Value;

// Version 3 retains the version 2 hash grid and changes only the merge evidence.
pub(super) const FORMAT: &str = "office-reach/3";

pub(super) fn write_merges(out: &mut String, date: &str, surface: &str, _feast: &Value, decisions: &[Decision]) -> Result<(), String> {
    for Decision { rule, outcome: _, detail, commemoration_match } in decisions {
        if !matches!(rule.as_str(), "commemoration:matches-winner" | "commemoration:duplicate-name") {
            if commemoration_match.is_some() {
                return Err(format!("{date}: unexpected commemoration match for {rule}"));
            }
            continue;
        }
        let evidence = commemoration_match.as_ref().ok_or_else(|| format!("{date}: missing evidence for {rule}"))?;
        let principal = evidence.principal_id.as_deref().unwrap_or("");
        let dropped = detail.as_deref().ok_or_else(|| format!("{date}: missing dropped ID for {rule}"))?;
        let fields = [surface, principal, rule, &evidence.kept_id, &evidence.kept_key, dropped, &evidence.dropped_key];
        if fields.iter().any(|field| field.contains(['\t', '\r', '\n'])) {
            return Err(format!("{date}: invalid delimiter in {rule} evidence"));
        }
        writeln!(out, "{date}\tmerge\t{}", fields.join("\t")).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use calendar::{Category, Color, Date, Feast, Rank, Season, occurrence::resolve_day};
    use office::concurrence::{VespersOffice, resolve_concurrence};

    #[test]
    fn no_principal_at_occurrence_or_unowned_vespers() {
        let memorial = |id: &str, name: &str| Feast::synthetic(id, name, Rank::Commemoration, Color::Red, Category::Martyr);
        let mut companion = memorial("companion", "St. Paul, Apostle");
        // An apostolic companion survives to II Vespers and can meet tomorrow's memorial.
        companion.companion_of = Some("peter".into());
        let (today, _) = resolve_day(
            Date::new(2028, 1, 29),
            &[companion.into(), memorial("also-today", "St Paul of Tarsus").into()],
            Season::Epiphany,
            Color::Green,
            &[],
        );
        let (tomorrow, _) =
            resolve_day(Date::new(2028, 1, 30), &[memorial("tomorrow", "St Paul, Martyr").into()], Season::Epiphany, Color::Green, &[]);
        assert!(today.celebration.is_none());
        let vespers = resolve_concurrence(&today, &tomorrow);
        assert!(matches!(vespers.office, VespersOffice::Unowned));
        let mut out = String::new();
        let date = today.date.to_string();
        write_merges(&mut out, &date, "occurrence", &Value::Null, &today.occurrence_decisions).unwrap();
        write_merges(&mut out, &date, "vespers", &Value::Null, &vespers.decisions).unwrap();
        // scripts/test_reach.py feeds these same rows to the reader.
        assert_eq!(out, include_str!("../../../../tests/fixtures/reach-unowned.tsv"));
    }

    #[test]
    fn winner_is_the_principal_at_the_match_even_when_vespers_has_no_owner() {
        let winner = Feast::synthetic("paul", "St Paul, Apostle", Rank::Double, Color::Red, Category::Apostle);
        let comm = Feast::synthetic("dated", "St Paul of Tarsus", Rank::Commemoration, Color::Red, Category::Martyr);
        let (_, decisions) = calendar::commemoration::dedupe_commemorations(Some(&winner), &[comm.into()]);
        let mut out = String::new();
        write_merges(&mut out, "2028-01-29", "vespers", &Value::Null, &decisions).unwrap();
        assert_eq!(out, "2028-01-29\tmerge\tvespers\tpaul\tcommemoration:matches-winner\tpaul\tst paul\tdated\tst paul of tarsus\n");
    }

    #[test]
    fn unknown_rules_cannot_hide_match_evidence() {
        let comm = Feast::synthetic("dated", "St Paul", Rank::Commemoration, Color::Red, Category::Martyr);
        let winner = Feast::synthetic("paul", "St Paul, Apostle", Rank::Double, Color::Red, Category::Apostle);
        let (_, mut decisions) = calendar::commemoration::dedupe_commemorations(Some(&winner), &[comm.into()]);
        decisions[0].rule = "commemoration:new-match".into();
        let mut out = String::new();
        let error = write_merges(&mut out, "2028-01-29", "occurrence", &Value::Null, &decisions).unwrap_err();
        assert!(error.contains("commemoration:new-match"));

        let ordinary = Decision::new("commemoration:cap", "truncated", "dated");
        write_merges(&mut out, "2028-01-29", "occurrence", &Value::Null, &[ordinary]).unwrap();
        assert!(out.is_empty());
    }

    #[test]
    fn missing_evidence_is_fatal() {
        let decision = Decision::new("commemoration:duplicate-name", "suppressed", "dropped");
        assert!(write_merges(&mut String::new(), "2028-01-29", "occurrence", &Value::Null, &[decision]).is_err());
    }
}
