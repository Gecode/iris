//! Preparation does not depend on observed rows, even in nested readers, and
//! nesting beyond `MAX_NESTING` that only the expansion of named readers
//! reaches stops it cleanly. The `nesting` test of iris-driver checks every
//! form in which a reader spec nests.
use gecode_iris_sema::ErrorCode;
use gecode_iris_syntax::{DiagnosticCode, LanguageVersion, MAX_NESTING};

#[test]
fn nested_empty_arrays_retain_the_declared_integer_schema() {
    use gecode_iris_sema::prepare::Schema;
    let source = format!("values: {}int", "[0] ".repeat(32));
    let parsed = gecode_iris_syntax::parse(
        source.as_bytes(),
        "nested",
        gecode_iris_syntax::LanguageVersion::SUPPORTED,
    )
    .unwrap();
    let analysis = gecode_iris_sema::analyze(&parsed);
    let Schema::Record(fields) = analysis.prepared.unwrap().schema else {
        panic!()
    };
    let mut schema = &fields[0].schema;
    for _ in 0..32 {
        let Schema::Array(element) = schema else {
            panic!()
        };
        schema = element;
    }
    assert_eq!(schema, &Schema::Int);
}

/// Whether `source`, which parses without diagnostics, is prepared on a
/// thread with the 2 MiB stack of a spawned thread, the stack that the
/// maximum is chosen to fit in a debug build. A stop must be the nesting
/// stop of this implementation.
fn prepared(source: String) -> bool {
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || {
            let parsed =
                gecode_iris_syntax::parse(source.as_bytes(), "deep", LanguageVersion::SUPPORTED)
                    .unwrap();
            assert!(
                parsed.diagnostics().is_empty(),
                "{:?}",
                parsed.diagnostics()
            );
            let analysis = gecode_iris_sema::analyze(&parsed);
            match analysis.first_error() {
                None => true,
                Some(error) => {
                    assert_eq!(error.code, ErrorCode::Syntax(DiagnosticCode::Nesting));
                    assert_eq!(error.code.as_str(), "resource-stop");
                    assert!(
                        error.message.ends_with("for this implementation"),
                        "{}",
                        error.message
                    );
                    false
                }
            }
        })
        .unwrap()
        .join()
        .unwrap()
}

/// `depth` named types, each an array of the one before.
fn named_arrays(depth: usize) -> String {
    let mut source = "type T0 = int\n".to_owned();
    for level in 1..depth {
        source += &format!("type T{level} = [1] T{}\n", level - 1);
    }
    source + &format!("x: T{}\n", depth - 1)
}

/// `depth` named types, each a record of the one before.
fn named_records(depth: usize) -> String {
    let mut source = "type T0 = int\n".to_owned();
    for level in 1..depth {
        source += &format!("type T{level} = {{ a: T{} }}\n", level - 1);
    }
    source + &format!("x: T{}\n", depth - 1)
}

/// `depth` nested choices.
fn choices(depth: usize) -> String {
    format!(
        "{}int{}",
        r#"choice { "a" => t { y: "#.repeat(depth),
        " } }".repeat(depth)
    )
}

#[test]
fn named_readers_nest_until_the_maximum() {
    // Each named reader but the innermost is a level, and so is the reader
    // that it names. No definition is nested deeply on its own, so only
    // preparation stops the expansion.
    let deepest = MAX_NESTING / 2;
    assert!(prepared(named_arrays(deepest)));
    assert!(!prepared(named_arrays(deepest + 1)));
    assert!(prepared(named_records(deepest)));
    assert!(!prepared(named_records(deepest + 1)));
    assert!(!prepared(named_arrays(5_000)));
}

#[test]
fn a_reader_counts_the_levels_around_its_use() {
    // Definitions and uses count the same levels as the parser does: a
    // choice and its branch are two, and the use of the name one.
    let used_in = |blocks: usize, inside: usize| {
        format!(
            "type T = {}\n{}y: T{}\n",
            choices(inside),
            "x: { ".repeat(blocks),
            " }".repeat(blocks)
        )
    };
    let blocks = MAX_NESTING - 1 - 2 * 40;
    assert!(prepared(used_in(blocks, 40)));
    assert!(!prepared(used_in(blocks + 1, 40)));
    assert!(!prepared(used_in(blocks, 41)));
}

/// Each named record uses the one before twice, so the schema doubles at
/// every level.
#[test]
fn named_readers_that_double_the_schema_stop() {
    let doubled = |depth: usize| {
        let mut source = "type T0 = int\n".to_owned();
        for level in 1..depth {
            source += &format!("type T{level} = {{ a: T{0}, b: T{0} }}\n", level - 1);
        }
        source + &format!("x: T{}\n", depth - 1)
    };
    assert!(prepared(doubled(10)));
    assert!(!prepared(doubled(60)));
}
