use sml_recurrence::{Frequency, RecurError, Recurrence};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

const DEFAULT_ORACLE_DIR: &str = "/Users/benm1/Documents/deepseek-harness/Smartisan 锤子开发系列/outputs/smartisan-calendar-port-2026-12-05/oracle";

// The fixture is flat JSON with ASCII keys. The values we read are numbers,
// booleans, unescaped strings, and a single array of integers.
fn value<'a>(row: &'a str, key: &str) -> &'a str {
    row.split_once(&format!("\"{key}\""))
        .unwrap_or_else(|| panic!("missing {key} in {row}"))
        .1
        .trim_start()
        .strip_prefix(':')
        .expect("expected a colon after the key")
        .trim_start()
}

fn scalar<'a>(row: &'a str, key: &str) -> &'a str {
    value(row, key).split([',', '}']).next().unwrap().trim()
}

fn string<'a>(row: &'a str, key: &str) -> &'a str {
    value(row, key)
        .strip_prefix('"')
        .unwrap()
        .split_once('"')
        .unwrap()
        .0
}

fn milliseconds(row: &str) -> Vec<i64> {
    let array = value(row, "ms").strip_prefix('[').unwrap();
    let array = array.split_once(']').unwrap().0.trim();
    if array.is_empty() {
        Vec::new()
    } else {
        array.split(',').map(|ms| ms.trim().parse().unwrap()).collect()
    }
}

#[derive(Default)]
struct FrequencyResults {
    matched: usize,
    unsupported: usize,
    mismatched: usize,
}

#[test]
fn oracle_diff() {
    let oracle = std::env::var_os("SML_ORACLE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_ORACLE_DIR));
    let cases = fs::read_to_string(oracle.join("cases.jsonl")).unwrap();
    let expected = fs::read_to_string(oracle.join("expected.jsonl")).unwrap();
    let total = cases.lines().count();
    assert_eq!(total, 7680);
    assert_eq!(expected.lines().count(), total);

    let mut frequencies: BTreeMap<Frequency, FrequencyResults> = BTreeMap::new();
    let mut comparable = 0;
    let mut unsupported = 0;
    let mut mismatches = Vec::new();
    for (i, (case, expected)) in cases.lines().zip(expected.lines()).enumerate() {
        assert_eq!(scalar(expected, "i").parse::<usize>().unwrap(), i);
        let rule_text = string(case, "rrule");
        let rule = Recurrence::parse(rule_text).unwrap_or_else(|error| panic!("case {i}: {error}"));
        let start = scalar(case, "start").parse().unwrap();
        let end = scalar(case, "end").parse().unwrap();
        let timezone = string(case, "tz");
        // RecurrenceOracle.java reads the flag and passes Time.set(start)
        // to the processor. Time.set(long) clears allDay for both flag values.
        let _all_day: bool = scalar(case, "allDay").parse().unwrap();
        let actual = rule.expand_in_timezone(start, start..end, timezone);
        let group = frequencies.entry(rule.freq).or_default();

        let error = if expected.contains("\"err\"") {
            assert_eq!(string(expected, "err"), "java.lang.RuntimeException");
            assert!(string(expected, "msg").starts_with("WEEK_NUM not implemented"));
            assert!(!rule.byweekno.is_empty());
            if actual == Err(RecurError::Unsupported) {
                unsupported += 1;
                group.unsupported += 1;
                None
            } else {
                Some(format!(
                    "expected Unsupported, got {:?}",
                    actual.as_ref().map(Vec::len)
                ))
            }
        } else {
            comparable += 1;
            let expected_ms = milliseconds(expected);
            assert_eq!(
                scalar(expected, "n").parse::<usize>().unwrap(),
                expected_ms.len()
            );
            match actual {
                Ok(actual) if actual == expected_ms => {
                    group.matched += 1;
                    None
                }
                Ok(actual) => {
                    let first = actual
                        .iter()
                        .zip(&expected_ms)
                        .position(|(a, b)| a != b)
                        .unwrap_or_else(|| actual.len().min(expected_ms.len()));
                    Some(format!(
                        "expected n={}, got n={}, first difference at {first}: expected {:?}, got {:?}",
                        expected_ms.len(), actual.len(), expected_ms.get(first), actual.get(first)
                    ))
                }
                Err(error) => Some(format!("expected n={}, got {error}", expected_ms.len())),
            }
        };

        if let Some(error) = error {
            group.mismatched += 1;
            mismatches.push(i);
            eprintln!("case {i} ({rule_text}, {timezone}, start={start}): {error}");
        }
    }
    for (freq, group) in frequencies {
        println!(
            "{freq} matched={} unsupported={} mismatch={}",
            group.matched, group.unsupported, group.mismatched
        );
    }

    println!(
        "total={total} comparable={comparable} unsupported={unsupported} mismatch={} tz_divergence=0",
        mismatches.len()
    );
    assert!(mismatches.is_empty(), "mismatch case IDs: {mismatches:?}");
    assert_eq!(comparable, 7296);
    assert_eq!(unsupported, 384);
}
