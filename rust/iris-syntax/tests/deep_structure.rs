//! Nested supported readers remain usable, and nesting beyond
//! `MAX_NESTING` stops the parse cleanly. The `nesting` test of iris-driver
//! checks every form in which a reader spec nests.
use gecode_iris_syntax::{
    DiagnosticCode, FormatOptions, LanguageVersion, MAX_NESTING, format, parse,
};

/// Run `test` on a thread with the 2 MiB stack that a spawned thread has
/// by default, which the maximum is chosen to fit in a debug build.
fn on_default_stack(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

/// Parse and format `source`, which must have no diagnostics.
fn accepted(source: &str) {
    let parsed = parse(source.as_bytes(), "deep", LanguageVersion::SUPPORTED).unwrap();
    assert!(
        parsed.diagnostics().is_empty(),
        "{:?}",
        parsed.diagnostics()
    );
    assert_eq!(parsed.syntax().to_string(), source);
    format(
        source.as_bytes(),
        "deep",
        LanguageVersion::SUPPORTED,
        FormatOptions::default(),
    )
    .unwrap();
}

/// Parse `source`, which must stop with one nesting diagnostic that names
/// this implementation, keeping every byte in the tree.
fn stopped(source: &str) {
    let parsed = parse(source.as_bytes(), "deep", LanguageVersion::SUPPORTED).unwrap();
    let [diagnostic] = parsed.diagnostics() else {
        panic!("{:?}", parsed.diagnostics());
    };
    assert_eq!(diagnostic.code, DiagnosticCode::Nesting);
    assert_eq!(diagnostic.code.as_str(), "resource-stop");
    assert!(
        diagnostic.message.ends_with("for this implementation"),
        "{}",
        diagnostic.message
    );
    assert_eq!(parsed.syntax().to_string(), source);
}

fn blocks(depth: usize) -> String {
    format!("{}y: int{}\n", "x: {".repeat(depth), "}".repeat(depth))
}
fn arrays(depth: usize) -> String {
    format!("x: {}int\n", "[1] ".repeat(depth))
}
fn parentheses(depth: usize) -> String {
    format!("x = {}1{}\n", "(".repeat(depth), ")".repeat(depth))
}
fn chain(operators: usize) -> String {
    format!("x = 1{}\n", " + 1".repeat(operators))
}

#[test]
fn nested_readers_preserve_source() {
    let source = format!("values: {}int", "[1] ".repeat(32));
    let parsed = parse(source.as_bytes(), "nested", LanguageVersion::SUPPORTED).unwrap();
    assert!(parsed.diagnostics().is_empty());
    assert_eq!(parsed.syntax().to_string(), source);
}

#[test]
fn each_reader_and_operator_is_a_level() {
    on_default_stack(|| {
        for form in [blocks, arrays, parentheses, chain] {
            accepted(&form(MAX_NESTING));
            stopped(&form(MAX_NESTING + 1));
            stopped(&form(100_000));
        }
    });
}

#[test]
fn readers_and_expressions_count_together() {
    // The levels of a block's innermost expression include the blocks.
    let source = |blocks: usize, parentheses: usize| {
        format!(
            "{}y = {}1{}{}\n",
            "x: {".repeat(blocks),
            "(".repeat(parentheses),
            ")".repeat(parentheses),
            "}".repeat(blocks)
        )
    };
    on_default_stack(move || {
        accepted(&source(100, MAX_NESTING - 100));
        stopped(&source(100, MAX_NESTING - 99));
    });
}

#[test]
fn a_stop_leaves_no_further_diagnostics() {
    // The unclosed blocks and the error after the stop are not reported.
    on_default_stack(|| stopped(&format!("{}y: int\nz: ]", "x: {".repeat(300))));
}
