//! An independently written caller built against freshly generated accessors.
use gecode_iris_gen::{Language, view_code};
use std::{fs, path::PathBuf, process::Command};

#[test]
fn generated_views_compile_and_the_opening_client_retains_borrowed_data() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let work = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("opening-client");
    let sources = work.join("src");
    fs::create_dir_all(&sources).unwrap();
    let reader = fs::read(
        manifest
            .join("../../conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris"),
    )
    .unwrap();
    let checked = gecode_iris_cli::check_spec(&reader, "reader.iris").unwrap();
    fs::write(
        sources.join("generated.rs"),
        view_code(&checked.parsed, &checked.analysis, Language::Rust).unwrap(),
    )
    .unwrap();
    fs::write(sources.join("reader.iris"), reader).unwrap();
    let examples = manifest.join("../../conformance/cases/1.0/spec-examples");
    for (module, case) in [
        ("cnf", "formats--format-cnf"),
        ("psplib", "formats--format-psplib"),
        ("qaplib", "formats--format-qaplib"),
        ("tsptw", "formats--format-tsptw"),
        ("nonogram", "formats--format-nonogram"),
        ("col", "formats--format-col"),
        ("tsplib", "formats--format-tsplib"),
        ("cvrplib", "formats--format-cvrplib"),
        ("wcnf", "formats--format-wcnf"),
        ("jobshop", "formats--format-jobshop"),
        ("sudoku", "formats--format-sudoku"),
        ("binpack", "formats--format-binpack"),
        ("taillard", "formats--format-taillard"),
        ("sparse", "cases--sparse-flatten"),
    ] {
        let reader = fs::read(examples.join(case).join("spec.iris")).unwrap();
        let checked = gecode_iris_cli::check_spec(&reader, module).unwrap();
        fs::write(
            sources.join(format!("{module}.rs")),
            view_code(&checked.parsed, &checked.analysis, Language::Rust).unwrap(),
        )
        .unwrap();
        fs::write(sources.join(format!("{module}.iris")), reader).unwrap();
        fs::copy(
            examples.join(case).join("input.bin"),
            sources.join(format!("{module}.txt")),
        )
        .unwrap();
    }
    for (case, input) in [
        ("cases--format-psplib-short", "psplib-short.txt"),
        ("cases--format-tsptw-window", "tsptw-window.txt"),
        ("cases--format-tsplib-missing", "tsplib-missing.txt"),
        ("cases--format-cvrplib-depot", "cvrplib-depot.txt"),
        ("cases--format-jobshop-duplicate", "jobshop-duplicate.txt"),
        ("cases--format-sudoku-box", "sudoku-box.txt"),
        ("cases--taillard-catalog-spans", "taillard-catalog.txt"),
    ] {
        fs::copy(examples.join(case).join("input.bin"), sources.join(input)).unwrap();
    }
    let main = fs::read_to_string(manifest.join("tests/opening-client/main.rs")).unwrap();
    fs::write(
        sources.join("main.rs"),
        main.replace("mod cvrplib;", "mod corpus;\nmod cvrplib;"),
    )
    .unwrap();

    let paths = gecode_iris_conformance::case::discover_for_version(
        &[manifest.join("../../conformance/cases/1.0")],
        "1.0",
        None,
    )
    .unwrap();
    let mut corpus = String::new();
    let mut count = 0;
    for path in paths {
        let case = gecode_iris_conformance::case::Case::load(&path, "1.0").unwrap();
        let source = fs::read(&case.spec).unwrap();
        let Ok(checked) = gecode_iris_cli::check_spec(&source, "reader") else {
            continue;
        };
        let generated = view_code(&checked.parsed, &checked.analysis, Language::Rust).unwrap();
        fs::write(sources.join(format!("view_{count:04}.rs")), generated).unwrap();
        corpus.push_str(&format!(
            "#[path = \"view_{count:04}.rs\"]\nmod case_{count:04};\n"
        ));
        count += 1;
    }
    assert!(count >= 30, "{count}");
    fs::write(sources.join("corpus.rs"), corpus).unwrap();
    let formatted = Command::new("rustfmt")
        .current_dir(&sources)
        .args(["--check", "--edition", "2024", "main.rs"])
        .output()
        .unwrap();
    assert!(
        formatted.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&formatted.stdout),
        String::from_utf8_lossy(&formatted.stderr)
    );

    let dependency = serde_json::to_string(&manifest.to_string_lossy()).unwrap();
    fs::write(work.join("Cargo.toml"), format!("[workspace]\n[package]\nname = \"iris-opening-client\"\nversion = \"0.0.0\"\nedition = \"2024\"\n[dependencies]\ngecode-iris = {{ path = {dependency} }}\nserde_json = \"1.0\"\n")).unwrap();
    fs::copy(manifest.join("../Cargo.lock"), work.join("Cargo.lock")).unwrap();
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let run = Command::new(&cargo)
        .current_dir(&work)
        .env("CARGO_TARGET_DIR", work.join("target"))
        .args(["run", "--offline", "--quiet"])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let lint = Command::new(cargo)
        .current_dir(&work)
        .env("CARGO_TARGET_DIR", work.join("target"))
        .args(["clippy", "--offline", "--locked", "--", "-D", "warnings"])
        .output()
        .unwrap();
    assert!(
        lint.status.success(),
        "{}",
        String::from_utf8_lossy(&lint.stderr)
    );
    println!(
        "Compiled and linted {count} generated views. {}",
        String::from_utf8_lossy(&run.stdout)
    );
}
