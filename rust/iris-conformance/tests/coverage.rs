//! The coverage map of the 1.0 Specification links live cases to every rule
//! heading and every registered code.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use gecode_iris_conformance::case::discover_for_version;
use serde_json::Value;

/// The normative chapters that the map follows heading by heading.
const CHAPTERS: [&str; 5] = ["values", "reading", "operations", "data", "errors"];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn map() -> String {
    fs::read_to_string(repository().join("conformance/COVERAGE-1.0.md")).unwrap()
}

/// The GitHub anchor of a heading.
fn anchor(heading: &str) -> String {
    heading
        .chars()
        .filter_map(|character| match character {
            ' ' => Some('-'),
            '-' | '_' => Some(character),
            _ if character.is_alphanumeric() => Some(character.to_ascii_lowercase()),
            _ => None,
        })
        .collect()
}

/// The `##` and `###` headings of a chapter outside code blocks.
fn headings(chapter: &str) -> Vec<String> {
    let path = repository().join(format!("spec/1.0/{chapter}.md"));
    let mut fenced = false;
    let mut found = Vec::new();
    for line in fs::read_to_string(path).unwrap().lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        } else if !fenced && (line.starts_with("## ") || line.starts_with("### ")) {
            found.push(anchor(line.trim_start_matches('#').trim()));
        }
    }
    found
}

/// The link targets of a Markdown line, in order.
fn links(line: &str) -> Vec<&str> {
    line.split("](")
        .skip(1)
        .filter_map(|rest| rest.split_once(')').map(|(target, _)| target))
        .collect()
}

/// The table rows under each heading of the map, keyed by the heading's
/// link target.
fn sections(map: &str) -> BTreeMap<String, Vec<String>> {
    let mut sections = BTreeMap::new();
    let mut current = None;
    for line in map.lines() {
        if line.starts_with('#') {
            current = links(line).first().map(|target| target.to_string());
            if let Some(target) = &current {
                sections.entry(target.clone()).or_insert_with(Vec::new);
            }
        } else if let Some(target) = &current
            && line.starts_with("| ")
            && !line.starts_with("| Rule |")
            && !line.starts_with("| Code |")
        {
            sections.get_mut(target).unwrap().push(line.to_owned());
        }
    }
    sections
}

/// Every case of the 1.0 suite and the format library.
fn discovered() -> BTreeSet<PathBuf> {
    let roots = [
        repository().join("conformance/cases/1.0"),
        repository().join("formats"),
    ];
    discover_for_version(&roots, "1.0", None)
        .unwrap()
        .into_iter()
        .map(|case| case.canonicalize().unwrap())
        .collect()
}

/// The case directory that a link of the map names.
fn case_directory(target: &str) -> PathBuf {
    let path = repository().join("conformance").join(target);
    path.canonicalize()
        .unwrap_or_else(|error| panic!("{target}: {error}"))
}

/// The codes that a case expects, as its error or as catalog rejections.
fn expected_codes(case: &Path) -> BTreeSet<String> {
    let mut codes = BTreeSet::new();
    for name in ["error.json", "expected.json"] {
        let Ok(text) = fs::read_to_string(case.join(name)) else {
            continue;
        };
        let document: Value = serde_json::from_str(&text).unwrap();
        if name == "error.json" {
            codes.insert(document["code"].as_str().unwrap().to_owned());
        }
        for entry in document["catalog"].as_array().into_iter().flatten() {
            if let Some(code) = entry["rejection"]["code"].as_str() {
                codes.insert(code.to_owned());
            }
        }
    }
    codes
}

#[test]
fn every_normative_heading_has_a_section_with_a_rule() {
    let sections = sections(&map());
    let mut total = 0;
    for chapter in CHAPTERS {
        for heading in headings(chapter) {
            let target = format!("../spec/1.0/{chapter}.md#{heading}");
            let rows = sections
                .get(&target)
                .unwrap_or_else(|| panic!("no section for {target}"));
            assert!(!rows.is_empty(), "{target} has no rule");
            total += 1;
        }
    }
    let rules = sections
        .iter()
        .filter(|(target, _)| target.contains(".md#"))
        .map(|(_, rows)| rows.len())
        .sum::<usize>();
    println!("Coverage: sections={total} rules={rules}");
}

#[test]
fn every_link_names_a_discovered_case() {
    let discovered = discovered();
    let map = map();
    let mut kinds = BTreeMap::<&str, usize>::new();
    for line in map.lines().filter(|line| line.starts_with("| ")) {
        if line.starts_with("| Rule |") || line.starts_with("| Code |") {
            continue;
        }
        let targets = links(line);
        assert!(!targets.is_empty(), "a row without cases: {line}");
        for target in targets {
            let case = case_directory(target);
            assert!(
                discovered.contains(&case),
                "{target} is not a discovered case"
            );
        }
        if line.starts_with("| `E-") {
            continue;
        }
        if let Some(kind) = line.trim_end_matches(" |").rsplit(" | ").next() {
            for kind in kind.split(", ") {
                *kinds.entry(kind).or_default() += 1;
            }
        }
    }
    for (kind, rows) in kinds {
        println!("Coverage: {kind} in {rows} rows");
    }
}

#[test]
fn the_code_table_lists_the_registry_with_cases_that_expect_each_code() {
    let registry: BTreeSet<String> =
        fs::read_to_string(repository().join("rust/iris-conformance/embedded/1.0/error-codes.txt"))
            .unwrap()
            .lines()
            .filter_map(|line| line.split_whitespace().next().map(str::to_owned))
            .collect();
    let mut table = BTreeSet::new();
    for line in map().lines().filter(|line| line.starts_with("| `E-")) {
        let code = line[3..].split('`').next().unwrap().to_owned();
        let cases = links(line);
        assert!(!cases.is_empty(), "{code} has no case");
        for target in cases {
            let expected = expected_codes(&case_directory(target));
            assert!(
                expected.contains(&code),
                "{target} expects {expected:?}, not {code}"
            );
        }
        assert!(table.insert(code.clone()), "{code} is listed twice");
    }
    assert_eq!(table, registry);
    println!("Coverage: codes={}", table.len());
}
