#include "plan.hpp"

#include "text.hpp"

#include <algorithm>
#include <array>
#include <limits>
#include <string_view>
#include <utility>

namespace iris::detail {

namespace {

/// Names that a declaration may not bind and a library may not use
/// (spec/1.0/reading.md, source)
constexpr std::array<std::string_view, 32> reserved_names{
    "true",       "false",  "until",     "line",    "int",     "float",
    "word",       "rest",   "format",    "comment", "stop",    "ignore",
    "separators", "param",  "instances", "let",     "type",    "check",
    "expect",     "skip",   "sections",  "if",      "raw",     "chars",
    "keyed",      "matrix", "choice",    "bigint",  "decimal", "one",
    "layouts",    "library"};

/// Test whether `name` is an identifier
bool is_identifier(std::string_view name) {
  return !name.empty() && (is_letter(name[0]) || (name[0] == '_')) &&
         std::ranges::all_of(name, is_alnum);
}

/// Test whether `name` is reserved
bool is_reserved(std::string_view name) {
  return std::ranges::find(reserved_names, name) != reserved_names.end();
}

/// The type of an expression
struct Type {
  /// Whether it is a boolean; otherwise an integer or a node
  bool boolean = false;
  /// The schema node of a path, or no_node for an integer that is no field
  std::size_t node = no_node;
  /// The number of arrays a path crosses
  std::size_t rank = 0;
};

/// A name bound in a scope
struct Binding {
  std::string_view name;
  Type type;
  std::size_t slot = 0;
};

/// The bindings of one block
struct Scope {
  Seq<Binding> bindings;
};

/// A library constant as the reader spec sees it
struct Namespace {
  std::string_view name;
  std::span<const Library::Constant> constants;
};

/// A prepared expression and its type
struct Typed {
  Node<PlanExpr> expr{};
  Type type{};
};

/// The intrinsic constants of the namespace `iris` that this reader has
const std::array<Library::Constant, 2> &intrinsic_constants() {
  static const std::array<Library::Constant, 2> constants{{
      {.name = "min_int", .value = std::numeric_limits<std::int64_t>::min()},
      {.name = "max_int", .value = std::numeric_limits<std::int64_t>::max()},
  }};
  return constants;
}

class Preparer {
public:
  Preparer(std::span<const Library> libraries, const Text &spec) : spec_(spec) {
    check_libraries(libraries);
  }

  Plan plan(const SpecSyntax &syntax) {
    Plan plan;
    plan.format = syntax.format;
    auto root = make_node<PlanReader>(PlanReader{.kind = ReaderKind::Block});
    root->column = add_node(Kind::Record);
    root->body = block(syntax.body, root->column, false, root->slots);
    plan.root = std::move(root);
    plan.kept = std::move(kept_);
    plan.size = size_;
    plan.schema = make_shared<const SchemaTable>(std::move(schema_));
    return plan;
  }

private:
  [[noreturn]] void fail(ErrorCode code, std::string_view message,
                         Bytes range) const {
    throw source_error(code, message, spec_, range);
  }

  /// Check the libraries in the order supplied
  void check_libraries(std::span<const Library> libraries) {
    for (const Library &library : libraries) {
      const std::string_view name = library.name();
      ErrorDetails none;
      if (!is_identifier(name) || is_reserved(name))
        throw make_error(ErrorCode::SourceLibrary,
                         "a library namespace must be an identifier",
                         std::move(none), spec_);
      if (name == "iris")
        throw make_error(ErrorCode::SourceLibrary,
                         "the library namespace `iris` is reserved",
                         std::move(none), spec_);
      if (find_namespace(name) != nullptr)
        throw make_error(ErrorCode::SourceLibrary,
                         "two libraries have the same namespace",
                         std::move(none), spec_);
      const std::span<const Library::Constant> constants = library.constants();
      for (std::size_t i = 0; i < constants.size(); i++) {
        const std::string_view member = constants[i].name;
        if (!is_identifier(member) || is_reserved(member))
          throw make_error(ErrorCode::LibraryConstant,
                           "a library constant must be named by an identifier",
                           std::move(none), spec_);
        if (std::ranges::any_of(constants.first(i), [&](const auto &c) {
              return c.name == member;
            }))
          throw make_error(ErrorCode::LibraryConstant,
                           "a library declares the constant twice",
                           std::move(none), spec_);
      }
      namespaces_.push_back({.name = name, .constants = constants});
    }
    namespaces_.push_back({.name = "iris", .constants = intrinsic_constants()});
  }

