#pragma once

#include "diagnostics.hpp"
#include "memory.hpp"
#include "plan.hpp"
#include "syntax.hpp"

#include <iris/library.hpp>

#include <cstddef>
#include <limits>
#include <optional>
#include <span>
#include <string_view>

namespace iris::detail {

/*
 * The preparation of a reader spec: name resolution, typing and the
 * context checks of spec/1.0/reading.md, before any input is read. The
 * statements and readers are in prepare.cpp, the expressions in
 * prepare_expressions.cpp.
 */

/// Whether a reader is inside a bounded line. A named reader is checked
/// where it is defined without knowing where it will be used.
enum class LineContext { Unbounded, Bounded, Unknown };

/// The type of an expression or binding
struct Type {
  /// Whether it is a boolean
  bool boolean = false;
  /// Whether it is a string that is no field, such as a literal
  bool string = false;
  /// The schema node of a path, or no_node for a scalar that is no field
  std::size_t node = no_node;
  /// The number of arrays a path crosses
  std::size_t rank = 0;
};

/// A prepared expression and its type
struct Typed {
  Node<PlanExpr> expr{};
  Type type{};
};

/// A name bound in a scope: a value in a slot, or a named reader
struct Entry {
  std::string_view name;
  /// The definition of a named reader
  std::optional<std::size_t> definition{};
  /// The type and slot of a value
  Type type{};
  std::size_t slot = 0;
};

/// The names of one scope level, which has a frame of values when reading
struct Scope {
  Seq<Entry> entries;
  /// The number of values bound
  std::size_t values = 0;
  /// The number of entries a lookup sees: all but while a named reader
  /// defined before some of them expands
  std::size_t visible = std::numeric_limits<std::size_t>::max();
};

/// A named reader and the entries of each scope it sees
struct Definition {
  const Reader *reader = nullptr;
  Seq<std::size_t> snapshot{};
};

/// Where the statements of a scope write their fields
struct Target {
  /// The record whose fields they declare
  std::size_t record = 0;
  /// The level of the scope that a line block or pattern adds its fields
  /// to, besides its own
  std::optional<std::size_t> enclosing{};
};

/// A library namespace as the reader spec sees it
struct Namespace {
  std::string_view name;
  std::span<const Library::Constant> constants;
};

/// Prepares one reader spec
class Preparer {
public:
  Preparer(std::span<const Library> libraries, const Text &spec);

  Plan plan(const SpecSyntax &syntax);

private:
  [[noreturn]] void fail(ErrorCode code, std::string_view message,
                         Bytes range) const;

  // Libraries
  void check_libraries(std::span<const Library> libraries);
  [[nodiscard]] const Namespace *find_namespace(std::string_view name) const;

  // Schema
  std::size_t add_node(Kind kind);
  [[nodiscard]] const SchemaNode &node(std::size_t i) const {
    return schema_.nodes[i];
  }
  void add_field(std::size_t record, std::string_view name, std::size_t child);

  // Scopes
  void push_scope() { scopes_.emplace_back(); }
  void pop_scope() { scopes_.pop_back(); }
  [[nodiscard]] std::size_t level() const { return scopes_.size() - 1; }
  [[nodiscard]] const Entry *lookup(std::string_view name,
                                    std::size_t &level) const;
  std::size_t bind_value(std::string_view name, Type type);
  void bindable(const Name &name) const;
  void declarable(const Name &name, const Target &target) const;

  // Statements and readers
  Seq<Node<PlanStmt>> statements(const Seq<Node<Stmt>> &body,
                                 const Target &target, LineContext context);
  Node<PlanStmt> statement(const Stmt &stmt, const Target &target,
                           LineContext context);
  Node<PlanStmt> read(const Stmt &stmt, const Target &target,
                      LineContext context);
  Node<PlanStmt> computed(const Stmt &stmt, const Target &target);
  Node<PlanStmt> check(const Stmt &stmt);
  Node<PlanExpr> check_location(const Expr &expr);
  void define(const Stmt &stmt, const Target &target);
  Node<PlanStmt> line_statement(const Stmt &stmt, const Target &target,
                                LineContext context);
  void line_boundary(Bytes keyword, LineContext context) const;
  Node<PlanReader> reader(const Reader &reader, LineContext context);
  Node<PlanReader> scalar(const Reader &reader, LineContext context,
                          bool stored);
  Node<PlanReader> named(const Reader &reader, LineContext context);
  Node<PlanReader> expand(std::size_t definition, LineContext context);
  Node<PlanReader> repeat(const Reader &reader, LineContext context);
  Node<PlanReader> matrix(const Reader &reader, LineContext context);
  void until(const Reader &reader, PlanReader &plan, LineContext context) const;
  Node<PlanReader> pattern_reader(const Reader &reader, LineContext context);
  Seq<PlanPatternPart> pattern(const Reader &reader, const Target &target);

  // Expressions
  Typed expression(const Expr &expr);
  Typed path(const Expr &expr);
  Typed qualified(const Expr &expr);
  Typed call(const Expr &expr);
  Node<PlanExpr> integer(const Expr &expr, Bytes range);
  [[nodiscard]] bool is_integer(const Type &type) const;
  [[nodiscard]] bool is_string(const Type &type) const;
  void mark(const PlanExpr &expr);

  const Text &spec_;
  InputSettings input_;
  Seq<Namespace> namespaces_;
  Seq<Scope> scopes_;
  Seq<Definition> definitions_;
  SchemaTable schema_;
  Seq<bool> kept_;
  std::size_t size_ = 0;
};

} // namespace iris::detail
