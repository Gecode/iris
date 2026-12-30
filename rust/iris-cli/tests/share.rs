//! The shell completions and man pages in `share/`, which the release archives
//! carry, are what `iris completions` and `iris man-pages` print now. Run with
//! `IRIS_BLESS=1` to write them after a change to the command line. The README's
//! synopsis has the options that `--help` lists.
use std::{
    collections::{BTreeMap, BTreeSet},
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

/// The long options that `text` names, without `--help`, which every command has.
fn options(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter(|word| word.starts_with("--") && word.len() > 2 && *word != "--help")
        .map(str::to_owned)
        .collect()
}

/// The commands below `path`, as clap's help lists them, `help` left out.
fn commands(path: &[&str]) -> Vec<String> {
    let help = String::from_utf8(iris(&[path, &["--help"]].concat())).unwrap();
    help.lines()
        .skip_while(|line| *line != "Commands:")
        .skip(1)
        .take_while(|line| !line.is_empty())
        // A command stands two columns in; a wrapped description stands further in.
        .filter(|line| line.starts_with("  ") && !line.starts_with("   "))
        .map(|line| line.split_whitespace().next().unwrap().to_owned())
        .filter(|name| name != "help")
        .collect()
}

#[test]
fn the_readme_synopsis_has_the_options_of_every_command() {
    let readme =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md")).unwrap();
    let block = readme.split("```text\n").nth(1).unwrap();
    let block = block.split("```").next().unwrap();
    // A line that starts in column one starts a command.
    let mut documented = BTreeMap::new();
    for entry in format!("\n{block}").split("\niris ").skip(1) {
        let mut words = entry.split_whitespace();
        let mut name = words.next().unwrap().to_owned();
        if name == "gen" && words.next() == Some("builder") {
            name.push_str(" builder");
        }
        assert!(documented.insert(name, options(entry)).is_none(), "{entry}");
    }

    let mut names = commands(&[]);
    names.extend(commands(&["gen"]).iter().map(|name| format!("gen {name}")));
    let actual: BTreeMap<_, _> = names
        .into_iter()
        .map(|name| {
            let args: Vec<_> = name.split(' ').chain(["--help"]).collect();
            let help = String::from_utf8(iris(&args)).unwrap();
            // Only the lines that declare an option: descriptions name others.
            let declared: Vec<_> = help
                .lines()
                .map(str::trim_start)
                .filter(|line| line.starts_with('-'))
                .map(|line| line.split("  ").next().unwrap())
                .collect();
            let declared = options(&declared.join("\n"));
            (name, declared)
        })
        .collect();
    assert!(actual["read"].contains("--index"), "{actual:?}");
    assert_eq!(documented, actual);
}
