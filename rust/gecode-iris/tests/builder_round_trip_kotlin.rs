//! Round-trips every 1.0 case spec that `iris check` accepts, with its
//! libraries, through the Kotlin builder. Each builder program and the spec's
//! view are generated, checked with the ktfmt and detekt of `java/`, compiled
//! in one kotlinc run with its flags, warnings as errors among them, and run,
//! which builds each spec and prints it. The printed spec must be the
//! original as a syntax tree, and must read every case of the original as
//! the case expects. The program's handles must be the view's, and give of
//! each read what untyped access gives, with the type and the nullability of
//! their Kotlin properties. Specs written for the layout rules of the
//! backends, for the names that Kotlin or the program keeps and for the
//! nesting limits of the syntax go the same way.
//!
//! The programs go to `java/iris-kotlin-round-trip` through Gradle
//! properties, so the Gradle wrapper of `java/` runs everything that is
//! Kotlin: Spotless, detekt, the compilation and the runner. Gradle needs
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
use jvm::{Backend, Source};

/// A Gradle daemon with a deep stack for each thread, which runs ktfmt, detekt
/// and, with this strategy, kotlinc. The limit specs nest 255 calls in each
/// other, over which these tools recurse. A Kotlin daemon has a stack of its
/// own, but Gradle may take one that another build started with less.
const GRADLE: &[&str] = &[
    "-Dorg.gradle.jvmargs=-Xmx3g -XX:MaxMetaspaceSize=1g -Xss64m",
    "-Pkotlin.compiler.execution.strategy=in-process",
];

#[test]
#[ignore = "needs Java 27 for the Gradle build of java/"]
fn accepted_specs_round_trip_through_the_kotlin_builder() {
    jvm::round_trip(Backend {
        name: "Kotlin",
        project: "iris-kotlin-round-trip",
        properties: "irisKotlinRoundTrip",
        options: GRADLE,
        files,
        specs: vec![("own_names", own_names()), ("text", text())],
    });
}

/// The builder program of a checked spec and its view, both in the package
/// `rt.NAME`.
fn files(source: &Source<'_>) -> Vec<(&'static str, String)> {
    let Source { name, checked, .. } = source;
    let code = builder_code(&checked.parsed, &checked.analysis, Language::Kotlin)
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    let view = view_code_from(
        &checked.parsed,
        &checked.analysis,
        Language::Kotlin,
        "view.iris",
    )
    .unwrap();
    let (header, view) = view.split_once('\n').unwrap();
    vec![
        ("SpecBuilder.kt", format!("package rt.{name}\n\n{code}")),
        ("View.kt", format!("{header}\npackage rt.{name}\n{view}")),
    ]
}

/// Fields, locals, types, binders and indices named like Kotlin's keywords,
/// the classes and functions that the program uses and its own names, at the
/// root and in a block deep enough for a function of its own, which takes the
/// outer ones that it uses.
fn own_names() -> String {
    let names = [
        "val",
        "fun",
        "object",
        "is",
        "in",
        "typealias",
        "it",
        "field",
        "this",
        "args",
        "java",
        "kotlin",
        "word_",
        "int_",
        "spec",
        "body",
        "specBuilder",
        "irisBuilder",
        "builder",
        "main",
        "read",
        "let_",
        "over",
        "lit",
        "eq",
        "List",
        "Long",
        "String",
        "Value",
        "IntField",
        "BigInteger",
        "null",
        "n_jobs",
        "_name",
        "x1",
        "x_1a",
    ];
    let mut text: String = names.iter().map(|name| format!("{name}: int\n")).collect();
    text.push_str("numbers: [2] int\ntype new = 1..9\ntype when = new\n");
    text.push_str("ys: [2 as object_] { v: 0..object_ + 1, enum: { goto: int } }\n");
    let blocks: String = (0..8).map(|level| format!("b{level}: {{\n")).collect();
    let body = "let array = sum(int_ in numbers: sum(it_ in numbers: int_ + it_ + val))\n\
                let check_ = sum(range in numbers: range) + array\n\
                z: when\nw: check_..check_ + field\nnew: [3 as n] 0..n + array\n";
    let used = format!(
        "let local = n_jobs + 1\nlet print = local\n{blocks}v: new\nk: 1..9 subtract print\n{body}"
    );
    text.push_str(&used);
    text.push_str(&"}\n".repeat(8));
    text
}

/// Strings and patterns with quotes, backslashes, templates, characters
/// beyond ASCII, and a check message wider than a line.
fn text() -> String {
    let mut text = String::from("comment \"%\" \"$\"\n");
    text.push_str("line \"say \\\"hi\\\" it's $n ${{n}} \\\\ caf\u{e9} \u{1f600} {n:int}\"\n");
    text.push_str("check n != 0 \"$n ${n} \\\\u000a caf\u{e9} \u{1f600}\\n\\t\"\n");
    text.push_str("w: word\ncheck w != \"it's \\\"\\\"\\\"$\" \"\\\\\"\n");
    text.push_str(&format!(
        "check n > 0 \"{}\"\n",
        "a message wider than a line ".repeat(5)
    ));
    text.push_str("x = 1e300\ny = -0.1\nz = 100000000000000000000000n\n");
    text
}
