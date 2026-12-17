use std::{fs, path::Path};
use tree_sitter::{
    InputEdit, Language, Node, Parser, Point, Query, QueryCursor, StreamingIterator,
};
use tree_sitter_iris::*;

fn assert_same_nodes(left: Node<'_>, right: Node<'_>) {
    assert_eq!(left.kind(), right.kind());
    assert_eq!(left.range(), right.range());
    assert_eq!(left.is_error(), right.is_error());
    assert_eq!(left.is_missing(), right.is_missing());
    assert_eq!(left.child_count(), right.child_count());
    for i in 0..left.child_count() {
        assert_same_nodes(left.child(i).unwrap(), right.child(i).unwrap());
    }
}

fn captures(
    query: &Query,
    tree: &tree_sitter::Tree,
    source: &[u8],
) -> Vec<(u32, std::ops::Range<usize>)> {
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.captures(query, tree.root_node(), source);
    let mut result = Vec::new();
    while let Some((matched, index)) = matches.next() {
        let capture = matched.captures[*index];
        result.push((capture.index, capture.node.byte_range()));
    }
    result
}

fn sources(directory: &Path, result: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, result);
        } else if matches!(
            path.file_name().unwrap().to_str(),
            Some("spec.iris" | "spec.bin")
        ) {
            result.push(path);
        }
    }
}

#[test]
fn byte_edits_and_queries_on_every_draft_source() {
    let language: Language = LANGUAGE.into();
    let queries: Vec<_> = [
        HIGHLIGHTS_QUERY,
        LOCALS_QUERY,
        FOLDS_QUERY,
        INDENTS_QUERY,
        TAGS_QUERY,
        INJECTIONS_QUERY,
    ]
    .into_iter()
    .map(|text| Query::new(&language, text).unwrap())
    .collect();
    let mut parser = Parser::new();
    parser.set_language(&language).unwrap();
    let mut paths = Vec::new();
    sources(Path::new("../conformance/cases/1.0"), &mut paths);
    assert!(!paths.is_empty());
    let mut invalid_encoding = 0;
    for path in &paths {
        let original = fs::read(path).unwrap();
        if std::str::from_utf8(&original).is_err() {
            invalid_encoding += 1;
            assert!(parser
                .parse(&original, None)
                .unwrap()
                .root_node()
                .has_error());
        }
        let mut source = original.clone();
        let mut tree = parser.parse(&source, None).unwrap();
        for insert in [true, false] {
            let prefix = b"# edit\r\n";
            let (old_end_byte, new_end_byte, old_end_position, new_end_position) = if insert {
                source.splice(0..0, prefix.iter().copied());
                (0, prefix.len(), Point::new(0, 0), Point::new(1, 0))
            } else {
                source.drain(..prefix.len());
                (prefix.len(), 0, Point::new(1, 0), Point::new(0, 0))
            };
            tree.edit(&InputEdit {
                start_byte: 0,
                old_end_byte,
                new_end_byte,
                start_position: Point::new(0, 0),
                old_end_position,
                new_end_position,
            });
            tree = parser.parse(&source, Some(&tree)).unwrap();
            let fresh = parser.parse(&source, None).unwrap();
            assert_same_nodes(tree.root_node(), fresh.root_node());
            for query in &queries {
                assert_eq!(
                    captures(query, &tree, &source),
                    captures(query, &fresh, &source),
                    "{}",
                    path.display()
                );
            }
        }
        assert_eq!(source, original);
    }
    println!(
        "{} draft sources: {} byte edits, all six queries; {invalid_encoding} invalid UTF-8 source",
        paths.len(),
        paths.len() * 2
    );
}

#[test]
fn both_languages_load_and_pattern_queries_compile() {
    for (language, source) in [
        (LANGUAGE, "n: int\n"),
        (PATTERN_LANGUAGE, "p {n:0..} {{x}}"),
    ] {
        let mut parser = Parser::new();
        parser.set_language(&language.into()).unwrap();
        let tree = parser.parse(source, None).unwrap();
        assert!(
            !tree.root_node().has_error(),
            "{}",
            tree.root_node().to_sexp()
        );
    }
    Query::new(&PATTERN_LANGUAGE.into(), PATTERN_HIGHLIGHTS_QUERY).unwrap();
}

#[test]
fn highlighting_injects_patterns_at_original_source_byte_ranges() {
    use tree_sitter_highlight::{HighlightConfiguration, HighlightEvent, Highlighter};
    let mut outer = HighlightConfiguration::new(
        LANGUAGE.into(),
        "iris",
        HIGHLIGHTS_QUERY,
        INJECTIONS_QUERY,
        LOCALS_QUERY,
    )
    .unwrap();
    let mut pattern = HighlightConfiguration::new(
        PATTERN_LANGUAGE.into(),
        "iris_pattern",
        PATTERN_HIGHLIGHTS_QUERY,
        "",
        "",
    )
    .unwrap();
    let names = ["string", "variable.definition", "number"];
    outer.configure(&names);
    pattern.configure(&names);
    let source = r#"format "ordinary {ignored:int}"
token: choice { "\u{7b}lo:0..\u{7d}-{hi:0..}" => interval {} }
sections until "END {total:int}" { count: "ordinary {ignored:int}" int }
line "é \u{7b}\u{78}:int\u{7d} {n:0..}"
"#;
    let mut highlighter = Highlighter::new();
    let events = highlighter
        .highlight(&outer, source.as_bytes(), None, |name| {
            (name == "iris_pattern").then_some(&pattern)
        })
        .unwrap();
    let mut stack = Vec::new();
    let mut definitions = Vec::new();
    for event in events {
        match event.unwrap() {
            HighlightEvent::HighlightStart(highlight) => stack.push(highlight.0),
            HighlightEvent::HighlightEnd => {
                stack.pop();
            }
            HighlightEvent::Source { start, end } if stack.last() == Some(&1) => {
                definitions.push(&source[start..end])
            }
            HighlightEvent::Source { .. } => {}
        }
    }
    assert_eq!(definitions, ["lo", "hi", "total", r"\u{78}", "n"]);
}
