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
/// is set, and it is not among the `children` of the parent.
struct SchemaNode {
  Kind kind{};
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
  Field,     ///< Select field `field` of the selected records
  Cross,     ///< Enter the elements of the selected arrays
  Subscript, ///< Select the element of a single array that `subscript` gives
};

/// A step of a resolved path
struct PlanPathStep {
  PathStepKind kind{};
  std::size_t field = 0;
  /// The subscript and its brackets, which a bad index reports
  Node<PlanExpr> subscript{};
  Bytes range{};
};

/// The kind of a prepared expression
enum class PlanExprKind {
  Int,        ///< An integer known at preparation
  String,     ///< A string literal
  Path,       ///< A binding followed by steps through records and arrays
  Negate,     ///< Negation of an integer
  Arithmetic, ///< Checked arithmetic on two integers
  Compare,    ///< A comparison of two integers
  Logical,    ///< `&&` or `||`, which evaluates its right operand only when
              ///< the left one does not decide
  Length,     ///< The number of Unicode scalar values of a string
  Aggregate,  ///< A function of the elements of one array level: `size`,
              ///< `sum`, `min`, `max` or `distinct`
};

/// A prepared expression
struct PlanExpr {
  PlanExprKind kind{};
  Bytes range{};
  /// The value of an integer
  std::int64_t value = 0;
  /// The text of a string literal
  String text{};
  /// The scope level and slot of the binding a path starts from
  std::size_t level = 0;
  std::size_t slot = 0;
  /// The steps of a path
  Seq<PlanPathStep> steps{};
  /// The scalar column that a path ends at, or the column of the elements
  /// of an aggregate, or no_node
  std::size_t column = no_node;
  /// The operator of an operation
  Comparison comparison = Comparison::Equal;
  Arithmetic arithmetic = Arithmetic::Add;
  Logical logical = Logical::And;
  /// The function of an aggregate
  Function function = Function::Sum;
  /// The operator, or the function name of a call
  Bytes op{};
  /// The operands of an operation, or the operand of a negation, the
  /// string of a length or the path of an aggregate in `left`
  Node<PlanExpr> left{};
  Node<PlanExpr> right{};
};

struct PlanStmt;
struct PlanPatternPart;

/// The kind of a prepared reader. A named reader is prepared as its
/// definition, once for each use.
enum class PlanReaderKind {
  Scalar,  ///< One token, or a part of a bounded line
  Block,   ///< A record of statements
  Repeat,  ///< An array
  Line,    ///< A reader bounded to one line
  Pattern, ///< A record of the captures of a line pattern
  Matrix,  ///< Rows of int cells within a row boundary
};

/// What a scalar reader reads and how it converts it
enum class ScalarKind {
  Int,  ///< A token, converted to an integer
  Word, ///< A token, as a string
  Rest, ///< The rest of a bounded line, without its outer blanks
  Raw,  ///< The rest of a bounded line as it is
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
  /// The bounds of an integer reader, absent when open
  Node<PlanExpr> lower{};
  Node<PlanExpr> upper{};
  bool exclusive = false;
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
};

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
