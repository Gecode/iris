const binary = ($, operand, operators, precedence) =>
  prec.left(
    precedence,
    seq(
      field("left", operand),
      field("operator", operators.length === 1 ? operators[0] : choice(...operators)),
      field("right", operand),
    ),
  );
// Pattern tokens decode source-string escapes in scanner.c, retaining byte ranges.
const words = [
  "int",
  "subtract",
  "float",
  "bigint",
  "decimal",
  "places",
  "word",
  "rest",
  "one",
  "of",
  "as",
  "indices",
  "from",
  "in",
  "where",
  "true",
  "false",
  "is",
  "layouts",
  "full",
  "lower",
  "upper",
  "diagonal",
  "by",
  "rows",
  "columns",
];
const symbols = [
  "{",
  "}",
  "{{",
  "}}",
  ":",
  "..",
  "..<",
  "(",
  ")",
  "[",
  "]",
  ".",
  ",",
  "+",
  "-",
  "*",
  "/",
  "%",
  "!",
  "==",
  "!=",
  "<=",
  ">=",
  "<",
  ">",
  "&&",
  "||",
  "|",
  "=>",
];
module.exports = grammar({
  name: "iris_pattern",
  extras: ($) => [$.space],
  externals: ($) => [
    $.text,
    $.identifier,
    $.integer,
    $.big_integer,
    $.float_literal,
    $.string,
    $.space,
    ...words.map((w) => w),
    ...symbols.map((s) => s),
  ],
  rules: {
    pattern: ($) => repeat(choice($.text, $.literal_brace, $.capture)),
    literal_brace: (_) => choice("{{", "}}"),
    capture: ($) => seq("{", field("name", $.identifier), ":", field("reader", $._scalar), "}"),
    _scalar: ($) =>
      choice(
        $.integer_reader,
        $.primitive_reader,
        $.decimal_reader,
        $.vocabulary_reader,
        $.layouts_reader,
        $.identifier,
      ),
    integer_reader: ($) => seq(choice("int", $.numeric_range), optional(seq("subtract", $._atom))),
    primitive_reader: (_) => choice("float", "bigint", "word", "rest"),
    decimal_reader: ($) => seq("decimal", "places", $.integer, optional($.bound)),
    vocabulary_reader: ($) =>
      seq(
        "one",
        "of",
        $.string,
        repeat(seq("|", $.string)),
        optional(seq("as", "indices", "from", $.integer)),
      ),
    layouts_reader: ($) =>
      seq("layouts", "{", optional(seq($.packing, repeat(seq(",", $.packing)))), "}"),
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
        seq(field("lower", $._sum), "..", optional(field("upper", $._sum))),
        seq("..", field("upper", $._sum)),
        seq(optional(field("lower", $._sum)), "..<", field("upper", $._sum)),
      ),
    bound: ($) =>
      choice(
        seq(choice("<=", ">=", "<", ">"), $._sum),
        seq("in", $._sum, choice("..", "..<"), $._sum),
      ),
    boolean: (_) => choice("true", "false"),
    _expression: ($) => choice($._conjunction, alias($._or, $.binary_expression)),
    _or: ($) => binary($, $._expression, ["||"], 1),
    _conjunction: ($) => choice($._comparison, alias($._and, $.binary_expression)),
    _and: ($) => binary($, $._conjunction, ["&&"], 2),
    _comparison: ($) => choice($._sum, $.comparison_expression, $.tag_expression),
    comparison_expression: ($) =>
      seq(
        field("left", $._sum),
        field("operator", choice("==", "!=", "<", ">", "<=", ">=")),
        field("right", $._sum),
      ),
    tag_expression: ($) => seq(field("value", $._sum), "is", field("tag", $.identifier)),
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
        $.float_literal,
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
          choice(
            seq(".", field("field", $.identifier)),
            seq("[", field("index", $._expression), "]"),
          ),
        ),
      ),
  },
});
