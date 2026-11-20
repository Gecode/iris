//! The shell completions and man pages in `share/`, which the release archives
//! carry, are what `iris completions` and `iris man-pages` print now. Run with
//! `IRIS_BLESS=1` to write them after a change to the command line.
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn share() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("share")
}
fn bless() -> bool {
    std::env::var_os("IRIS_BLESS").is_some_and(|value| value == "1")
}
fn iris(args: &[&str]) -> Vec<u8> {
    let output = Command::new(env!("CARGO_BIN_EXE_iris"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "iris {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

/// The files directly in `directory`, by name.
fn files(directory: &Path) -> BTreeMap<String, Vec<u8>> {
    let Ok(entries) = fs::read_dir(directory) else {
        return BTreeMap::new();
    };
    entries
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, fs::read(&path).unwrap())
        })
        .collect()
}

/// Checks that `directory` holds exactly `expected`, or with `IRIS_BLESS=1`
/// makes it so.
fn compare(directory: &Path, expected: &BTreeMap<String, Vec<u8>>) {
    if bless() {
        let _ = fs::remove_dir_all(directory);
        fs::create_dir_all(directory).unwrap();
        for (name, bytes) in expected {
            fs::write(directory.join(name), bytes).unwrap();
        }
        return;
    }
    let actual = files(directory);
    let names = |files: &BTreeMap<String, Vec<u8>>| files.keys().cloned().collect::<Vec<_>>();
    assert_eq!(
        names(&actual),
        names(expected),
        "{} is stale; run with IRIS_BLESS=1 to write it",
        directory.display()
    );
    for (name, bytes) in expected {
        assert!(
            actual[name] == *bytes,
            "{} is stale; run with IRIS_BLESS=1 to write it",
            directory.join(name).display()
        );
    }
}

#[test]
fn completions_are_current() {
    let expected = [
        ("iris.bash", "bash"),
        ("_iris", "zsh"),
        ("iris.fish", "fish"),
    ]
    .into_iter()
    .map(|(name, shell)| (name.to_owned(), iris(&["completions", shell])))
    .collect();
    compare(&share().join("completions"), &expected);
}

#[test]
fn man_pages_are_current() {
    let scratch = tempfile::tempdir().unwrap();
    let written = scratch.path().join("man1");
    iris(&["man-pages", written.to_str().unwrap()]);
    let expected = files(&written);
    assert!(expected.contains_key("iris.1") && expected.contains_key("iris-read.1"));
    compare(&share().join("man/man1"), &expected);
}
