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
struct SchemaNode {
  Kind kind{};
  /// The record or array that holds this node, or no_node for the root
  std::size_t parent = no_node;
  /// The field names of a record
  Seq<String> names{};
  /// The fields of a record, or the element of an array
  Seq<std::size_t> children{};
};

/// The schema of a reader spec: its nodes in the order the reader writes
/// them, the root record first
struct SchemaTable {
  Seq<SchemaNode> nodes;
};

/// A step of a resolved path
struct PathStep {
  /// Whether the step enters the elements of an array; otherwise it selects
  /// field `field` of a record
  bool cross = false;
  std::size_t field = 0;
};

/// The kind of a prepared expression
enum class PlanExprKind {
  Literal,  ///< An integer known at preparation
  Path,     ///< A binding followed by steps through records and arrays
  Compare,  ///< A comparison of two integers
  Distinct, ///< `distinct` over a projection of integers
};

/// A prepared expression
struct PlanExpr {
  PlanExprKind kind{};
  Bytes range{};
  /// The value of a literal
  std::int64_t value = 0;
  /// The scope level and slot of the binding a path starts from
  std::size_t level = 0;
  std::size_t slot = 0;
  /// The steps of a path
  Seq<PathStep> steps{};
  /// The column a path ends at, if it ends at a scalar
  std::size_t column = no_node;
  /// The operator of a comparison
  Comparison comparison = Comparison::Equal;
  /// The operator of a comparison or the name of a function
  Bytes op{};
  /// The operands of a comparison, or the argument of a call in `left`
  Node<PlanExpr> left{};
  Node<PlanExpr> right{};
};

struct PlanStmt;

/// A prepared reader, which writes its values to the column of its node
struct PlanReader {
  ReaderKind kind{};
  /// The span that errors of the reader report
  Bytes range{};
  /// The bounds of an integer reader, absent when open
  Node<PlanExpr> lower{};
  Node<PlanExpr> upper{};
  bool exclusive = false;
  /// The statements of a block, and the number of bindings they make
  Seq<Node<PlanStmt>> body{};
  std::size_t slots = 0;
  /// The count of a repetition
  Node<PlanExpr> count{};
  /// The element of a repetition or the reader of a line
  Node<PlanReader> element{};
  /// The column the reader writes
  std::size_t column = 0;
};

/// A prepared statement
struct PlanStmt {
  StmtKind kind{};
  /// The name of a field or binding, for error paths
  String name{};
  /// The reader of a read
  Node<PlanReader> reader{};
  /// The expression of a computed field, binding or check
  Node<PlanExpr> expr{};
  /// The `check` keyword
  Bytes keyword{};
  /// The message of a check
  String message{};
  /// The column of a computed field
  std::size_t column = no_node;
};

/// A prepared reader spec: what reading executes, and the schema of what it
/// writes
struct Plan {
  /// The format name
  std::optional<String> format;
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
