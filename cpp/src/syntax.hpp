#pragma once

#include "diagnostics.hpp"
#include "memory.hpp"

#include <cstddef>
#include <cstdint>
#include <optional>

namespace iris::detail {

/*
 * The syntax tree of the reader specs this reader implements: the forms of
 * steps 0 to 3 of docs/1.0-reader-cases.md. The parser rejects every other
 * valid form with an error that names the task that owns it.
 */

/// A name in a reader spec and where it is
struct Name {
  String text{};
  Bytes range{};
};

/// A comparison operator
enum class Comparison {
  Equal,
  NotEqual,
  Less,
  Greater,
  LessEqual,
  GreaterEqual
};

/// An arithmetic operator
enum class Arithmetic { Add, Subtract, Multiply, Divide, Remainder };

/// A short-circuit logical operator
enum class Logical { And, Or };

/// A function: of an array or string, of a value's presence, or a
/// quantifier over the elements of an array
enum class Function {
  Size,
  Sum,
  Min,
  Max,
  Distinct,
  Present, ///< Whether an optional value is present
  Flatten, ///< The present values, or the elements of the inner arrays
  All,     ///< Whether a condition holds for every element
  Any,     ///< Whether a condition holds for some element
};

/// The kind of an expression
enum class ExprKind {
  Int,        ///< An integer literal
  String,     ///< A string literal
  Bool,       ///< `true` or `false`
  Path,       ///< A name followed by fields and subscripts, such as `xs[0].y`
  Negate,     ///< `-e` on anything but an integer literal
  Not,        ///< `!e` on a boolean
  Arithmetic, ///< An arithmetic operation on two integers
  Compare,    ///< A comparison of two integers
  Logical,    ///< `&&` or `||` on two booleans
  Call,       ///< A function applied to one argument, or a quantifier
              ///< `all(x in a [where p]: q)` over its binder
};

struct Expr;

/// A step of a path after its first name: a field name, or a subscript
struct PathStep {
  /// The field name, when there is no subscript
  Name field{};
  /// The subscript expression
  Node<Expr> subscript{};
  /// The field name, or the brackets around the subscript
  Bytes range{};
};

/// An expression
struct Expr {
  ExprKind kind{};
  /// The whole expression, a sign of a literal included
  Bytes range{};
  /// The value of an integer literal
  std::int64_t value = 0;
  /// The decoded text of a string literal
  String text{};
  /// The value of a boolean literal
  bool truth = false;
  /// The first name of a path and the steps after it
  Name head{};
  Seq<PathStep> steps{};
  /// The operator of an operation
  Comparison comparison = Comparison::Equal;
  Arithmetic arithmetic = Arithmetic::Add;
  Logical logical = Logical::And;
  /// The function of a call
  Function function = Function::Size;
  /// The operator of an operation, or the function name of a call
  Bytes op{};
  /// The operands of an operation, or the operand of a negation or the
  /// argument of a call in `left`; the array of a quantifier in `left` and
  /// its condition in `right`
  Node<Expr> left{};
  Node<Expr> right{};
  /// The binder of a quantifier and its `where` filter, if it has one
  std::optional<Name> binder{};
  Node<Expr> filter{};
};

struct Stmt;
struct PatternPart;

/// A quoted string that a line starts with: a label of a section, or a
/// word of a vocabulary
struct Label {
  /// The decoded text
  String text{};
  /// The quoted string
  Bytes range{};
};

/// The kind of a reader
enum class ReaderKind {
  Int,        ///< `int`, or an integer range such as `0..<m`
  Word,       ///< `word`
  Rest,       ///< `rest`
  Raw,        ///< `raw`
  Named,      ///< A reader named by `type`
  Block,      ///< `{ ... }`
  Repeat,     ///< `[...] element`
  Line,       ///< `line element`
  Pattern,    ///< `line "pattern"`, a record of the captures
  Matrix,     ///< `matrix[r, c] element`, with a row boundary
  Vocabulary, ///< `one of "a" | "b"`: one of the listed words, as a string
};

/// How a matrix bounds its rows to the lines of the input
/// (spec/1.0/reading.md, keyed rows and matrices)
enum class RowBoundary {
  Free,    ///< No suffix: the cells of a row are the next tokens
  Strict,  ///< `strict`: each row is exactly one physical line
  Wrapped, ///< `wrapped`: each row starts on a fresh line and may wrap
};

/// How a repetition decides its number of elements
enum class RepeatForm {
  Count,           ///< `[n]`: an evaluated count
  CountRange,      ///< `[0..]`: a count read with an integer range
  Open,            ///< `[]`: up to the end of the current input
  UntilBlank,      ///< `[until blank]`
  UntilBlankOrEof, ///< `[until blank or eof]`
  UntilSentinel,   ///< `[until 0]`: up to a sentinel token
};

/// A reader
struct Reader {
  ReaderKind kind{};
  /// The scalar reader's span, the name of a named reader, the braces of a
  /// block, the brackets of a repetition, the `line` keyword of a line
  /// or pattern, or a matrix from `matrix` to its closing bracket
  Bytes range{};
  /// The bounds of an integer range, each absent when open
  Node<Expr> lower{};
  Node<Expr> upper{};
  /// Whether the range excludes its upper bound
  bool exclusive = false;
  /// The `subtract` keyword of an integer reader and its amount
  Bytes subtract{};
  Node<Expr> adjustment{};
  /// The name of a named reader
  Name name{};
  /// The statements of a block
  Seq<Node<Stmt>> body{};
  /// How a repetition counts its elements
  RepeatForm form = RepeatForm::Count;
  /// The evaluated count of a repetition
  Node<Expr> count{};
  /// The integer range that reads the count of a repetition
  Node<Reader> count_reader{};
  /// The `until` keyword of a delimited repetition
  Bytes until{};
  /// The integer or string literal that ends a sentinel list
  Node<Expr> sentinel{};
  /// The index name of `[n as i]`
  std::optional<Name> index{};
  /// The dimensions of a matrix
  Node<Expr> row_count{};
  Node<Expr> column_count{};
  /// The row boundary of a matrix, and its `strict` or `wrapped` keyword
  RowBoundary boundary = RowBoundary::Free;
  Bytes boundary_keyword{};
  /// The element of a repetition, the reader of a line or the cell reader
  /// of a matrix
  Node<Reader> element{};
  /// The quoted string of a pattern and its parts
  Bytes literal{};
  Seq<PatternPart> parts{};
  /// The words of a vocabulary
  Seq<Label> words{};
};

/// The kind of a part of a pattern
enum class PatternPartKind {
  Literal, ///< Text that must occur, decoded
  Blank,   ///< A run of spaces and tabs
  Capture, ///< `{name:reader}`
};

/// A part of a line pattern (spec/1.0/reading.md, patterns)
struct PatternPart {
  PatternPartKind kind{};
  /// The decoded text of a literal
  String text{};
  /// Whether a blank run may be empty, beside a literal colon
  bool optional = false;
  /// The name of a capture, `_` to discard it, and its scalar reader
  Name name{};
  Node<Reader> reader{};
};

/// The kind of a statement
enum class StmtKind {
  Read,           ///< `name: reader`, or `_: reader` to discard the result
  Compute,        ///< `name = expr`
  Let,            ///< `let name = expr`
  Type,           ///< `type Name = reader`
  Check,          ///< `check expr "message"`, or `check expr at path
                  ///< "message"`
  Expect,         ///< `expect "literal"`
  SkipBlankLines, ///< `skip blank lines`
  LineOf,         ///< `line of "*"`
  Line,           ///< `line { ... }` or `line "pattern"`, adding its fields
  Sections,       ///< `sections until ... { arms }`, adding the fields of
                  ///< its arms and terminator
};

/// How often the section of an arm may occur, as its modifier says
enum class ArmModifier {
  None,     ///< Once, or once per key of a keyed arm
  Optional, ///< `optional`: at most once
  Many,     ///< `many`: any number of times
};

/// An arm of a `sections` statement (spec/1.0/reading.md, sections)
struct Arm {
  /// The modifier and its keyword
  ArmModifier modifier = ArmModifier::None;
  Bytes modifier_range{};
  /// The field it declares, `_` to discard what it reads
  Name name{};
  /// The labels that start its header lines
  Seq<Label> labels{};
  /// Whether the payload follows the header line, after `after`
  bool after = false;
  /// The reader of the payload, of each key's payload for a keyed arm
  Node<Reader> reader{};
  /// The atom after `default`, if it has one, and its text with any
  /// parentheses around it
  Node<Expr> default_value{};
  Bytes default_range{};
  /// The `keyed` keyword of a keyed arm and the bounds of its keys
  Bytes keyed{};
  Node<Expr> lower{};
  Node<Expr> upper{};
};

/// A statement
struct Stmt {
  StmtKind kind{};
  /// The declared name of a read, computed field, local binding or named
  /// reader
  Name name{};
  /// The reader of a read or named reader, or the line of a line statement
  Node<Reader> reader{};
  /// The expression of a computed field, local binding or check
  Node<Expr> expr{};
  /// The path after `at` that a failed check locates, if it names one
  Node<Expr> at{};
  /// The keyword of a check, `skip blank lines` or `line of`
  Bytes keyword{};
  /// The message of a check
  String message{};
  /// The decoded literal of `expect` or `line of`, and its quoted string
  String text{};
  Bytes literal{};
  /// The `until` keyword of `sections`, its terminator line, absent for
  /// `until eof`, whether it skips other lines, and its arms
  Bytes until{};
  Node<Reader> terminator{};
  bool skip_other = false;
  Seq<Arm> arms{};
};

/// The settings that shape the input (spec/1.0/reading.md, cursor)
struct InputSettings {
  /// The prefixes of comment lines
  Seq<String> comments{};
  /// The prefix of a line that ends the logical input
  std::optional<String> stop{};
  /// The scalars that separate tokens besides space and tab, each as UTF-8
  Seq<String> separators{};
  /// Whether every line boundary skips blank lines
  bool ignore_blank_lines = false;
};

/// A parsed reader spec
struct SpecSyntax {
  /// The format name of the `format` setting
  std::optional<String> format;
  /// The other settings
  InputSettings input;
  /// The statements of the outermost block
  Seq<Node<Stmt>> body;
};

/// The deepest nesting of readers and expressions that a reader spec may
/// have; a deeper one is a resource stop
inline constexpr std::size_t max_nesting = 256;

/// Parse the reader spec `spec`, which is valid UTF-8 without NUL. Throws
/// Error for a source error and ResourceStop for too deep nesting.
SpecSyntax parse_spec(const Text &spec);

/// Parse the reader of a capture at `range` of `spec`, the text between the
/// colon and the closing brace inside a pattern string. Throws Error for a
/// source error.
Node<Reader> parse_capture_reader(const Text &spec, Bytes range);

} // namespace iris::detail
