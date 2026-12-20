//! The release check of the Rust API: builds and runs the hand-written
//! client in `tests/release-client` as a crate outside the workspace, against
//! views generated fresh from its fixed reader specs and library declaration.
//!
//! The client spells out the public names, types, nesting and presence it
//! expects, so it is separate from the generator's own tests and from the
//! round trips. Update it with each intentional change until publication.
use gecode_iris::Library;
use gecode_iris_gen::{Language, view_code};
use std::{fs, path::PathBuf, process::Command};

#[test]
fn the_release_client_compiles_and_runs_against_fresh_views() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let client = manifest.join("tests/release-client");
    let work = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("release-client");
    let sources = work.join("src");
    fs::create_dir_all(&sources).unwrap();

    let declaration = fs::read(client.join("gecode.iris-library")).unwrap();
    let gecode = Library::parse(&declaration, "gecode.iris-library").unwrap();
    for (module, reader) in [("view", "reader.iris"), ("suite", "suite.iris")] {
        let source = fs::read(client.join(reader)).unwrap();
        let checked = gecode_iris_cli::check_spec_with_libraries(
            &source,
            reader,
            std::slice::from_ref(&gecode),
        )
        .unwrap();
        let view = view_code(&checked.parsed, &checked.analysis, Language::Rust).unwrap();
        assert!(
            !view.contains("gecode_iris::build"),
            "a view needs only the data API:\n{view}"
        );
        fs::write(sources.join(format!("{module}.rs")), view).unwrap();
    }
    for file in [
        "main.rs",
        "reader.iris",
        "suite.iris",
        "gecode.iris-library",
        "jobs.txt",
        "wide.txt",
        "suite.txt",
    ] {
        fs::copy(client.join(file), sources.join(file)).unwrap();
    }
    for format in ["wcnf", "qaplib"] {
        fs::copy(
            manifest.join(format!("../../formats/{format}/{format}.iris")),
            work.join(format!("{format}.iris")),
        )
        .unwrap();
    }
    let main = fs::read_to_string(sources.join("main.rs")).unwrap();
    assert!(
        !main.contains("gecode_iris::build") && !main.contains("gecode_iris_"),
        "the client uses only the stable paths of gecode-iris"
    );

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
    fs::write(
        work.join("Cargo.toml"),
        format!(
            "[workspace]\n[package]\nname = \"iris-release-client\"\nversion = \"0.0.0\"\n\
             edition = \"2024\"\n[dependencies]\ngecode-iris = {{ path = {dependency} }}\n"
        ),
    )
    .unwrap();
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
    print!("{}", String::from_utf8_lossy(&run.stdout));
}
