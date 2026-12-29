#pragma once

#include "diagnostics.hpp"
#include "memory.hpp"

#include <cstddef>
#include <cstdint>
#include <optional>
#include <span>
#include <string_view>

namespace iris::detail {

/*
 * The syntax tree of an Iris 1.0 reader spec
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
  Floor,   ///< The greatest int not above a float
  Ceil,    ///< The least int not below a float
  Round,   ///< The nearest int to a float, halves away from zero
};

/// The kind of an expression
enum class ExprKind {
  Int,        ///< An integer literal
  BigInt,     ///< A bigint literal `7n`, its text canonical
  Float,      ///< A float literal
  String,     ///< A string literal
  Bool,       ///< `true` or `false`
  Path,       ///< A name followed by fields and subscripts, such as `xs[0].y`
  Negate,     ///< `-e` on anything but a number literal
  Not,        ///< `!e` on a boolean
  Arithmetic, ///< An arithmetic operation on two numbers of one type
  Compare,    ///< A comparison of two scalars of one type
  Logical,    ///< `&&` or `||` on two booleans
  Call,       ///< A function applied to one argument, or a quantifier
              ///< `all(x in a [where p]: q)` or sum `sum(x in a: e)` over
              ///< its binder
  TagTest,    ///< `v is tag`: whether a variant has the arm `tag`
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
  /// The value of a float literal
  double number = 0.0;
  /// The decoded text of a string literal, or the canonical decimal text
  /// of a bigint literal, sign included
  String text{};
  /// The value of a boolean literal
  bool truth = false;
  /// The first name of a path and the steps after it, or the tag of a tag
  /// test
  Name head{};
  Seq<PathStep> steps{};
  /// The operator of an operation
  Comparison comparison = Comparison::Equal;
  Arithmetic arithmetic = Arithmetic::Add;
  Logical logical = Logical::And;
  /// The function of a call
  Function function = Function::Size;
  /// Whether the parser deferred an error at the name of this call, which
  /// then has no meaning
  bool rejected = false;
  /// The operator of an operation, the function name of a call or the `is`
  /// of a tag test
  Bytes op{};
  /// The operands of an operation, or the operand of a negation or tag test
  /// or the argument of a call in `left`; the array of a quantifier or sum
  /// over a binder in `left` and its condition or term in `right`
  Node<Expr> left{};
  Node<Expr> right{};
  /// The binder of a quantifier or sum and its `where` filter, if it has
  /// one
  std::optional<Name> binder{};
  Node<Expr> filter{};
  /// The levels of the expression: 1 for a literal or a bare name, and one
  /// more than its highest operand, argument or subscript otherwise, where
  /// a pair of parentheses and each step of a path are a level too
  std::size_t height = 1;
};

struct Stmt;
struct PatternPart;
struct Branch;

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
  Int,         ///< `int`, or a numeric range such as `0..<m`, whose bounds
               ///< decide whether it reads ints, bigints or floats
  BigInt,      ///< `bigint`
  Float,       ///< `float`
  Decimal,     ///< `decimal places p`, with an optional bound
  Layouts,     ///< `layouts { "W" => order, ... }`: a word of the table
  Conditional, ///< `if c then R else R`
  Keyed,       ///< `keyed n by key from base line { ... }`: rows placed by
               ///< their key
  Word,        ///< `word`
  Rest,        ///< `rest`
  Raw,         ///< `raw`
  Named,       ///< A reader named by `type`
  Block,       ///< `{ ... }`
  Repeat,      ///< `[...] element`
  Line,        ///< `line element`
  Pattern,     ///< `line "pattern"`, a record of the captures
  Matrix,      ///< `matrix[r, c] element`, with a row boundary or a layout
  Vocabulary,  ///< `one of "a" | "b"`: one of the listed words, as a string
               ///< or, with `as indices from INT`, as its position
  Chars,       ///< `chars ["alphabet" [as indices from INT]]`: the rest of a
               ///< bounded line, one Unicode scalar value per element
  Choice,      ///< `choice { "p" => tag { ... } ... }`: the arm of a variant
               ///< whose pattern first matches the next token or line
};

/// Which triangle of a square matrix a packed layout reads
enum class Triangle { Lower, Upper };

/// The order in which a layout reads the cells of a matrix
/// (spec/1.0/reading.md, keyed rows and matrices)
struct CellOrder {
  /// Whether it reads every cell in row order; the rest is then unused
  bool full = true;
  /// The triangle a packed layout reads, whether it reads the diagonal,
  /// and whether it visits the cells column by column
  Triangle triangle = Triangle::Lower;
  bool diagonal = false;
  bool by_columns = false;

  friend bool operator==(const CellOrder &, const CellOrder &) = default;
};

/// An entry `"W" => order` of a `layouts` reader
struct LayoutEntry {
  /// The decoded word and its quoted string
  String word{};
  Bytes range{};
  CellOrder order{};

  friend bool operator==(const LayoutEntry &a, const LayoutEntry &b) {
    return (a.word == b.word) && (a.order == b.order);
  }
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
  /// or pattern, a matrix from `matrix` to its closing bracket, or the
  /// whole of a decimal, layouts, conditional or keyed reader
  Bytes range{};
  /// The whole reader, from its first token to its last
  Bytes extent{};
  /// The `if` of a conditional, the `keyed` of keyed rows or the `choice`
  /// of a choice
  Bytes keyword{};
  /// The bounds of a numeric range or of a decimal, each absent when open
  Node<Expr> lower{};
  Node<Expr> upper{};
  /// Whether the bounds exclude their values: only a decimal's `> e`
  /// excludes the lower one
  bool lower_exclusive = false;
  bool exclusive = false;
  /// The places of a decimal, the integer token
  Bytes places{};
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
  /// The integer, bigint or string literal that ends a sentinel list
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
  /// The quoted string of a pattern and its parts, or the alphabet string
  /// of `chars`, if it has one
  Bytes literal{};
  Seq<PatternPart> parts;
  /// The words of a vocabulary, or the symbols of the alphabet of `chars`,
  /// each with its spelling in the alphabet string
  Seq<Label> words{};
  /// The `as` keyword of `as indices from INT`
  Bytes index_keyword{};
  /// The base of `as indices from INT` of a vocabulary or alphabet, and its
  /// integer
  std::optional<std::int64_t> index_base{};
  Bytes index_range{};
  /// The entries of a `layouts` reader
  Seq<LayoutEntry> layouts{};
  /// The path after `layout` that names the cell order of a matrix, and
  /// the keyword
  Node<Expr> layout{};
  Bytes layout_keyword{};
  /// The condition of a conditional, which reads `element` when it holds
  /// and `otherwise` when it fails
  Node<Expr> condition{};
  Node<Reader> otherwise{};
  /// The key field name of keyed rows, the base its keys count from with
  /// its token, and the `line` keyword; `count` is the number of rows and
  /// `element` the block of a row
  Name key{};
  std::int64_t base = 0;
  Bytes base_range{};
  Bytes line_keyword{};
  /// The branches of a choice, in source order
  Seq<Branch> branches;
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

/// A branch of a choice (spec/1.0/reading.md, alternatives): a pattern that
/// selects it, or the fallback `otherwise`, and the arm it reads
struct Branch {
  /// The `line` keyword of a whole-line pattern, absent for a token
  /// pattern
  std::optional<Bytes> line{};
  /// The `otherwise` keyword of the fallback, which has no pattern
  std::optional<Bytes> fallback{};
  /// The quoted string of the pattern and its parts
  Bytes literal{};
  Seq<PatternPart> parts;
  /// The tag of the arm
  Name tag{};
  /// The statements of the arm's block
  Seq<Node<Stmt>> body{};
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
  Param,          ///< `param name: reader`, or `param name: reader = expr`
  LineOf,         ///< `line of "*"`
  Line,           ///< `line { ... }` or `line "pattern"`, adding its fields
  Sections,       ///< `sections until ... { arms }`, adding the fields of
                  ///< its arms and terminator
};

/// How often the section of an arm may occur, as its modifier says
enum class ArmModifier {
  None,         ///< Once, or once per key of a keyed arm
  Optional,     ///< `optional`: at most once
  Many,         ///< `many`: any number of times
  RequiredWhen, ///< `required when c`: at most once, and once when c holds
                ///< as the sections close
};

/// An arm of a `sections` statement (spec/1.0/reading.md, sections)
struct Arm {
  /// The modifier and its keyword, and the condition of `required when`
  ArmModifier modifier = ArmModifier::None;
  Bytes modifier_range{};
  Node<Expr> condition{};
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
  /// The declared name of a read, computed field, local binding, named
  /// reader or parameter
  Name name{};
  /// The reader of a read, named reader or parameter, or the line of a
  /// line statement
  Node<Reader> reader{};
  /// The expression of a computed field, local binding or check, or the
  /// default of a parameter
  Node<Expr> expr{};
  /// The path after `at` that a failed check locates, if it names one
  Node<Expr> at{};
  /// The keyword of a check, `skip blank lines`, `line of` or `param`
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

/// The `instances [COUNT] [key PATH] { ... }` statement that ends a reader
/// spec (spec/1.0/reading.md, whole files and instances)
struct InstanceBlock {
  /// The `instances` keyword
  Bytes keyword{};
  /// The count, absent when the instances go on while input remains
  Node<Expr> count{};
  /// The path after `key`, if it has one
  Node<Expr> key{};
  /// The statements read once for each instance
  Seq<Node<Stmt>> body{};
  /// The start of the brace that closes the body
  std::size_t close = 0;
};

/// A parsed reader spec
struct SpecSyntax {
  /// The format name of the `format` setting
  std::optional<String> format;
  /// The other settings
  InputSettings input;
  /// The statements of the outermost block, which the instances follow
  Seq<Node<Stmt>> body;
  /// The instances, if the reader spec reads them
  std::optional<InstanceBlock> instances;
  /// The first number, pattern, name, type or placement error that parsing
  /// found, which preparation reports unless it finds one before it
  std::optional<Error> deferred;
};

/**
 * The most levels that a reader or an expression may have around it; one
 * more is a resource stop (spec/1.0/errors.md, resource and I/O stops)
 *
 * The Rust reader has the same maximum and counts the same levels, so that
 * both accept the same reader specs. Each of these is a level around what it
 * contains:
 *
 * - a reader of any form, a named reader included, which is a level around
 *   its definition
 * - a branch of a choice and an arm of `sections`
 * - the block of a `line` statement, of `keyed` rows and of `instances`
 * - in an expression, a pair of parentheses, an operator, a tag test, a call,
 *   a quantifier or sum, a field access and a subscript
 *
 * A chain of binary operators is a level for each operator, as its tree is
 * that deep. Parsing counts the levels as written, and preparation counts
 * them again with named readers expanded. Every pass over the syntax tree or
 * the plan therefore recurses a bounded depth, which fits a stack of 512 KiB
 * (cpp/README.md, Limits).
 */
inline constexpr std::size_t max_nesting = 256;

/// Stop with a ResourceStop for too deep nesting
[[noreturn]] void stop_nesting();

/// Stop if an expression of height `height`, or else a leaf, may not stand
/// inside `depth` levels
inline void bound_nesting(std::size_t depth, std::size_t height = 1) {
  if (depth + height > max_nesting + 1)
    stop_nesting();
}

/// Counts one more level of the nesting `depth` while it exists, and stops
/// when what is that level may not stand inside `depth` levels
class Depth {
public:
  explicit Depth(std::size_t &depth) : depth_(depth) {
    bound_nesting(depth_);
    depth_++;
  }
  ~Depth() { depth_--; }
  Depth(const Depth &) = delete;
  Depth &operator=(const Depth &) = delete;
  Depth(Depth &&) = delete;
  Depth &operator=(Depth &&) = delete;

private:
  std::size_t &depth_;
};

/**
 * Parse the reader spec `spec`, which is valid UTF-8
 *
 * Throws ResourceStop for too deep nesting, and else Error for the first
 * syntax error. The first number, pattern, name, type or placement error is
 * kept in SpecSyntax::deferred, as such errors come after every syntax
 * error and in source order among those of preparation
 * (spec/1.0/errors.md).
 */
SpecSyntax parse_spec(const Text &spec);

/// Parse the reader of a capture at `range` of `spec`, the text between the
/// colon and the closing brace inside a pattern string, at the nesting
/// `depth` of the pattern. Throws Error for a source error, except that of a
/// number that no value represents, which is the first in `number` if that
/// is empty.
Node<Reader> parse_capture_reader(const Text &spec, Bytes range,
                                  std::size_t depth,
                                  std::optional<Error> &number);

/// Parse the reader of a capture whose source contains an escape: `decoded`
/// is its decoded text, and `offsets` gives the reader-spec offset of each
/// decoded byte and of its end, so that every range refers to `spec`.
/// The errors are those of the other overload.
Node<Reader> parse_capture_reader(const Text &spec, std::string_view decoded,
                                  std::span<const std::size_t> offsets,
                                  std::size_t depth,
                                  std::optional<Error> &number);

} // namespace iris::detail