  [[nodiscard]] const Namespace *find_namespace(std::string_view name) const {
    const auto it = std::ranges::find(namespaces_, name, &Namespace::name);
    return (it == namespaces_.end()) ? nullptr : &*it;
  }

  std::size_t add_node(Kind kind) {
    schema_.nodes.push_back(SchemaNode{.kind = kind});
    kept_.push_back(false);
    return schema_.nodes.size() - 1;
  }
  SchemaNode &node(std::size_t i) { return schema_.nodes[i]; }

  /// Prepare the statements of a block that writes the record `record`,
  /// inside a bounded line if `in_line`, and count its bindings in `slots`
  Seq<Node<PlanStmt>> block(const Seq<Node<Stmt>> &statements,
                            std::size_t record, bool in_line,
                            std::size_t &slots) {
    scopes_.emplace_back();
    Seq<Node<PlanStmt>> body;
    for (const Node<Stmt> &statement : statements)
      body.push_back(this->statement(*statement, record, in_line));
    slots = scopes_.back().bindings.size();
    scopes_.pop_back();
    return body;
  }

  /// Check that `name` can be declared in the innermost scope
  void declarable(const Name &name, bool read) const {
    if (name.text == "_") {
      if (read)
        throw unsupported("a discarded read", "v1-029", spec_, name.range);
      fail(ErrorCode::SourceName, "only a read can discard its result",
           name.range);
    }
    if (is_reserved(name.text))
      fail(ErrorCode::SourceName, "this name is reserved", name.range);
    const Seq<Binding> &bindings = scopes_.back().bindings;
    if (std::ranges::find(bindings, std::string_view(name.text),
                          &Binding::name) != bindings.end())
      fail(ErrorCode::SourceDuplicate, "the name is already declared here",
           name.range);
  }

  /// Bind `name` with `type` in the innermost scope
  void declare(const Name &name, Type type) {
    Seq<Binding> &bindings = scopes_.back().bindings;
    bindings.push_back(
        {.name = name.text, .type = type, .slot = bindings.size()});
  }

  /// Add the field `name` with the node `child` to the record `record`
  void add_field(std::size_t record, const Name &name, std::size_t child) {
    node(record).names.emplace_back(name.text);
    node(record).children.push_back(child);
    node(child).parent = record;
  }

  Node<PlanStmt> statement(const Stmt &stmt, std::size_t record, bool in_line) {
    size_++;
    auto plan = make_node<PlanStmt>(
        PlanStmt{.kind = stmt.kind, .name = stmt.name.text});
    switch (stmt.kind) {
    case StmtKind::Read: {
      declarable(stmt.name, true);
      plan->reader = reader(*stmt.reader, in_line);
      const std::size_t column = plan->reader->column;
      add_field(record, stmt.name, column);
      declare(stmt.name, {.node = column});
      break;
    }
    case StmtKind::Compute:
    case StmtKind::Let: {
      declarable(stmt.name, false);
      Typed typed = expression(*stmt.expr);
      plan->expr = std::move(typed.expr);
      const Type type = typed.type;
      if (!is_integer(type))
        throw unsupported("a computed value that is not an integer", "v1-029",
                          spec_, stmt.expr->range);
      mark(*plan->expr);
      if (stmt.kind == StmtKind::Compute) {
        plan->column = add_node(Kind::Int);
        kept_[plan->column] = true;
        add_field(record, stmt.name, plan->column);
        declare(stmt.name, {.node = plan->column});
      } else {
        declare(stmt.name, type);
      }
      break;
    }
    case StmtKind::Check: {
      plan->keyword = stmt.keyword;
      plan->message = stmt.message;
      Typed typed = expression(*stmt.expr);
      plan->expr = std::move(typed.expr);
      if (!typed.type.boolean || (typed.type.rank > 0))
        fail(ErrorCode::SourceType, "a check needs a boolean condition",
             stmt.expr->range);
      mark(*plan->expr);
      break;
    }
    }
    return plan;
  }

