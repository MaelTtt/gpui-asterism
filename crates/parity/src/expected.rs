//! `parity/expected-failures.json`: the captures that fail for a reason only
//! GPUI can remove, each with the very findings it fails with.

use serde::Deserialize;

use crate::compare::CaseResult;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExpectedFailure {
    /// The Astryx export name, such as `Button`.
    pub component: String,
    pub case: String,
    /// The themes and modes it fails in, such as `butter-light`.
    pub captures: Vec<String>,
    /// What stands in the way, and where `docs/known-gaps.md` says so.
    pub reason: String,
    /// Every finding of each of those captures, as the report words it.
    pub findings: Vec<String>,
    /// Every finding as measured on lavapipe, which CI renders on, where its
    /// rounding of a blended color gives other numbers than a GPU's.
    #[serde(default)]
    pub findings_on_lavapipe: Option<Vec<String>>,
}

impl ExpectedFailure {
    /// The listed findings `found` lacks, and whether `found` has others.
    fn differs(listed: &[String], found: &[String]) -> (Vec<String>, bool) {
        let mut gone = listed.to_vec();
        let mut unlisted = false;
        for finding in found {
            match gone.iter().position(|listed| listed == finding) {
                Some(at) => {
                    gone.remove(at);
                }
                None => unlisted = true,
            }
        }
        (gone, unlisted)
    }
}

pub(crate) fn read() -> Result<Vec<ExpectedFailure>, String> {
    serde_json::from_str(include_str!("../../../parity/expected-failures.json"))
        .map_err(|e| format!("parity/expected-failures.json: {e}"))
}

/// Marks a failing `result` as expected when its findings are those listed
/// for it on one renderer, no more and no fewer. Otherwise it fails, also when
/// it would have passed: a listed finding that is gone has to leave the list.
pub(crate) fn apply(expected: &[ExpectedFailure], component: &str, result: &mut CaseResult) {
    let capture = format!("{}-{}", result.theme, result.mode);
    let Some(entry) = expected.iter().find(|e| {
        e.component == component && e.case == result.case && e.captures.contains(&capture)
    }) else {
        return;
    };
    let differs = |listed: &[String]| ExpectedFailure::differs(listed, &result.findings);
    let (gone, unlisted) = differs(&entry.findings);
    let as_on_lavapipe = entry
        .findings_on_lavapipe
        .as_deref()
        .is_some_and(|listed| differs(listed) == (Vec::new(), false));
    if gone.is_empty() && !unlisted || as_on_lavapipe {
        result.expected = Some(entry.reason.clone());
        return;
    }
    result.pass = false;
    result.findings.extend(gone.into_iter().map(|finding| {
        format!("no longer found, but in parity/expected-failures.json: {finding}")
    }));
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, fs, path::PathBuf};

    use super::*;
    use crate::{combos, format::CaseFile};

    fn result(mode: &str, findings: &[&str]) -> CaseResult {
        CaseResult {
            theme: "butter".into(),
            mode: mode.into(),
            case: "cut".into(),
            pass: findings.is_empty(),
            expected: None,
            findings: findings.iter().map(ToString::to_string).collect(),
            notes: Vec::new(),
            differing_pixels: 0,
            max_delta: 0,
            diff_bounds: None,
            diff_image: None,
        }
    }

    /// What is left of `findings` for a component with "a: 1" and "b: 2"
    /// listed for `cut` in butter light.
    fn applied(component: &str, mode: &str, findings: &[&str]) -> CaseResult {
        let expected = [ExpectedFailure {
            component: "Chat".into(),
            case: "cut".into(),
            captures: vec!["butter-light".into()],
            reason: "GPUI".into(),
            findings: vec!["a: 1".into(), "b: 2".into()],
            findings_on_lavapipe: Some(vec!["a: 1".into(), "b: 9".into()]),
        }];
        let mut result = result(mode, findings);
        apply(&expected, component, &mut result);
        result
    }

    #[test]
    fn only_the_listed_findings_are_expected() {
        let expected = applied("Chat", "light", &["b: 2", "a: 1"]);
        assert_eq!(expected.expected.as_deref(), Some("GPUI"));
        assert!(!expected.pass, "it still does not match");

        for findings in [
            &["a: 1", "b: 2", "c: 3"][..],
            &["a: 1", "b: 3"],
            &["a: 1", "b: 2", "b: 2"],
        ] {
            let other = applied("Chat", "light", findings);
            assert!(other.expected.is_none() && !other.pass, "{findings:?}");
        }
        for elsewhere in [
            applied("Chat", "dark", &["a: 1", "b: 2"]),
            applied("Other", "light", &["a: 1", "b: 2"]),
        ] {
            assert!(elsewhere.expected.is_none() && elsewhere.findings.len() == 2);
        }
    }

    #[test]
    fn a_renderer_has_to_give_one_whole_list() {
        let on_lavapipe = applied("Chat", "light", &["a: 1", "b: 9"]);
        assert_eq!(on_lavapipe.expected.as_deref(), Some("GPUI"));
        for findings in [
            // Between the two, both at once, and only part of one.
            &["a: 1", "b: 5"][..],
            &["a: 1", "b: 2", "b: 9"],
            &["b: 9"],
        ] {
            let other = applied("Chat", "light", findings);
            assert!(other.expected.is_none() && !other.pass, "{findings:?}");
        }
    }

    #[test]
    fn a_failure_that_is_gone_has_to_leave_the_list() {
        for (findings, gone) in [(&[][..], 2), (&["a: 1"], 1)] {
            let result = applied("Chat", "light", findings);
            assert!(result.expected.is_none() && !result.pass, "{findings:?}");
            let named = result
                .findings
                .iter()
                .filter(|f| f.starts_with("no longer found"))
                .count();
            assert_eq!(named, gone, "{findings:?}");
        }
    }

    #[test]
    fn every_entry_names_a_case_and_its_captures_once() {
        let cases = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../parity/cases");
        let mut seen = BTreeSet::new();
        for e in read().expect("a readable list") {
            let at = format!("{} {}", e.component, e.case);
            let path = cases.join(format!("{}.json", e.component.to_lowercase()));
            let text = fs::read_to_string(&path).expect(&at);
            let file: CaseFile = serde_json::from_str(&text).expect(&at);
            assert_eq!(file.component, e.component);
            assert!(file.cases.iter().any(|c| c.name == e.case), "{at}");
            assert!(!e.reason.is_empty() && !e.findings.is_empty(), "{at}");
            assert!(!e.captures.is_empty(), "{at}");
            assert_ne!(e.findings_on_lavapipe.as_ref(), Some(&e.findings), "{at}");
            assert_ne!(e.findings_on_lavapipe, Some(Vec::new()), "{at}");
            for capture in e.captures {
                let known = combos::parse(&capture.replace('-', ":"));
                assert!(known.is_ok(), "{at}: {known:?}");
                assert!(seen.insert(format!("{at} {capture}")), "{at} {capture}");
            }
        }
    }
}
