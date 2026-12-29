fn main() {
    for file in [
        "src/parser.c",
        "src/scanner.c",
        "pattern/src/parser.c",
        "pattern/src/scanner.c",
    ] {
        println!("cargo:rerun-if-changed={file}");
    }
    cc::Build::new()
        .include("src")
        .file("src/parser.c")
        .file("src/scanner.c")
        .file("pattern/src/parser.c")
        .file("pattern/src/scanner.c")
        .flag_if_supported("-std=c11")
        .compile("tree-sitter-iris");
}
