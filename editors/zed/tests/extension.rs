//! The extension's manifests name the grammars of tree-sitter-iris and the
//! server `iris lsp`, and its queries compile against those grammars and
//! match in the Iris 1.0 reader specs of the conformance suite.
//!
//! Zed itself does not run here; README.md describes the check by hand.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use tree_sitter::{Language, Node, Parser, Query, QueryCursor, StreamingIterator, Tree};

fn extension() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn repository() -> PathBuf {
    extension().join("../..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn table(path: &Path) -> toml::Table {
    read(path)
        .parse()
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn string<'a>(table: &'a toml::Table, key: &str) -> &'a str {
    table
        .get(key)
        .and_then(toml::Value::as_str)
        .unwrap_or_else(|| panic!("no string {key}"))
}

fn strings(table: &toml::Table, key: &str) -> Vec<String> {
    table
        .get(key)
        .and_then(toml::Value::as_array)
        .unwrap_or_else(|| panic!("no array {key}"))
        .iter()
        .map(|value| value.as_str().expect("a string").to_owned())
        .collect()
}

fn manifest() -> toml::Table {
    table(&extension().join("extension.toml"))
}

fn grammar(manifest: &toml::Table, name: &str) -> toml::Table {
    manifest["grammars"][name]
        .as_table()
        .unwrap_or_else(|| panic!("no grammar {name}"))
        .clone()
}

/// The languages of `languages/`: directory name, configuration, grammar.
fn languages() -> Vec<(&'static str, toml::Table, Language)> {
    let config = |directory| {
        table(
            &extension()
                .join("languages")
                .join(directory)
                .join("config.toml"),
        )
    };
    vec![
        ("iris", config("iris"), tree_sitter_iris::LANGUAGE.into()),
        (
            "iris-pattern",
            config("iris-pattern"),
            tree_sitter_iris::PATTERN_LANGUAGE.into(),
        ),
    ]
}

#[test]
fn the_manifest_names_the_grammars_and_the_server() {
    let manifest = manifest();
    assert_eq!(string(&manifest, "id"), "iris");
    assert_eq!(string(&manifest, "name"), "Iris");
    assert_eq!(manifest["schema_version"].as_integer(), Some(1));
    for (name, path) in [
        ("iris", "tree-sitter-iris"),
        ("iris_pattern", "tree-sitter-iris/pattern"),
    ] {
        let grammar = grammar(&manifest, name);
        assert_eq!(
            string(&grammar, "repository"),
            "https://github.com/Gecode/iris"
        );
        assert_eq!(string(&grammar, "path"), path);
        assert!(
            repository().join(path).join("src/parser.c").is_file(),
            "{path} has no generated parser"
        );
    }
    let server = manifest["language_servers"]["iris"]
        .as_table()
        .expect("the iris language server");
    assert_eq!(strings(server, "languages"), ["Iris"]);
    assert_eq!(server["language_ids"]["Iris"].as_str(), Some("iris"));
    // The extension may run any command, but only as `COMMAND --version`.
    let capabilities = manifest["capabilities"].as_array().expect("capabilities");
    assert_eq!(capabilities.len(), 1);
    let capability = capabilities[0].as_table().expect("a capability");
    assert_eq!(string(capability, "kind"), "process:exec");
    assert_eq!(string(capability, "command"), "*");
    assert_eq!(strings(capability, "args"), ["--version"]);
    // The names agree with tree-sitter-iris's own.
    let grammars = read(&repository().join("tree-sitter-iris/tree-sitter.json"));
    assert!(grammars.contains("\"name\": \"iris\""));
    assert!(grammars.contains("\"name\": \"iris_pattern\""));
}

