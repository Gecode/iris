//! Layout forms for the width sweeps of the Rust backend.
//!
//! Each form is a reader spec with holes for what the sweeps vary: `@n` is a
//! name, and `@t` is the text of a string.

/// Every form that the Rust backend lays out, with a title for failures.
pub const FORMS: &[(&str, &str)] = &[
    ("let", "let @n = 1\n"),
    ("let-string", "let x = \"@t\"\n"),
    ("let-both", "let @n = \"@t\"\n"),
    ("compute", "@n = 1\n"),
    ("param", "param @n: int\n"),
    ("param-default", "param @n: word = \"@t\"\n"),
    ("read", "@n: int\n"),
    ("read-each", "@n: int\nx: [@n] [@n] int\n"),
    ("read-each-as", "@n: int\nx: [@n as @ni] { y: 0..@ni }\n"),
    ("read-range", "@n: int\nx: 1..@n\n"),
    ("read-range-both", "@n: int\nx: @n..<@n\n"),
    ("read-subtract", "@n: int\nx: [2] int subtract @n\n"),
    ("read-one-of", "x: one of \"@t\" | \"b\"\n"),
    (
        "read-chars",
        "@n: [2] line chars \"ab\" as indices from 1\n",
    ),
    ("read-until", "@n: [until \"@t\"] word\n"),
    ("read-decimal", "@n: int\nx: decimal places 2 <= @n\n"),
    ("read-matrix", "@n: int\nx: matrix[@n, @n] int\n"),
    ("read-line", "@n: line rest\n"),
    ("format", "format \"@t\"\nx: int\n"),
    ("comment", "comment \"@t\" \"x\"\n"),
    ("stop", "stop \"@t\"\n"),
    ("expect", "expect \"@t\"\n"),
    ("line-of", "@n: int\nline of \"-\"\n"),
    ("type", "type @n = 1..9\nx: @n\n"),
    ("type-block", "type @n = { a: int, b: word }\nx: [2] @n\n"),
    ("call", "@n: [2] int\nlet y = sum(@n)\n"),
    (
        "call-many",
        "@n: [2] int\nlet y = max(@n) + min(@n) * size(@n)\n",
    ),
    ("call-string", "let y = size(\"@t\")\n"),
    ("index", "@n: [2] 0..1\nlet y = @n[@n[0]]\n"),
    ("field", "rs: [1] { @n: int }\nlet y = rs[0].@n\n"),
    ("check", "@n: int\ncheck @n > 0 \"m\"\n"),
    ("check-message", "@n: int\ncheck @n > 0 \"@t\"\n"),
    ("check-at", "@n: [2] int\ncheck @n[0] > 0 at @n \"@t\"\n"),
    ("binary", "@n: int\nlet y = @n + @n * 2\n"),
    ("binary-wide", "@n: int\nlet y = @n + @n - @n * @n / 2\n"),
    ("comparison", "@n: word\nlet y = @n == \"@t\"\n"),
    ("unary", "@n: int\nlet y = -@n + 1\n"),
    ("each-block", "@n: int\nx: [@n] {\ny: int\n}\n"),
    ("each-empty", "@n: int\nx: [@n] {\n}\n"),
    ("each-sum", "@n: int\nx: [@n + @n] {\ny: int\n}\n"),
    ("until-blank", "@n: [until blank] line {\ny: int\n}\n"),
    ("line-pattern", "line \"@t\"\n"),
    ("line-capture", "x: line \"{@n:int}\"\n"),
    ("line-text-capture", "x: line \"@t{@n:int}\"\n"),
    (
        "sections",
        "sections until \"@t\" {\n@n: \"a\" {\nx: int\n}\n}\n",
    ),
    (
        "sections-inline",
        "sections until eof {\n@n: \"@t\" [2] [3] int\nb: \"b\" keyed 1..2 of [2] int\n}\n",
    ),
    (
        "sections-inline-block",
        "sections until eof {\n@n: \"@t\" [2] {\nx: int\n}\n_: \"b\" [2] {\nx: int\n}\n}\n",
    ),
    (
        "sections-modifiers",
        "sections until eof skip other {\noptional @n: \"@t\" int\nmany b: \"b\" word\n}\n",
    ),
    ("if", "@n: int\nx: if @n > 0 then int else int\n"),
    (
        "if-block",
        "@n: int\nx: if @n > 0 then { a: int } else { a: int }\n",
    ),
    (
        "choice",
        "x: choice {\n\"@t\" => @n { a: int }\notherwise => other { b: int }\n}\n",
    ),
    (
        "comprehension-name",
        "xs: [2] int\nlet y = sum(@n in xs: @n)\n",
    ),
    (
        "comprehension-domain",
        "@n: [2] int\nlet y = all(v in @n: v > 0)\n",
    ),
    (
        "comprehension-where",
        "@n: [2] int\nlet y = sum(v in @n where v > 0: v)\n",
    ),
    (
        "comprehension-binary",
        "@n: [2] int\nlet y = sum(v in @n: v + @n[0] + @n[1])\n",
    ),
    (
        "comprehension-nested",
        "xs: [2] int\nlet y = sum(@n in xs: sum(w in xs: @n + w))\n",
    ),
    (
        "comprehension-block",
        "@n: int\nxs: [2] int\nlet y = sum(v in xs: @n + @n + @n + @n)\n",
    ),
    (
        "comprehension-records",
        "@n: [1] { x: int }\nlet y = sum(v in @n: v.x)\n",
    ),
    (
        "comprehension-in-check",
        "@n: [2] int\ncheck all(v in @n: v > 0) \"@t\"\n",
    ),
];

/// Whether a form can stand in a block, which a setting cannot.
pub fn nests(form: &str) -> bool {
    !["format ", "comment ", "stop ", "param ", "type "]
        .iter()
        .any(|setting| form.starts_with(setting))
}

/// The spec of a form, inside `depth` nested blocks.
pub fn spec(form: &str, name: &str, text: &str, depth: usize) -> String {
    let body = form.replace("@n", name).replace("@t", text);
    let open: String = (0..depth).map(|level| format!("b{level}: {{\n")).collect();
    let close = "}\n".repeat(depth);
    format!("{open}{body}{close}")
}
