//! Specs beyond the corpus for the round trips whose programs javac
//! compiles: every layout form at a few widths, operands that a linter could
//! take for mistakes, and the limits of the syntax.
use super::{equal_operands, layout_forms};

/// Lengths of names and text for every layout form, on either side of the
/// widths where a call, then a line, is full.
const LAYOUT_LENGTHS: &[usize] = &[1, 16, 33, 56, 72, 96];

/// Every layout form at each length, alone and in nested blocks.
pub fn layout_specs() -> Vec<(String, String)> {
    let mut specs = Vec::new();
    for (title, form) in layout_forms::FORMS {
        for depth in [0, 4] {
            if depth > 0 && !layout_forms::nests(form) {
                continue;
            }
            for &length in LAYOUT_LENGTHS {
                let (name, text) = ("n".repeat(length), "t".repeat(length));
                let module = format!("{}_{depth}_{length}", title.replace('-', "_"));
                specs.push((module, layout_forms::spec(form, &name, &text, depth)));
            }
        }
    }
    specs
}

/// Operators with equal and with different operands.
pub fn operand_specs() -> Vec<(String, String)> {
    let lists = [
        ("equal", equal_operands::EQUAL),
        ("different", equal_operands::DIFFERENT),
    ];
    lists
        .iter()
        .flat_map(|(title, expressions)| {
            expressions
                .iter()
                .enumerate()
                .map(move |(index, expression)| {
                    let name = format!("{title}_{index}");
                    (name, equal_operands::spec(expression))
                })
        })
        .collect()
}

/// Specs at the nesting limits of the syntax.
pub fn limit_specs() -> Vec<(String, String)> {
    let blocks: String = (0..256).map(|level| format!("b{level}: {{\n")).collect();
    let comprehensions: String = (0..255)
        .map(|level| format!("sum(v{level} in a: "))
        .collect();
    let named = |name: &str, text: String| (name.to_owned(), text);
    vec![
        named(
            "limit_blocks",
            format!("{blocks}v: int\n{}", "}\n".repeat(256)),
        ),
        named(
            "limit_parentheses",
            format!("x: int\nlet y = {}x{}\n", "(".repeat(255), ")".repeat(255)),
        ),
        named(
            "limit_unary",
            format!("x: int\nlet y = {}x\n", "-".repeat(255)),
        ),
        named(
            "limit_operators",
            format!("x: int\nlet y = x{}\n", " + x".repeat(254)),
        ),
        named(
            "limit_comprehensions",
            format!(
                "a: [2] int\nlet y = {comprehensions}v0{}\n",
                ")".repeat(255)
            ),
        ),
        named("limit_arrays", format!("a: {}int\n", "[1] ".repeat(256))),
    ]
}
