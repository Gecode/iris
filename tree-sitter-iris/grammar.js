const modifiers = ["optional", "many", "required"];
const keywords =
  "after as at bigint blank by chars check choice columns comment decimal default diagonal else eof expect false float format from full if ignore in indices instances int is key keyed layout layouts let line lines lower many matrix of one optional or other otherwise param places raw required rest rows sections separators skip stop strict subtract then true type until upper when where word wrapped".split(
    " ",
  );
// Iris 1.0 recognition, following spec/1.0/grammar.lark.
const separated = ($, rule) =>
  seq(optional($._newline), repeat(seq(rule, $._separator)), optional(rule));
// Outside brackets a break stands only where a rule names it.
const broken = ($, rule) => seq(optional($._newline), rule);
const binary = ($, operand, operators, precedence) =>
  prec.left(
    precedence,
    seq(
      field("left", operand),
      field("operator", operators.length === 1 ? operators[0] : choice(...operators)),
      broken($, field("right", operand)),
    ),
  );
module.exports = grammar({
  name: "iris",
  inline: ($) => [$._name, $._arm_name],
  // src/scanner.c reads breaks and counts the open brackets, inside which a
  // break is a blank.
  externals: ($) => ["(", ")", "[", "]", $._bracket_break, $._newline, $._in_string],
  extras: ($) => [/[ \t]+/, $.comment, $._bracket_break],
  word: ($) => $.identifier,
  reserved: {
    global: ($) => [],
    // The words of the other readers name none where only a scalar fits.
    reader: ($) => ["if", "line", "raw", "chars", "keyed", "matrix", "choice"],
    range_end: ($) => ["subtract", "layout", "strict", "wrapped", "default", "then", "else"],
  },
  conflicts: ($) => [[$.section_arm, $.arm_modifier]],
  rules: {
    source_file: ($) => separated($, $._item),
    _separator: ($) => choice($._newline, seq(",", optional($._newline))),
    comment: (_) => /#[^\r\n\x00\x0b\x0c]*/,
    _item: ($) => choice($.setting, $.parameter, $.instances, $._statement),
    setting: ($) =>
      choice(
        seq("format", $.string),
        seq("comment", repeat1($.string)),
        seq("stop", $.string),
        seq("ignore", "blank", "lines"),
        seq("separators", $.string),
      ),
    parameter: ($) =>
      seq(
        "param",
        field("name", $._name),
        ":",
        broken($, field("reader", $._scalar)),
        optional(seq("=", broken($, field("value", $._expression)))),
      ),
    instances: ($) =>
      seq(
        "instances",
        optional(field("count", $._atom)),
        optional(seq("key", field("key", $.path))),
        field("body", $.block),
      ),
    _statement: ($) =>
      choice(
        $.read_declaration,
        $.computed_declaration,
        $.let_declaration,
        $.type_declaration,
        $.check_statement,
        $.expect_statement,
        $.skip_statement,
        $.line_statement,
        $.sections,
      ),
    read_declaration: ($) => seq(field("name", $._name), ":", broken($, field("reader", $._reader))),
    computed_declaration: ($) => seq(field("name", $._name), "=", broken($, field("value", $._expression))),
    let_declaration: ($) => seq("let", field("name", $._name), "=", broken($, field("value", $._expression))),
    type_declaration: ($) => seq("type", field("name", $._name), "=", broken($, field("reader", $._reader))),
    check_statement: ($) =>
      seq(
        "check",
        field("condition", $._expression),
        optional(seq("at", field("path", $.path))),
        broken($, field("message", $.string)),
      ),
    expect_statement: ($) => seq("expect", $.string),
    skip_statement: (_) => seq("skip", "blank", "lines"),
    line_statement: ($) => seq("line", choice($.pattern_string, $.block, seq("of", $.string))),
    sections: ($) =>
      seq(
        "sections",
        "until",
        choice($.pattern_string, "eof"),
        optional(seq("skip", "other")),
        "{",
        separated($, $.section_arm),
        "}",
      ),
    section_arm: ($) =>
      choice(
        seq(
          choice(field("name", $._arm_name), seq($.arm_modifier, field("name", $._name))),
          ":",
          $.labels,
          $._inline_reader,
        ),
        seq(
          field("name", $._arm_name),
          ":",
          $.labels,
          "keyed",
          field("lower", $._sum),
          "..",
          field("upper", $._sum),
          "of",
          $._inline_reader,
        ),
        seq(
          choice(
            field("name", $._arm_name),
            seq(
              choice("optional", seq("required", "when", $._expression)),
              field("name", $._name),
            ),
          ),
          ":",
          "after",
          $.labels,
          broken($, $._reader),
        ),
      ),
    // What an arm reads on the rest of its line. Only a scalar has a default.
    _inline_reader: ($) =>
      choice(seq($._scalar, optional(seq("default", $._atom))), $._structure),
    arm_modifier: ($) => choice("optional", "many", seq("required", "when", $._expression)),
    labels: ($) => seq($.string, repeat(seq("|", broken($, $.string)))),
    block: ($) => seq("{", separated($, $._item), "}"),
    _reader: ($) => choice($._scalar, $._structure, $.keyed_reader),
    _structure: ($) =>
      choice(
        $.block,
        $.conditional_reader,
        $.line_reader,
        $.raw_reader,
        $.chars_reader,
        $.array_reader,
        $.matrix_reader,
        $.choice_reader,
      ),
    conditional_reader: ($) =>
      seq(
        "if",
        field("condition", $._expression),
        "then",
        field("consequence", $._reader),
        "else",
        field("alternative", $._reader),
      ),
    line_reader: ($) => seq("line", choice($._reader, $.pattern_string)),
    raw_reader: (_) => "raw",
    chars_reader: ($) => seq("chars", optional(seq($.string, optional($.index_mapping)))),
    index_mapping: ($) => seq("as", "indices", "from", $.integer),
    array_reader: ($) =>
      choice(
        seq(
          "[",
          optional(seq($._expression, optional(seq("as", field("index", $._name))))),
          "]",
          field("element", $._reader),
        ),
        seq("[", $.numeric_range, "]", field("element", $._reader)),
        seq("[", "until", "blank", optional(seq("or", "eof")), "]", field("element", $._reader)),
        seq("[", "until", choice($.signed_integer, $.string), "]", field("element", $._reader)),
      ),
    signed_integer: ($) => seq(optional("-"), choice($.integer, $.big_integer)),
    keyed_reader: ($) =>
      seq(
        "keyed",
        field("count", $._atom),
        "by",
        field("key", $._name),
        "from",
        $.integer,
        "line",
        $.block,
      ),
    matrix_reader: ($) =>
      seq(
        "matrix",
        "[",
        field("rows", $._expression),
        ",",
        field("columns", $._expression),
        "]",
        field("element", $._scalar),
        optional(choice("strict", "wrapped", seq("layout", $.path))),
      ),
    choice_reader: ($) => seq("choice", "{", separated($, $.choice_branch), "}"),
    choice_branch: ($) =>
      seq(
        choice(seq(optional("line"), $.pattern_string), "otherwise"),
        "=>",
        field("tag", $._name),
        field("body", $.block),
      ),
    _scalar: ($) =>
      choice(
        $.integer_reader,
        $.primitive_reader,
        $.decimal_reader,
        $.vocabulary_reader,
        $.layouts_reader,
        reserved("reader", $.identifier),
      ),
    integer_reader: ($) =>
      seq(choice("int", $.numeric_range), optional(seq("subtract", field("adjustment", $._atom)))),
    primitive_reader: (_) => choice("float", "bigint", "word", "rest"),
    decimal_reader: ($) => seq("decimal", "places", $.integer, optional($.bound)),
    vocabulary_reader: ($) => seq("one", "of", $.labels, optional($.index_mapping)),
    layouts_reader: ($) => seq("layouts", "{", separated($, $.packing), "}"),
    packing: ($) =>
      seq(
        $.string,
        "=>",
        choice(
          "full",
          seq(choice("lower", "upper"), optional("diagonal"), "by", choice("rows", "columns")),
        ),
      ),
    numeric_range: ($) =>
      choice(
        seq(field("lower", $._sum), "..", optional(field("upper", reserved("range_end", $._sum)))),
        seq("..", field("upper", $._sum)),
        seq(optional(field("lower", $._sum)), "..<", field("upper", $._sum)),
      ),
    bound: ($) =>
      choice(
        seq(choice("<=", ">=", "<", ">"), $._sum),
        seq("in", $._sum, choice("..", "..<"), $._sum),
      ),
    _expression: ($) => choice($._conjunction, alias($._or, $.binary_expression)),
    _or: ($) => binary($, $._expression, ["||"], 1),
    _conjunction: ($) => choice($._comparison, alias($._and, $.binary_expression)),
    _and: ($) => binary($, $._conjunction, ["&&"], 2),
    _comparison: ($) => choice($._sum, $.comparison_expression, $.tag_expression),
    comparison_expression: ($) =>
      seq(
        field("left", $._sum),
        field("operator", choice("==", "!=", "<", ">", "<=", ">=")),
        broken($, field("right", $._sum)),
      ),
    tag_expression: ($) => prec(1, seq(field("value", $._sum), "is", broken($, field("tag", $._name)))),
    _sum: ($) => choice($._product, alias($._addition, $.binary_expression)),
    _addition: ($) => binary($, $._sum, ["+", "-"], 3),
    _product: ($) => choice($._unary, alias($._multiplication, $.binary_expression)),
    _multiplication: ($) => binary($, $._product, ["*", "/", "%"], 4),
    _unary: ($) => choice($._atom, $.unary_expression),
    unary_expression: ($) =>
      prec(5, seq(field("operator", choice("-", "!")), field("operand", $._unary))),
    _atom: ($) =>
      choice(
        $.integer,
        $.big_integer,
        $.float,
        $.string,
        $.boolean,
        $.parenthesized_expression,
        $.path,
        $.call_expression,
      ),
    parenthesized_expression: ($) => seq("(", $._expression, ")"),
    call_expression: ($) =>
      seq(
        field("function", $.identifier),
        "(",
        choice($.binder, seq($._expression, repeat(seq(",", $._expression)))),
        ")",
      ),
    binder: ($) =>
      seq(
        field("name", $.identifier),
        "in",
        field("collection", $._expression),
        optional(seq("where", field("filter", $._expression))),
        ":",
        field("body", $._expression),
      ),
    path: ($) =>
      seq(
        field("root", $.identifier),
        repeat(
          choice(seq(".", field("field", $._name)), seq("[", field("index", $._expression), "]")),
        ),
      ),
    // Names remain syntactic even when resolution will reject a reserved word.
    _name: ($) => choice($.identifier, ...keywords.map((word) => alias(word, $.identifier))),
    // A modifier word before an arm is always the modifier.
    _arm_name: ($) =>
      choice(
        $.identifier,
        ...keywords
          .filter((word) => !modifiers.includes(word))
          .map((word) => alias(word, $.identifier)),
      ),
    identifier: (_) => /[a-zA-Z_][a-zA-Z0-9_]*/,
    integer: (_) => /[0-9]+/,
    big_integer: (_) => token(prec(1, /[0-9]+n/)),
    float: (_) => token(prec(1, /[0-9]+(\.[0-9]+([eE][+-]?[0-9]+)?|[eE][+-]?[0-9]+)/)),
    boolean: (_) => prec(1, choice("true", "false")),
    string: ($) => seq('"', optional($.string_content), $._quote),
    pattern_string: ($) => seq('"', optional($.string_content), $._quote),
    // The scanner never reads _in_string; it tells the scanner of a string.
    _quote: ($) => choice(token.immediate('"'), $._in_string),
    string_content: ($) =>
      repeat1(choice(token.immediate(prec(1, /[^"\\\x00-\x1f]+/)), $.escape_sequence)),
    // Split the scalar ranges to exclude surrogates without regexp lookahead.
    escape_sequence: (_) =>
      token.immediate(
        /\\(["\\nrt]|u\{(0{0,2}([0-9a-cA-Ce-fE-F][0-9a-fA-F]{3}|[dD][0-7][0-9a-fA-F]{2})|[0-9a-fA-F]{1,3}|0?[1-9a-fA-F][0-9a-fA-F]{4}|10[0-9a-fA-F]{4})\})/,
      ),
  },
});
