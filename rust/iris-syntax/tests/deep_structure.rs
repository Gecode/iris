//! Nested supported readers remain usable, and nesting beyond this
//! implementation's maxima stops the parse cleanly. Unbounded 0.1 spine
//! tests run in the archive.
use gecode_iris_syntax::{DiagnosticCode, FormatOptions, LanguageVersion, format, parse};

/// Run `test` on a thread with the 2 MiB stack that a spawned thread has
/// by default, which the maxima are chosen to fit in a debug build.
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
fn conditionals(depth: usize) -> String {
    format!(
        "x: {}int{}\n",
        "if true then ".repeat(depth),
        " else int".repeat(depth)
    )
}
fn parentheses(depth: usize) -> String {
    format!("x = {}1{}\n", "(".repeat(depth), ")".repeat(depth))
}
fn negations(depth: usize) -> String {
    format!("x = {}1\n", "- ".repeat(depth))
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
fn blocks_nest_256_deep() {
    on_default_stack(|| {
        accepted(&blocks(256));
        stopped(&blocks(257));
        stopped(&blocks(100_000));
    });
}

#[test]
fn readers_nest_320_deep() {
    // The field's reader and each element reader count.
    on_default_stack(|| {
        accepted(&arrays(319));
        stopped(&arrays(320));
        accepted(&conditionals(319));
        stopped(&conditionals(320));
        stopped(&arrays(100_000));
    });
}

#[test]
fn expressions_nest_256_deep() {
    // Each parenthesized level, each operand and each operator of a chain
    // counts, the innermost operand included.
    on_default_stack(|| {
        accepted(&parentheses(255));
        stopped(&parentheses(256));
        accepted(&negations(255));
        stopped(&negations(256));
        accepted(&chain(255));
        stopped(&chain(256));
        stopped(&chain(100_000));
        stopped(&parentheses(100_000));
    });
}

#[test]
fn a_stop_leaves_no_further_diagnostics() {
    // The unclosed blocks and the error after the stop are not reported.
    on_default_stack(|| stopped(&format!("{}y: int\nz: ]", "x: {".repeat(300))));
}