  Node<PlanReader> reader(const Reader &reader, bool in_line) {
    size_++;
    auto plan = make_node<PlanReader>(
        PlanReader{.kind = reader.kind, .range = reader.range});
    switch (reader.kind) {
    case ReaderKind::Int:
      if (reader.lower)
        plan->lower = bound(*reader.lower, reader.range);
      if (reader.upper)
        plan->upper = bound(*reader.upper, reader.range);
      plan->exclusive = reader.exclusive;
      plan->column = add_node(Kind::Int);
      break;
    case ReaderKind::Block:
      plan->column = add_node(Kind::Record);
      plan->body = block(reader.body, plan->column, in_line, plan->slots);
      break;
    case ReaderKind::Repeat: {
      Typed count = expression(*reader.count);
      plan->count = std::move(count.expr);
      if (!is_integer(count.type))
        fail(ErrorCode::SourceType, "a count must be an integer",
             reader.count->range);
      plan->column = add_node(Kind::Array);
      plan->element = this->reader(*reader.element, in_line);
      node(plan->column).children.push_back(plan->element->column);
      node(plan->element->column).parent = plan->column;
      break;
    }
    case ReaderKind::Line:
      if (in_line)
        fail(ErrorCode::SourceContext,
             "a line cannot start inside another line", reader.range);
      plan->element = this->reader(*reader.element, true);
      plan->column = plan->element->column;
      break;
    }
    return plan;
  }

  /// Prepare a bound of the range reader at `range`
  Node<PlanExpr> bound(const Expr &expr, Bytes range) {
    Typed bound = expression(expr);
    if (!is_integer(bound.type))
      fail(ErrorCode::SourceType, "a bound must be an integer", range);
    return std::move(bound.expr);
  }

  /// Test whether `type` is a single integer
  [[nodiscard]] bool is_integer(const Type &type) const {
    return !type.boolean && (type.rank == 0) &&
           ((type.node == no_node) || (node(type.node).kind == Kind::Int));
  }
  [[nodiscard]] const SchemaNode &node(std::size_t i) const {
    return schema_.nodes[i];
  }

  /// Keep the input locations of the scalars that `expr` selects
  void mark(const PlanExpr &expr) {
    if ((expr.kind == PlanExprKind::Path) && (expr.column != no_node))
      kept_[expr.column] = true;
    if (expr.left)
      mark(*expr.left);
    if (expr.right)
      mark(*expr.right);
  }

