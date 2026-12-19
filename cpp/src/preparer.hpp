#pragma once

#include "diagnostics.hpp"
#include "facts.hpp"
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
 * statements and readers are in prepare.cpp, `sections` in
 * prepare_sections.cpp, the expressions in prepare_expressions.cpp.
 */

/// Whether a reader is inside a bounded line. A named reader is checked
/// where it is defined without knowing where it will be used.
enum class LineContext { Unbounded, Bounded, Unknown };

/// The type of an expression or binding: a scalar that is no field, or
/// the values of a schema node inside layers of arrays and optional values.
/// The type of a projection through arrays has an array layer for each,
/// and one of a value that may be absent has an optional layer.
struct Type {
  /// Whether it is a boolean
  bool boolean = false;
  /// Whether it is a string that is no field, such as a literal
  bool string = false;
  /// The layers around the values of the node, outermost first
  Seq<Layer> layers{};
  /// The schema node, which the layers do not include, or no_node for a
  /// scalar that is no field
  std::size_t node = no_node;
};

/// A prepared expression, its type and the presence facts it establishes
struct Typed {
  Node<PlanExpr> expr{};
  Type type{};
  Facts facts{};
  /// The path it names directly through record fields, if it is one
  std::optional<FactPath> direct{};
};

/// A name bound in a scope: a value in a slot, or a named reader
struct Entry {
  std::string_view name;
  /// The definition of a named reader
  std::optional<std::size_t> definition{};
  /// The type and slot of a value
  Type type{};
  std::size_t slot = 0;
  /// The record and field index of a value that is a field, or no_node
  std::size_t record = no_node;
  std::size_t field = 0;
  /// The path a binding names directly, and the facts of a boolean one,
  /// which later facts follow
  std::optional<FactPath> alias{};
  std::optional<Facts> test{};
};

/// A use of the value in `slot` of scope level `level` at `range`
struct Use {
  std::size_t level = 0;
  std::size_t slot = 0;
  Bytes range{};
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
  void add_element(std::size_t collection, std::size_t element);
  /// Make the values of `node` optional
  void make_optional(std::size_t node);
  /// Return a kept copy of the subtree of `node`, whose values come from
  /// elsewhere, with its declared schema if `declared` and otherwise the
  /// schema its data show
  std::size_t copy_node(std::size_t node, bool declared);
  /// Return a kept column tree for the values of `type` inside its layers
  /// from `layer` on
  std::size_t type_node(const Type &type, std::size_t layer);
  [[nodiscard]] bool copyable(const Type &type) const;
  /// Keep the input location of each value of `node` and of the elements
  /// of its arrays and matrices, which can locate a failed check
  void keep(std::size_t node);
  /// Keep the input location of each value of the subtree of `node`
  void keep_tree(std::size_t node);

  // Scopes
  void push_scope() { scopes_.emplace_back(); }
  void pop_scope() { scopes_.pop_back(); }
  [[nodiscard]] std::size_t level() const { return scopes_.size() - 1; }
  [[nodiscard]] const Entry *lookup(std::string_view name,
                                    std::size_t &level) const;
  std::size_t bind_value(std::string_view name, Type type);
  /// Add the field `name` with the node `node` to `record`, bind it in the
  /// innermost scope and return its entry
  Entry &declare_field(std::string_view name, std::size_t record,
                       std::size_t node);
  [[nodiscard]] const Entry *entry_at(std::size_t level,
                                      std::size_t slot) const;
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
  Node<PlanStmt> check(const Stmt &stmt, const Target &target);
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
  Node<PlanReader> vocabulary(const Reader &reader);

  // Sections (prepare_sections.cpp)
  Node<PlanStmt> sections(const Stmt &stmt, const Target &target,
                          LineContext context);
  PlanArm arm(const Arm &arm, const Target &target, LineContext context);
  void keyed(const Arm &arm, PlanArm &plan);
  [[nodiscard]] DefaultValue default_value(const Arm &arm,
                                           const PlanReader &reader) const;
  void disjoint(const Seq<PlanArm> &arms) const;
  void prerequisites(Seq<PlanArm> &arms, const Seq<Seq<Use>> &uses,
                     const Seq<std::optional<std::size_t>> &slots) const;
  void commit(PlanSections &plan, Bytes literal) const;

  // Expressions (prepare_expressions.cpp)
  Typed expression(const Expr &expr);
  Typed operation(const Expr &expr);
  Typed path(const Expr &expr);
  Typed qualified(const Expr &expr);
  Typed call(const Expr &expr);
  Typed aggregate(const Expr &expr, Typed arg);
  Typed flatten(const Expr &expr, Typed arg);
  Typed quantifier(const Expr &expr, const Name &binder);
  std::size_t field_step(Type &type, const PathStep &step);
  Node<PlanExpr> integer(const Expr &expr, Bytes range);
  Typed condition(const Expr &expr);
  /// Narrow the schema of the data by the facts that a passed check
  /// establishes about the fields of `target`
  void narrow(const Facts &facts, const Target &target);

  // Types (prepare_expressions.cpp)
  [[nodiscard]] Type node_type(std::size_t node) const;
  [[nodiscard]] bool is_integer(const Type &type) const;
  [[nodiscard]] bool is_string(const Type &type) const;
  [[nodiscard]] bool is_kind(const Type &type, Kind kind) const;
  [[nodiscard]] std::optional<Type> element_type(const Type &type) const;

  const Text &spec_;
  InputSettings input_;
  Seq<Namespace> namespaces_;
  Seq<Scope> scopes_;
  Seq<Definition> definitions_;
  SchemaTable schema_;
  Seq<bool> kept_;
  std::size_t size_ = 0;
  /// The uses of values while `sections` collect them, which they do when
  /// `collecting_` is not 0
  Seq<Use> uses_;
  std::size_t collecting_ = 0;
};

} // namespace iris::detail
