//! The Neovim and Helix configurations and the Zed extension in `editors/`
//! start this server for the file type and comment syntax that Iris and
//! tree-sitter-iris use.
//!
//! No editor runs here, so this checks the settings each file must spell;
//! the editors' READMEs describe the checks by hand.
use gecode_iris_syntax::{LanguageVersion, SyntaxKind, parse};
use std::path::{Path, PathBuf};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repository().join(path))
        .unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// The lines of a TOML or Lua file without comments or surrounding blanks.
fn settings(text: &str, comment: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(comment))
        .map(str::to_owned)
        .collect()
}

fn assert_spells(lines: &[String], expected: &[&str], path: &str) {
    for line in expected {
        assert!(
            lines.iter().any(|found| found == line),
            "{path} lacks `{line}`"
        );
    }
}

#[test]
fn iris_comments_start_with_the_configured_token() {
    let parsed = parse(
        b"# comment\nx: int\n",
        "spec.iris",
        LanguageVersion::SUPPORTED,
    )
    .unwrap();
    let first = parsed.syntax().first_token().unwrap();
    assert_eq!(first.kind(), SyntaxKind::Comment);
    assert_eq!(first.text(), "# comment");
}

#[test]
fn neovim_starts_iris_lsp_for_iris_files() {
    let path = "editors/nvim/iris.lua";
    let lines = settings(&read(path), "--");
    assert_spells(
        &lines,
        &[
            "vim.filetype.add({ extension = { iris = 'iris' } })",
            "pattern = 'iris',",
            "vim.bo[args.buf].commentstring = '# %s'",
            "pcall(vim.treesitter.start, args.buf, 'iris')",
            "vim.lsp.config('iris', {",
            "cmd = { 'iris', 'lsp' },",
            "filetypes = { 'iris' },",
            "vim.lsp.enable('iris')",
        ],
        path,
    );
}

#[test]
fn helix_starts_iris_lsp_with_the_tree_sitter_grammars() {
    let path = "editors/helix/languages.toml";
    let lines = settings(&read(path), "#");
    assert_spells(
        &lines,
        &[
            "[language-server.iris]",
            "command = \"iris\"",
            "args = [\"lsp\"]",
            "name = \"iris\"",
            "scope = \"source.iris\"",
            "file-types = [\"iris\"]",
            "comment-token = \"#\"",
            "language-servers = [\"iris\"]",
            "grammar = \"iris\"",
            "name = \"iris_pattern\"",
            "injection-regex = \"^iris_pattern$\"",
            "grammar = \"iris_pattern\"",
            "source = { path = \"/path/to/iris/tree-sitter-iris\" }",
            "source = { path = \"/path/to/iris/tree-sitter-iris/pattern\" }",
        ],
        path,
    );
    // The grammar names, scope and file type are tree-sitter-iris's own,
    // and the injected language is the one its queries name.
    let grammars = read("tree-sitter-iris/tree-sitter.json");
    for spelling in [
        "\"name\": \"iris\"",
        "\"scope\": \"source.iris\"",
        "\"file-types\": [\"iris\"]",
        "\"name\": \"iris_pattern\"",
        "\"path\": \"pattern\"",
    ] {
        assert!(
            grammars.contains(spelling),
            "tree-sitter.json lacks {spelling}"
        );
    }
    assert!(
        read("tree-sitter-iris/queries/injections.scm")
            .contains("(#set! injection.language \"iris_pattern\")")
    );
}

#[test]
fn zed_starts_iris_lsp_with_the_tree_sitter_grammars() {
    let path = "editors/zed/extension.toml";
    let lines = settings(&read(path), "#");
    assert_spells(
        &lines,
        &[
            "[grammars.iris]",
            "path = \"tree-sitter-iris\"",
            "[grammars.iris_pattern]",
            "path = \"tree-sitter-iris/pattern\"",
            "[language_servers.iris]",
            "languages = [\"Iris\"]",
            "kind = \"process:exec\"",
            "args = [\"--version\"]",
        ],
        path,
    );
    let path = "editors/zed/languages/iris/config.toml";
    let lines = settings(&read(path), "#");
    assert_spells(
        &lines,
        &[
            "name = \"Iris\"",
            "grammar = \"iris\"",
            "path_suffixes = [\"iris\"]",
            "line_comments = [\"# \"]",
        ],
        path,
    );
    // The extension's Rust code finds `iris` on PATH, refuses one whose
    // `--version` does not list Iris 1.0, and adds `lsp`; its own tests in
    // editors/zed check the command it builds.
    let code = read("editors/zed/src/lib.rs");
    for spelling in [
        "worktree.which(\"iris\")",
        "const LANGUAGE: &str = \"1.0\";",
        ".arg(\"--version\")",
        "vec![\"lsp\".to_owned()]",
    ] {
        assert!(
            code.contains(spelling),
            "editors/zed/src/lib.rs lacks {spelling}"
        );
    }
    // `iris --version` lists the version this server reads in the form the
    // extension parses.
    assert_eq!(LanguageVersion::SUPPORTED.as_str(), "1.0");
    assert!(read("rust/iris-cli/src/command.rs").contains("\"{} (languages: {})\""));
}
