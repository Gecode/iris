//! The tables of East Asian wide characters that the Rust and C++ excerpts
//! use hold the same ranges. `scripts/east-asian-width.py` writes both; this
//! test catches an edit to one of them alone.
use std::path::Path;

/// The ranges in the table file at `path` from the repository root, and the
/// file's first line, which names the Unicode version.
fn table(path: &str) -> (String, Vec<(u32, u32)>) {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
    .unwrap();
    let header = text.lines().next().unwrap().to_owned();
    let ranges = text
        .lines()
        .filter_map(|line| {
            let row = line.trim().trim_end_matches(',');
            let row = row.strip_prefix(['(', '{'])?.strip_suffix([')', '}'])?;
            let (first, last) = row.split_once(", ")?;
            let number =
                |text: &str| u32::from_str_radix(text.strip_prefix("0x").unwrap(), 16).unwrap();
            Some((number(first), number(last)))
        })
        .collect();
    (header, ranges)
}

#[test]
fn rust_and_cpp_tables_agree() {
    let (rust_header, rust) = table("rust/iris-syntax/src/excerpt/wide.rs");
    let (cpp_header, cpp) = table("cpp/src/wide.hpp");
    assert!(rust_header.contains("Unicode 17.0.0"), "{rust_header}");
    assert_eq!(rust_header, cpp_header);
    assert!(rust.len() > 100, "{} ranges", rust.len());
    assert_eq!(rust, cpp);
    assert!(rust.windows(2).all(|pair| pair[0].1 + 1 < pair[1].0));
}