#[test]
fn the_pinned_commit_has_the_grammars_of_this_checkout() {
    let manifest = manifest();
    let revision = string(&grammar(&manifest, "iris"), "rev").to_owned();
    assert_eq!(string(&grammar(&manifest, "iris_pattern"), "rev"), revision);
    let git = |arguments: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(repository())
            .args(arguments)
            .status()
            .expect("git runs")
            .success()
    };
    assert!(
        git(&["cat-file", "-e", &format!("{revision}^{{commit}}")]),
        "{revision} is not a commit here; fetch the whole history"
    );
    // Zed compiles src/ of each grammar at the pinned commit.
    assert!(
        git(&[
            "diff",
            "--quiet",
            &revision,
            "--",
            "tree-sitter-iris/src",
            "tree-sitter-iris/pattern/src",
        ]),
        "tree-sitter-iris has changed since {revision}; commit it and move `rev` in extension.toml"
    );
}

#[test]
fn iris_files_have_hash_comments_and_inject_patterns() {
    let manifest = manifest();
    let languages = languages();
    let (_, iris, _) = &languages[0];
    assert_eq!(string(iris, "name"), "Iris");
    assert_eq!(string(iris, "grammar"), "iris");
    assert_eq!(strings(iris, "path_suffixes"), ["iris"]);
    assert_eq!(strings(iris, "line_comments"), ["# "]);
    let (_, pattern, _) = &languages[1];
    assert_eq!(string(pattern, "grammar"), "iris_pattern");
    assert!(strings(pattern, "path_suffixes").is_empty());
    assert_eq!(pattern["hidden"].as_bool(), Some(true));
    for (_, config, _) in &languages {
        assert!(
            manifest["grammars"]
                .get(string(config, "grammar"))
                .is_some()
        );
    }
    let injection = format!("(#set! injection.language \"{}\")", string(pattern, "name"));
    assert!(read(&extension().join("languages/iris/injections.scm")).contains(&injection));
}

/// The captures Zed reads from each kind of query. Highlight captures are
/// matched by their first component against Zed's theme.
fn allowed_captures(kind: &str) -> &'static [&'static str] {
    match kind {
        "highlights" => &[
            "attribute",
            "boolean",
            "comment",
            "constant",
            "constructor",
            "embedded",
            "emphasis",
            "enum",
            "function",
            "keyword",
            "label",
            "number",
            "operator",
            "property",
            "punctuation",
            "string",
            "tag",
            "type",
            "variable",
            "variant",
        ],
        "brackets" => &["open", "close"],
        "indents" => &["indent", "start", "end", "outdent"],
        "outline" => &["item", "name", "context", "context.extra", "annotation"],
        "injections" => &["injection.content", "injection.language"],
        "overrides" => &["comment.inclusive", "string"],
        _ => panic!("Zed reads no {kind} query"),
    }
}

/// Every query in `languages/`, compiled against its grammar.
fn queries() -> Vec<(String, &'static str, Query)> {
    let mut queries = Vec::new();
    for (directory, _, language) in languages() {
        let mut paths: Vec<_> = std::fs::read_dir(extension().join("languages").join(directory))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "scm"))
            .collect();
        paths.sort();
        for path in paths {
            let kind = path.file_stem().unwrap().to_str().unwrap().to_owned();
            let query = Query::new(&language, &read(&path))
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            let allowed = allowed_captures(&kind);
            for name in query.capture_names() {
                let theme_key = name.split('.').next().unwrap();
                assert!(
                    allowed.contains(name)
                        || (kind == "highlights" && allowed.contains(&theme_key)),
                    "{}: Zed does not read @{name}",
                    path.display()
                );
            }
            queries.push((format!("{directory}/{kind}"), directory, query));
        }
    }
    queries
}

/// The reader specs of the Iris 1.0 conformance suite.
fn readers() -> Vec<String> {
    fn visit(directory: &Path, readers: &mut Vec<(PathBuf, String)>) {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(&path, readers);
            } else if path.file_name().is_some_and(|name| name == "spec.iris") {
                readers.push((path.clone(), read(&path)));
            }
        }
    }
    let mut readers = Vec::new();
    visit(&repository().join("conformance/cases/1.0"), &mut readers);
    readers.sort();
    readers.into_iter().map(|(_, text)| text).collect()
}

