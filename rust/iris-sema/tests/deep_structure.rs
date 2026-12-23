//! Preparation does not depend on observed rows, even in nested readers, and
//! nesting beyond this implementation's maximum stops it cleanly.
use gecode_iris_sema::ErrorCode;
use gecode_iris_syntax::{DiagnosticCode, LanguageVersion};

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

/// `depth` nested quantifiers.
fn quantifiers(depth: usize) -> String {
    let mut source = "xs: [1] int\nx = ".to_owned();
    for level in 0..depth {
        source += &format!("all(v{level} in xs: ");
    }
    source + "true" + &")".repeat(depth) + "\n"
}

/// `depth` nested choices.
fn choices(depth: usize) -> String {
    format!(
        "x: {}int{}\n",
        r#"choice { "a" => t { y: "#.repeat(depth),
        " } }".repeat(depth)
    )
}

/// `blocks` nested blocks holding an expression of `parentheses` levels.
fn blocks_around(blocks: usize, parentheses: usize) -> String {
    format!(
        "{}y = {}1{}{}\n",
        "x: {".repeat(blocks),
        "(".repeat(parentheses),
        ")".repeat(parentheses),
        "}".repeat(blocks)
    )
}

#[test]
fn named_readers_nest_until_the_maximum() {
    // Each level is a named reader and the reader it names, and no
    // definition is nested deeply on its own, so only preparation stops
    // the expansion.
    assert!(prepared(named_arrays(160)));
    assert!(!prepared(named_arrays(161)));
    assert!(prepared(named_records(160)));
    assert!(!prepared(named_records(161)));
    assert!(!prepared(named_arrays(5_000)));
}

#[test]
fn a_choice_counts_the_record_of_its_branch() {
    // A choice holds a variant whose arm is a record: two levels of data.
    assert!(prepared(choices(159)));
    assert!(!prepared(choices(160)));
}

#[test]
fn comprehensions_nest_as_deep_as_the_parser_allows() {
    assert!(prepared(quantifiers(255)));
}

#[test]
fn readers_and_expressions_count_together() {
    // Each kind is within its own parse maximum, but not together.
    assert!(prepared(blocks_around(256, 40)));
    assert!(!prepared(blocks_around(256, 200)));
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