  Typed expression(const Expr &expr) {
    size_++;
    switch (expr.kind) {
    case ExprKind::Int:
      return {.expr =
                  make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Literal,
                                               .range = expr.range,
                                               .value = expr.value})};
    case ExprKind::Path:
      return path(expr);
    case ExprKind::Compare: {
      auto plan = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Compare,
                                               .range = expr.range,
                                               .comparison = expr.comparison,
                                               .op = expr.op});
      Typed left = expression(*expr.left);
      Typed right = expression(*expr.right);
      plan->left = std::move(left.expr);
      plan->right = std::move(right.expr);
      if (!is_integer(left.type) || !is_integer(right.type))
        fail(ErrorCode::SourceType, "a comparison needs two integers", expr.op);
      return {.expr = std::move(plan), .type = {.boolean = true}};
    }
    case ExprKind::Distinct: {
      auto plan = make_node<PlanExpr>(PlanExpr{
          .kind = PlanExprKind::Distinct, .range = expr.range, .op = expr.op});
      Typed arg = expression(*expr.left);
      if (!distinct_argument(*arg.expr, arg.type))
        fail(ErrorCode::SourceType, "`distinct` needs an array of integers",
             expr.op);
      plan->left = std::move(arg.expr);
      return {.expr = std::move(plan), .type = {.boolean = true}};
    }
    }
    std::unreachable();
  }

  /// Make `arg` select an array of integers and return whether it does
  bool distinct_argument(PlanExpr &arg, Type &type) {
    if ((arg.kind != PlanExprKind::Path) || type.boolean ||
        (type.node == no_node))
      return false;
    if ((type.rank == 0) && (node(type.node).kind == Kind::Array)) {
      arg.steps.push_back({.cross = true});
      type.node = node(type.node).children.front();
      type.rank = 1;
    }
    if ((type.rank != 1) || (node(type.node).kind != Kind::Int))
      return false;
    arg.column = type.node;
    return true;
  }

  /// Return the binding of `name` in the innermost scope that has it, and
  /// its level, or null
  [[nodiscard]] std::pair<const Binding *, std::size_t>
  lookup(std::string_view name) const {
    for (std::size_t level = scopes_.size(); level-- > 0;) {
      const Seq<Binding> &bindings = scopes_[level].bindings;
      const auto it = std::ranges::find(bindings, name, &Binding::name);
      if (it != bindings.end())
        return {&*it, level};
    }
    return {nullptr, 0};
  }

  Typed path(const Expr &expr) {
    const Seq<Name> &names = expr.path;
    const auto [binding, level] = lookup(names.front().text);
    if (binding == nullptr)
      return qualified(expr);
    auto plan = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Path,
                                             .range = expr.range,
                                             .level = level,
                                             .slot = binding->slot});
    Type type = binding->type;
    for (std::size_t i = 1; i < names.size(); i++) {
      if (type.node == no_node)
        fail(ErrorCode::SourceType, "an integer has no fields", names[i].range);
      while (node(type.node).kind == Kind::Array) {
        plan->steps.push_back({.cross = true});
        type.node = node(type.node).children.front();
        type.rank++;
      }
      const SchemaNode &record = node(type.node);
      if (record.kind != Kind::Record)
        fail(ErrorCode::SourceType, "an integer has no fields", names[i].range);
      const auto it = std::ranges::find(record.names, names[i].text);
      if (it == record.names.end())
        fail(ErrorCode::SourceName, "the record has no such field",
             names[i].range);
      const auto field = static_cast<std::size_t>(it - record.names.begin());
      plan->steps.push_back({.field = field});
      type.node = record.children[field];
    }
    if ((type.node != no_node) && (type.rank == 0) &&
        (node(type.node).kind == Kind::Int))
      plan->column = type.node;
    return {.expr = std::move(plan), .type = type};
  }

  /// Resolve the path `expr`, whose first name is no binding, as a library
  /// constant
  Typed qualified(const Expr &expr) {
    const Seq<Name> &names = expr.path;
    if (names.size() == 1)
      fail(ErrorCode::SourceName, "no such name is declared before this",
           names.front().range);
    const Namespace *library = find_namespace(names.front().text);
    if (library == nullptr)
      fail(ErrorCode::SourceLibrary, "no library has this namespace",
           names.front().range);
    const auto it =
        std::ranges::find(library->constants, std::string_view(names[1].text),
                          &Library::Constant::name);
    if (it == library->constants.end()) {
      if ((library->name == "iris") &&
          ((names[1].text == "min_float") || (names[1].text == "max_float")))
        throw unsupported("a float constant", "v1-032", spec_, names[1].range);
      fail(ErrorCode::SourceLibrary, "the library has no such constant",
           names[1].range);
    }
    if (names.size() > 2)
      fail(ErrorCode::SourceType, "an integer has no fields", names[2].range);
    return {.expr = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Literal,
                                                 .range = expr.range,
                                                 .value = it->value})};
  }

  const Text &spec_;
  Seq<Namespace> namespaces_;
  Seq<Scope> scopes_;
  SchemaTable schema_;
  Seq<bool> kept_;
  std::size_t size_ = 0;
};

} // namespace

Plan prepare(const SpecSyntax &syntax, std::span<const Library> libraries,
             const Text &spec) {
  return Preparer(libraries, spec).plan(syntax);
}

} // namespace iris::detail
