//! Round-trips every 1.0 case spec that `iris check` accepts, with its
//! libraries, through the Java builder. Each builder program and the spec's
//! view are generated, checked with the google-java-format of `java/`,
//! compiled with its flags, Error Prone and NullAway among them, and run,
//! which builds each spec and prints it. The printed spec must be the
//! original as a syntax tree, and must read every case of the original as
//! the case expects. The program's handles must be the view's and those that
//! `java/iris-processor` writes for the spec, and give of each read what
//! untyped access gives, as the processor's record must. Specs written for the
//! layout rules of the backends, for the names that Java or the program
//! keeps and for the nesting limits of the syntax go the same way.
//!
//! The programs go to `java/iris-round-trip` through Gradle properties, so
//! the Gradle wrapper of `java/` runs everything that is Java: Spotless, one
//! compilation of every program with the runner, and the runner. Gradle needs
//! Java 27, on `PATH` or in `JAVA_HOME`.
#[path = "../../iris-gen/tests/equal_operands/mod.rs"]
mod equal_operands;
#[path = "round_trip/extra.rs"]
mod extra;
#[path = "round_trip/jvm.rs"]
mod jvm;
#[path = "../../iris-gen/tests/layout_forms/mod.rs"]
mod layout_forms;
mod round_trip;

use gecode_iris_gen::{Language, builder_code, view_code_from};
use jvm::{Backend, Source, absolute};
use std::path::Path;

#[test]
#[ignore = "needs Java 27 for the Gradle build of java/"]
fn accepted_specs_round_trip_through_the_java_builder() {
    jvm::round_trip(Backend {
        name: "Java",
        project: "iris-round-trip",
        properties: "irisJavaRoundTrip",
        options: &[],
        files,
        specs: vec![("own_names", own_names()), ("text", text())],
    });
}

/// The builder program of a checked spec as `rt.NAME.SpecBuilder`, its view
/// as `rt.NAME.View`, and a type annotated with its path for iris-processor
/// as `rt.NAME.Processed`.
fn files(source: &Source<'_>) -> Vec<(&'static str, String)> {
    let Source { name, checked, .. } = source;
    let code = builder_code(&checked.parsed, &checked.analysis, Language::Java)
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    let view = view_code_from(
        &checked.parsed,
        &checked.analysis,
        Language::Java,
        "view.iris",
    )
    .unwrap();
    let (header, view) = view.split_once('\n').unwrap();
    let libraries: Vec<_> = source.libraries.iter().map(|path| literal(path)).collect();
    let processed = format!(
        "package rt.{name};\n\nimport dev.gecode.iris.processor.IrisSpec;\n\n\
         @IrisSpec(value = {}, libraries = {{{}}})\n\
         final class Processed {{}}\n",
        literal(source.path),
        libraries.join(", ")
    );
    vec![
        ("SpecBuilder.java", format!("package rt.{name};\n\n{code}")),
        ("View.java", format!("{header}\npackage rt.{name};\n{view}")),
        ("Processed.java", processed),
    ]
}

/// The absolute path as a Java string literal.
fn literal(path: &Path) -> String {
    let path = absolute(path);
    format!("\"{}\"", path.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Fields, locals, types, binders and indices named like Java's reserved
/// words, the classes and methods that the program uses and its own names,
/// at the root and in a block deep enough for a method of its own, which
/// takes the outer ones that it uses.
fn own_names() -> String {
    let names = [
        "var",
        "record",
        "yield",
        "class",
        "this",
        "args",
        "java",
        "reader",
        "spec",
        "body",
        "SpecBuilder",
        "builder",
        "main",
        "read",
        "let_",
        "over",
        "List",
        "Long",
        "String",
        "Value",
        "Nullable",
        "IntField",
        "BigInteger",
        "Iris",
        "null",
        "n_jobs",
        "_name",
        "x1",
        "x_1a",
    ];
    let mut text: String = names.iter().map(|name| format!("{name}: int\n")).collect();
    text.push_str("numbers: [2] int\ntype new = 1..9\ntype final = new\n");
    text.push_str("ys: [2 as switch] { v: 0..switch + 1, enum: { goto: int } }\n");
    let blocks: String = (0..8).map(|level| format!("b{level}: {{\n")).collect();
    let body = "let when = sum(int_ in numbers: sum(long in numbers: int_ + long + var))\n\
                let module = sum(when_ in numbers: when_) + when\n\
                z: final\nw: module..module + yield\nnew: [3 as n] 0..n + when\n";
    let used = format!(
        "let local = n_jobs + 1\nlet specBuilder = local\n{blocks}v: new\nk: 1..9 subtract specBuilder\n{body}"
    );
    text.push_str(&used);
    text.push_str(&"}\n".repeat(8));
    text
}

/// Strings and patterns with quotes, backslashes, `%`, format specifiers,
/// characters beyond ASCII and the start of a Unicode escape, and a check
/// message wider than a line.
fn text() -> String {
    let mut text = String::from("comment \"%\" \"\\\\u0022\"\n");
    text.push_str("line \"say \\\"hi\\\" it's %d {{0}} \\\\ caf\u{e9} \u{1f600} {n:int}\"\n");
    text.push_str("check n != 0 \"{0} %s \\\\u000a caf\u{e9} \u{1f600}\\n\\t\"\n");
    text.push_str("w: word\ncheck w != \"it's \\\"\\\"\\\"\" \"\\\\\"\n");
    text.push_str(&format!(
        "check n > 0 \"{}\"\n",
        "a message wider than a line ".repeat(5)
    ));
    text.push_str("x = 1e300\ny = -0.1\nz = 100000000000000000000000n\n");
    text
}
