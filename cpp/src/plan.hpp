#pragma once

#include "diagnostics.hpp"
#include "memory.hpp"
#include "syntax.hpp"

#include <iris/data.hpp>
#include <iris/library.hpp>

#include <cstddef>
#include <cstdint>
#include <limits>
#include <memory>
#include <optional>
#include <span>

namespace iris::detail {

/// The index of no node
inline constexpr std::size_t no_node = std::numeric_limits<std::size_t>::max();

/// A node of a schema. Every node is also the column that holds its values
/// in the data (see Columns).
///
/// The result of a discarded read `_: R` has nodes too, so that the paths of
/// its values can be found, but its record does not list it: its `parent`
/// is set, and it is not among the `children` of the parent. So do the
/// payloads of a keyed arm before they move to their keys.
///
/// A node whose values may be absent, an optional value in
/// spec/1.0/values.md, has `may_be_absent`, and its column keeps whether
/// each value is present. Its schema in the data is optional until a check
/// establishes that the values are present: `optional` is the schema the
/// data shows, which a check can clear (spec/1.0/values.md, what a
/// successful check establishes).
struct SchemaNode {
  Kind kind{};
  /// The places of an int read by a decimal reader, which the canonical
  /// schema shows; a computed int has none
  std::optional<int> places{};
  /// Whether a value may be absent, as declared
  bool may_be_absent = false;
  /// Whether the schema of the data shows the values as optional
  bool optional = false;
  /// The record, array or matrix that holds this node, or no_node for the
  /// root
  std::size_t parent = no_node;
  /// The field names of a record
  Seq<String> names{};
  /// The fields of a record, the element of an array or the cells of a
  /// matrix
  Seq<std::size_t> children{};
};

/// The schema of a reader spec: its nodes in the order the reader writes
/// them, the root record first
struct SchemaTable {
  Seq<SchemaNode> nodes;
};

struct PlanExpr;

/// The kind of a step of a resolved path
enum class PathStepKind {
  Field,     ///< Select field `field` of a record, of the records of an
             ///< array or of a present optional record
  Subscript, ///< Select the element of an array that `subscript` gives
};

/// A step of a resolved path
struct PlanPathStep {
  PathStepKind kind{};
  std::size_t field = 0;
  /// The subscript and its brackets, which a bad index reports
  Node<PlanExpr> subscript{};
  Bytes range{};
  /// The path before a subscript, which must be present
  Bytes base{};
};

/// A layer of a value around its elements or its present value
enum class Layer {
  Array,    ///< An array of values
  Optional, ///< A value that may be absent
};

/// The kind of a prepared expression
enum class PlanExprKind {
  Int,        ///< An integer known at preparation
  Float,      ///< A float literal
  String,     ///< A string literal
  Bool,       ///< A boolean literal
  Path,       ///< A binding followed by steps through records and arrays
  Negate,     ///< Negation of a number
  Not,        ///< Negation of a boolean
  Arithmetic, ///< Checked arithmetic on two integers, or binary64
              ///< arithmetic on two floats
  Compare,    ///< A comparison of two scalars of one type
  Logical,    ///< `&&` or `||`, which evaluates its right operand only when
              ///< the left one does not decide
  Length,     ///< The number of Unicode scalar values of a string
  Aggregate,  ///< A function of the elements of one array level: `size`,
              ///< `sum`, `min`, `max` or `distinct`
  Present,    ///< Whether a value is present
  Flatten,    ///< The present elements of an array of optional values, or
              ///< the elements of an array of arrays
  Quantifier, ///< `all` or `any` over the elements of an array, each bound
              ///< in a scope of its own
  Round,      ///< `floor`, `ceil` or `round` of a float, an int
};

/// The type of the operands of a negation, an arithmetic operation, a
/// comparison or an aggregate
enum class Operand { Int, Float, String, Bool };

/// A prepared expression
struct PlanExpr {
  PlanExprKind kind{};
  Bytes range{};
  /// The value of an integer
  std::int64_t value = 0;
  /// The value of a float literal
  double number = 0.0;
  /// The type of the operands, or of the elements of an aggregate
  Operand operand = Operand::Int;
  /// The text of a string literal
  String text{};
  /// The value of a boolean literal
  bool truth = false;
  /// The scope level and slot of the binding a path starts from, or the
  /// scope level of the binder of a quantifier
  std::size_t level = 0;
  std::size_t slot = 0;
  /// The steps of a path
  Seq<PlanPathStep> steps{};
  /// The operator of an operation
  Comparison comparison = Comparison::Equal;
  Arithmetic arithmetic = Arithmetic::Add;
  Logical logical = Logical::And;
  /// The function of an aggregate, quantifier or rounding
  Function function = Function::Sum;
  /// The layer that a flatten removes from the elements of its array
  Layer layer = Layer::Array;
  /// The operator, or the function name of a call
  Bytes op{};
  /// The operands of an operation, or the operand of a negation, the
  /// string of a length or the argument of a function in `left`; the array
  /// of a quantifier in `left` and its condition in `right`
  Node<PlanExpr> left{};
  Node<PlanExpr> right{};
  /// The `where` filter of a quantifier, if it has one
  Node<PlanExpr> filter{};
};

struct PlanStmt;
struct PlanPatternPart;

/// The kind of a prepared reader. A named reader is prepared as its
/// definition, once for each use.
enum class PlanReaderKind {
  Scalar,      ///< One token, or a part of a bounded line
  Block,       ///< A record of statements
  Repeat,      ///< An array
  Line,        ///< A reader bounded to one line
  Pattern,     ///< A record of the captures of a line pattern
  Matrix,      ///< Rows of numeric cells within a row boundary, or a triangle
               ///< of them in a packed layout
  Conditional, ///< One of two readers of one schema, which write the same
               ///< columns, as a condition decides
  Keyed,       ///< Lines of records placed by their keys
};

/// What a scalar reader reads and how it converts it
enum class ScalarKind {
  Int,        ///< A token, converted to an integer
  Float,      ///< A token, converted to the nearest binary64 number
  Decimal,    ///< A token with a fraction, scaled exactly to an integer
  Layouts,    ///< A token that must be a word of the layouts, as a string
  Word,       ///< A token, as a string
  Rest,       ///< The rest of a bounded line, without its outer blanks
  Raw,        ///< The rest of a bounded line as it is
  Vocabulary, ///< A token that must be one of the words, as a string
};

/// Where an element of an open repetition starts reading, which decides
/// whether there is a next one (spec/1.0/reading.md, repetition)
enum class StartMode {
  Token, ///< At the next token
  Line,  ///< At the next line boundary
};

/// A prepared reader. A reader that writes values writes them to the column
/// of its node; the reader of a count writes none.
struct PlanReader {
  PlanReaderKind kind{};
  /// The span that errors of the reader report
  Bytes range{};
  /// What a scalar reader reads
  ScalarKind scalar = ScalarKind::Int;
  /// The bounds of a numeric reader, absent when open, and whether each
  /// excludes its value. The bounds of a decimal bound its scaled integer.
  Node<PlanExpr> lower{};
  Node<PlanExpr> upper{};
  bool lower_exclusive = false;
  bool exclusive = false;
  /// The places of a decimal
  int places = 0;
  /// The `subtract` keyword of an integer reader, and the amount
  Bytes subtract{};
  Node<PlanExpr> adjustment{};
  /// The statements of a block
  Seq<Node<PlanStmt>> body{};
  /// How a repetition counts its elements
  RepeatForm form = RepeatForm::Count;
  /// The evaluated count of a repetition, or the reader of its count
  Node<PlanExpr> count{};
  Node<PlanReader> count_reader{};
  /// The brackets `[]` of an open repetition, or the `until` keyword of a
  /// delimited one
  Bytes delimiter{};
  /// The integer or string literal that ends a sentinel list
  Node<PlanExpr> sentinel{};
  /// Whether each element binds its index in a scope of its own
  bool indexed = false;
  /// Where an element of an open repetition starts, and the keyword of the
  /// line it starts there
  StartMode start = StartMode::Token;
  Bytes start_keyword{};
  /// The dimensions of a matrix, its row boundary and the keyword of the
  /// boundary
  Node<PlanExpr> row_count{};
  Node<PlanExpr> column_count{};
  RowBoundary boundary = RowBoundary::Free;
  Bytes boundary_keyword{};
  /// The element of a repetition, the reader of a line or the cell reader
  /// of a matrix
  Node<PlanReader> element{};
  /// The quoted string and the parts of a pattern
  Bytes literal{};
  Seq<PlanPatternPart> parts{};
  /// The words of a vocabulary
  Seq<String> words{};
  /// The words of a layouts reader, or the layouts that the selector of a
  /// matrix chooses from
  Seq<LayoutEntry> layouts{};
  /// The value that names the cell order of a matrix, and the `layout`
  /// keyword
  Node<PlanExpr> layout{};
  Bytes layout_keyword{};
  /// The condition of a conditional, whose reader is `element` when it
  /// holds and `otherwise` when it fails
  Node<PlanExpr> condition{};
  Node<PlanReader> otherwise{};
  /// The `keyed` keyword of keyed rows and the key of their first row;
  /// `count` is the number of rows, `element` the block of a row, which
  /// writes a record column of its own, and `start_keyword` the `line`
  Bytes keyword{};
  std::int64_t base = 0;
  /// The column the reader writes, or no_node for a count
  std::size_t column = no_node;
};

/// A part of a prepared pattern
struct PlanPatternPart {
  PatternPartKind kind{};
  /// The text of a literal
  String text{};
  /// Whether a blank run may be empty
  bool optional = false;
  /// The scalar reader of a capture, and its field name, which is empty
  /// for a discarded capture
  Node<PlanReader> reader{};
  String name{};
};

/// The kind of a prepared statement
enum class PlanStmtKind {
  Read,           ///< Read a field, or discard what a reader reads
  Compute,        ///< Compute a field
  Let,            ///< Bind a local value
  Check,          ///< Check a condition
  Expect,         ///< Consume one token equal to a literal
  SkipBlankLines, ///< Consume the blank lines at a line boundary
  LineOf,         ///< Consume a line of copies of one scalar
  LineBlock,      ///< Read a block bounded to one line into the record
  LinePattern,    ///< Match a line pattern into the record
  Sections,       ///< Read sections into the record
};

struct PlanSections;

/// A prepared statement
struct PlanStmt {
  PlanStmtKind kind{};
  /// The name of a field or binding, for error paths; empty for a discarded
  /// read
  String name{};
  /// The reader of a read, or the pattern of a line pattern
  Node<PlanReader> reader{};
  /// The expression of a computed field, binding or check
  Node<PlanExpr> expr{};
  /// The path whose value a failed check locates, if the check names one
  Node<PlanExpr> at{};
  /// The keyword of a check, `skip blank lines` or a line statement
  Bytes keyword{};
  /// The message of a check
  String message{};
  /// The literal of `expect`, or the scalar of `line of`, and its quoted
  /// string
  String text{};
  Bytes literal{};
  /// The statements of a line block, which write the fields of the
  /// enclosing record
  Seq<Node<PlanStmt>> body{};
  /// The slots that the fields of a line block or pattern have in its own
  /// scope, in order, which the enclosing scope binds after it
  Seq<std::size_t> exports{};
  /// The column of a computed field
  std::size_t column = no_node;
  /// The arms and terminator of `sections`
  Node<PlanSections> sections{};
};

/// How often the section of an arm occurs (spec/1.0/reading.md, sections)
enum class Occurrence {
  Required,     ///< Exactly once
  Default,      ///< At most once, with a default value otherwise
  Optional,     ///< At most once, its value absent otherwise
  Many,         ///< Any number of times, into an array
  Keyed,        ///< At most once for each key in a range, into an array whose
                ///< element for a missing key is the default or absent
  RequiredWhen, ///< At most once, its value absent otherwise, and once when
                ///< a condition holds as the sections close
};

/// A label of an arm, with its runs of blanks normalized
struct PlanLabel {
  String text{};
  /// The quoted string
  Bytes range{};
};

/// The literal of `default`: an integer or a string
struct DefaultValue {
  bool integer = false;
  std::int64_t value = 0;
  String text{};
  Bytes range{};
};

/// A prepared arm of `sections`
struct PlanArm {
  Occurrence occurrence{};
  /// The field name, or empty when the arm discards what it reads
  String name{};
  /// The column of the field: the column of the reader, or of the array
  /// of a many or keyed arm
  std::size_t column = no_node;
  Seq<PlanLabel> labels{};
  /// Whether the payload follows the header line
  bool after = false;
  /// The reader of the payload. The payloads of a keyed arm go to columns
  /// of their own, which move to the keyed array when the sections close.
  Node<PlanReader> reader{};
  std::optional<DefaultValue> default_value{};
  /// The `keyed` keyword and the bounds of the keys of a keyed arm
  Bytes keyed{};
  Node<PlanExpr> lower{};
  Node<PlanExpr> upper{};
  /// The condition of a `required when` arm
  Node<PlanExpr> condition{};
  /// The earlier arms whose values this arm uses, which must occur or
  /// settle before its header
  Seq<std::size_t> prerequisites{};
};

/// How a line commits to the terminator of `sections`
enum class Commit {
  Word,    ///< Its first token, up to a colon, is the word
  Integer, ///< Its first token is an integer
};

/// A prepared `sections` statement
struct PlanSections {
  /// The `sections` keyword
  Bytes keyword{};
  /// The terminator line, its `until` keyword, and how a line commits to
  /// it; no pattern for `until eof`
  Node<PlanReader> terminator{};
  Bytes until{};
  Commit commit = Commit::Word;
  String commit_word{};
  bool skip_other = false;
  Seq<PlanArm> arms{};
};

/// A prepared reader spec: what reading executes, and the schema of what it
/// writes
struct Plan {
  /// The format name
  std::optional<String> format;
  /// The settings that shape the input
  InputSettings input;
  /// The schema, which the data read with this plan share
  std::shared_ptr<const SchemaTable> schema;
  /// The outermost block, which writes the root record
  Node<PlanReader> root;
  /// For each column, whether reading keeps the input location of each of
  /// its values, which a failed check can select
  Seq<bool> kept;
  /// The number of statements, readers and expressions
  std::size_t size = 0;
};

/// Prepare the parsed reader spec `syntax` of `spec` with the host
/// libraries `libraries`. Throws Error for every source error.
Plan prepare(const SpecSyntax &syntax, std::span<const Library> libraries,
             const Text &spec);

} // namespace iris::detail
