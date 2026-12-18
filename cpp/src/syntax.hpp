#pragma once

#include "diagnostics.hpp"
#include "memory.hpp"

#include <cstddef>
#include <cstdint>
#include <optional>

namespace iris::detail {

/*
 * The syntax tree of the reader specs this reader implements: the opening
 * job shop subset of Iris 1.0. The parser rejects every other valid form
 * with an error that names the task that owns it.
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

/// The kind of an expression
enum class ExprKind {
  Int,      ///< An integer literal
  Path,     ///< A name followed by field names, such as `steps.machine`
  Compare,  ///< A comparison of two integers
  Distinct, ///< `distinct(xs)`
};

/// An expression
struct Expr {
  ExprKind kind{};
  /// The whole expression, a sign of a literal included
  Bytes range{};
  /// The value of an integer literal
  std::int64_t value = 0;
  /// The components of a path
  Seq<Name> path{};
  /// The operator of a comparison
  Comparison comparison = Comparison::Equal;
  /// The operator of a comparison, or the function name of a call
  Bytes op{};
  /// The operands of a comparison, or the argument of a call in `left`
  Node<Expr> left{};
  Node<Expr> right{};
};

struct Stmt;

/// The kind of a reader
enum class ReaderKind {
  Int,    ///< `int`, or an integer range such as `0..<m`
  Block,  ///< `{ ... }`
  Repeat, ///< `[count] element`
  Line,   ///< `line element`
};

/// A reader
struct Reader {
  ReaderKind kind{};
  /// The scalar reader's span, the braces of a block, the brackets of a
  /// repetition, or the `line` keyword
  Bytes range{};
  /// The bounds of a range, each absent when open
  Node<Expr> lower{};
  Node<Expr> upper{};
  /// Whether the range excludes its upper bound
  bool exclusive = false;
  /// The statements of a block
  Seq<Node<Stmt>> body{};
  /// The count of a repetition
  Node<Expr> count{};
  /// The element of a repetition or the reader of a line
  Node<Reader> element{};
};

/// The kind of a statement
enum class StmtKind {
  Read,    ///< `name: reader`
  Compute, ///< `name = expr`
  Let,     ///< `let name = expr`
  Check,   ///< `check expr "message"`
};

/// A statement
struct Stmt {
  StmtKind kind{};
  /// The declared name of a read, computed field or local binding
  Name name{};
  /// The reader of a read
  Node<Reader> reader{};
  /// The expression of a computed field, local binding or check
  Node<Expr> expr{};
  /// The `check` keyword
  Bytes keyword{};
  /// The message of a check
  String message{};
};

/// A parsed reader spec
struct SpecSyntax {
  /// The format name of the `format` setting
  std::optional<String> format;
  /// The statements of the outermost block
  Seq<Node<Stmt>> body;
};

/// The deepest nesting of readers and expressions that a reader spec may
/// have; a deeper one is a resource stop
inline constexpr std::size_t max_nesting = 256;

/// Parse the reader spec `spec`, which is valid UTF-8 without NUL. Throws
/// Error for a source error and ResourceStop for too deep nesting.
SpecSyntax parse_spec(const Text &spec);

} // namespace iris::detail