/// A reader spec with the forms the suite lacks: a comment, a boolean, an
/// escape, and a pattern with literal braces, brackets, parentheses, strings, a float
/// and a boolean.
const SUPPLEMENT: &str = r#"# The forms that the conformance suite lacks.
n: 1..
lengths: [n] 0..
always = true
line "{{{a:(n - 1)..lengths[0]} {b:one of \"x\" | \"y\"} {c:decimal places 2 <= 1.5} {d:0..count(i in lengths where true: i)}}}"
"#;

fn parse(language: &Language, text: &str) -> Tree {
    let mut parser = Parser::new();
    parser.set_language(language).unwrap();
    parser.parse(text, None).unwrap()
}

/// Counts the matches of each pattern of `query` in `tree`.
fn count(query: &Query, tree: &Tree, text: &str, counts: &mut [usize]) {
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(query, tree.root_node(), text.as_bytes());
    while let Some(found) = matches.next() {
        counts[found.pattern_index] += 1;
    }
}

/// The source text of each injected pattern, as Zed's injection query finds it.
fn injected(injections: &Query, tree: &Tree, text: &str) -> Vec<String> {
    let content = injections
        .capture_index_for_name("injection.content")
        .unwrap();
    let mut cursor = QueryCursor::new();
    let mut captures = cursor.captures(injections, tree.root_node(), text.as_bytes());
    let mut found = Vec::new();
    while let Some((matched, index)) = captures.next() {
        let capture = matched.captures[*index];
        if capture.index == content {
            let node: Node = capture.node;
            found.push(text[node.byte_range()].to_owned());
        }
    }
    found
}

#[test]
fn every_query_pattern_matches_in_the_reader_specs() {
    let queries = queries();
    let languages: BTreeMap<_, _> = languages()
        .into_iter()
        .map(|(directory, _, language)| (directory, language))
        .collect();
    let mut counts: Vec<Vec<usize>> = queries
        .iter()
        .map(|(_, _, query)| vec![0; query.pattern_count()])
        .collect();
    let injections = &queries
        .iter()
        .find(|(name, _, _)| name == "iris/injections")
        .unwrap()
        .2;
    // Specs that fail to parse are error cases; Zed's queries are not
    // measured on them.
    let mut parsed = 0;
    let mut patterns = BTreeSet::new();
    let supplement = parse(&languages["iris"], SUPPLEMENT);
    assert!(
        !supplement.root_node().has_error(),
        "{}",
        supplement.root_node().to_sexp()
    );
    let supplemented = injected(injections, &supplement, SUPPLEMENT);
    assert_eq!(supplemented.len(), 1);
    let inner = parse(&languages["iris-pattern"], &supplemented[0]);
    assert!(
        !inner.root_node().has_error(),
        "{}",
        inner.root_node().to_sexp()
    );
    for text in readers().iter().map(String::as_str).chain([SUPPLEMENT]) {
        let tree = parse(&languages["iris"], text);
        if tree.root_node().has_error() {
            continue;
        }
        parsed += 1;
        for ((_, directory, query), counts) in queries.iter().zip(&mut counts) {
            if *directory == "iris" {
                count(query, &tree, text, counts);
            }
        }
        patterns.extend(injected(injections, &tree, text));
    }
    assert!(parsed > 200, "only {parsed} reader specs parse");
    assert!(
        patterns.len() > 30,
        "found only {} patterns",
        patterns.len()
    );
    for text in &patterns {
        let tree = parse(&languages["iris-pattern"], text);
        for ((_, directory, query), counts) in queries.iter().zip(&mut counts) {
            if *directory == "iris-pattern" {
                count(query, &tree, text, counts);
            }
        }
    }
    let mut unmatched = Vec::new();
    for ((name, _, query), counts) in queries.iter().zip(&counts) {
        for (pattern, matches) in counts.iter().enumerate() {
            if *matches == 0 {
                unmatched.push(format!(
                    "{name} pattern {pattern} at byte {}",
                    query.start_byte_for_pattern(pattern)
                ));
            }
        }
    }
    assert!(
        unmatched.is_empty(),
        "patterns without a match: {unmatched:#?}"
    );
    println!(
        "{} queries matched in {} reader specs and {} patterns",
        queries.len(),
        parsed,
        patterns.len()
    );
}
