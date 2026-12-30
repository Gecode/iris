#include "preparer.hpp"

#include "lexer.hpp"
#include "libraries.hpp"
#include "numbers.hpp"
#include "text.hpp"

#include <algorithm>
#include <array>
#include <limits>
#include <string_view>
#include <tuple>
#include <utility>

namespace iris::detail {

namespace {

/// The most schema nodes a reader spec may expand to; named readers expand
/// once for each use
constexpr std::size_t max_nodes = std::size_t{1} << 18;

/// The most names of a schema node that are searched without an index
constexpr std::size_t few_names = 8;

/// Test whether `name` is an identifier
bool is_identifier(std::string_view name) {
  return !name.empty() && (is_letter(name[0]) || (name[0] == '_')) &&
         std::ranges::all_of(name, is_alnum);
}

/// The intrinsic constants of the namespace `iris`: the signed 64-bit
/// limits and the most negative and most positive finite floats
const std::array<Library::Constant, 4> &intrinsic_constants() {
  static const std::array<Library::Constant, 4> constants{{
      {.name = "min_int", .value = std::numeric_limits<std::int64_t>::min()},
      {.name = "max_int", .value = std::numeric_limits<std::int64_t>::max()},
      {.name = "min_float", .value = std::numeric_limits<double>::lowest()},
      {.name = "max_float", .value = std::numeric_limits<double>::max()},
  }};
  return constants;
}

/// Where a reader starts reading, and the keyword of the line it starts
struct Start {
  StartMode mode{};
  Bytes keyword{};
};

std::optional<Start> start_of(const PlanReader &reader);
std::optional<Start> start_of(const Seq<Node<PlanStmt>> &body);

/// Return where the statement `stmt` starts reading, if it reads
std::optional<Start> start_of(const PlanStmt &stmt) {
  switch (stmt.kind) {
  case PlanStmtKind::Read:
    return start_of(*stmt.reader);
  case PlanStmtKind::Expect:
    return Start{.mode = StartMode::Token};
  case PlanStmtKind::SkipBlankLines:
  case PlanStmtKind::LineOf:
  case PlanStmtKind::LineBlock:
  case PlanStmtKind::LinePattern:
  case PlanStmtKind::Sections:
    return Start{.mode = StartMode::Line, .keyword = stmt.keyword};
  case PlanStmtKind::Compute:
  case PlanStmtKind::Let:
  case PlanStmtKind::Check:
  case PlanStmtKind::Param:
    return std::nullopt;
  }
  return std::nullopt;
}

/// Return where `reader` starts reading, if it reads: at a token or at a
/// line boundary (spec/1.0/reading.md, repetition)
std::optional<Start> start_of(const PlanReader &reader) {
  switch (reader.kind) {
  case PlanReaderKind::Scalar:
  case PlanReaderKind::Chars:
    return Start{.mode = StartMode::Token};
  case PlanReaderKind::Repeat:
    switch (reader.form) {
    case RepeatForm::Count:
    case RepeatForm::UntilBlank:
    case RepeatForm::UntilBlankOrEof:
      return start_of(*reader.element);
    case RepeatForm::CountRange:
    case RepeatForm::UntilSentinel:
      return Start{.mode = StartMode::Token};
    case RepeatForm::Open:
      return Start{.mode = reader.start, .keyword = reader.start_keyword};
    }
    return std::nullopt;
  case PlanReaderKind::Matrix:
    if (reader.boundary == RowBoundary::Free)
      return Start{.mode = StartMode::Token};
    return Start{.mode = StartMode::Line, .keyword = reader.boundary_keyword};
  case PlanReaderKind::Line:
  case PlanReaderKind::Pattern:
    return Start{.mode = StartMode::Line, .keyword = reader.range};
  case PlanReaderKind::Keyed:
    return Start{.mode = StartMode::Line, .keyword = reader.start_keyword};
  case PlanReaderKind::Choice:
    if (reader.whole_line)
      return Start{.mode = StartMode::Line, .keyword = reader.keyword};
    return Start{.mode = StartMode::Token};
  case PlanReaderKind::Conditional: {
    // Both readers must start alike. An error at the start of a line is at
    // the then reader's keyword.
    const std::optional<Start> then = start_of(*reader.element);
    const std::optional<Start> otherwise = start_of(*reader.otherwise);
    if (!then || !otherwise || (then->mode != otherwise->mode))
      return std::nullopt;
    return then;
  }
  case PlanReaderKind::Block:
    return start_of(reader.body);
  }
  return std::nullopt;
}

/// Return where the statements `body` start reading, if they read
std::optional<Start> start_of(const Seq<Node<PlanStmt>> &body) {
  for (const Node<PlanStmt> &stmt : body)
    if (const std::optional<Start> start = start_of(*stmt))
      return start;
  return std::nullopt;
}

/// The keyword of the `chars` reader at `range`
Bytes chars_keyword(Bytes range) {
  return {.start = range.start,
          .end = range.start + std::string_view("chars").size()};
}

} // namespace

Preparer::Preparer(std::span<const Library> libraries, const Text &spec)
    : spec_(spec) {
  check_libraries(libraries);
}

Plan Preparer::plan(const SpecSyntax &syntax) {
  if (syntax.deferred)
    deferred_ = &*syntax.deferred;
  input_ = syntax.input;
  auto root = make_filled<PlanReader>(
      [&](PlanReader &made) { made.kind = PlanReaderKind::Block; });
  root->column = add_node(Kind::Record);
  push_scope();
  root->body =
      statements(syntax.body, {.record = root->column}, LineContext::Unbounded);
  Plan plan;
  if (syntax.instances)
    plan.instances = instances(*syntax.instances, root->column);
  pop_scope();
  plan.format = syntax.format;
  plan.input = std::move(input_);
  plan.root = std::move(root);
  plan.kept = std::move(kept_);
  plan.size = size_;
  plan.params = std::move(params_);
  plan.schema = make_shared<const SchemaTable>(std::move(schema_));
  return plan;
}

void Preparer::fail(ErrorCode code, std::string_view message,
                    Bytes range) const {
  throw source_error(code, message, spec_, range);
}

/*
 * Libraries
 */

void Preparer::check_libraries(std::span<const Library> libraries) {
  for (const Library &library : libraries) {
    const std::string_view name = library.name();
    if (!is_identifier(name) || is_reserved(name))
      throw LibraryAccess::namespace_error(
          library, ErrorCode::SourceLibrary,
          "a library namespace must be an identifier");
    if (name == "iris")
      throw LibraryAccess::namespace_error(library, ErrorCode::SourceLibrary,
                                           "the iris namespace is reserved");
    if (find_namespace(name) != nullptr)
      throw LibraryAccess::namespace_error(
          library, ErrorCode::SourceLibrary,
          "an earlier library has this namespace");
    LibraryAccess::check_constants(library);
    const std::span<const Library::Constant> constants = library.constants();
    for (std::size_t i = 0; i < constants.size(); i++)
      if (is_reserved(constants[i].name))
        throw LibraryAccess::name_error(
            library, i, "a library constant must be named by an identifier");
    namespaces_.push_back({.name = name, .constants = constants});
  }
  namespaces_.push_back({.name = "iris", .constants = intrinsic_constants()});
}

const Namespace *Preparer::find_namespace(std::string_view name) const {
  const auto it = std::ranges::find(namespaces_, name, &Namespace::name);
  return (it == namespaces_.end()) ? nullptr : &*it;
}

/*
 * Schema and scopes
 */

std::size_t Preparer::add_node(Kind kind) {
  if (schema_.nodes.size() >= max_nodes)
    throw ResourceStop("the reader spec expands to too many fields");
  schema_.nodes.push_back(SchemaNode{.kind = kind});
  kept_.push_back(false);
  return schema_.nodes.size() - 1;
}

void Preparer::add_field(std::size_t record, std::string_view name,
                         std::size_t child) {
  schema_.nodes[record].names.emplace_back(name);
  add_element(record, child);
}

void Preparer::add_element(std::size_t collection, std::size_t element) {
  schema_.nodes[collection].children.push_back(element);
  schema_.nodes[element].parent = collection;
}

std::optional<std::size_t> Preparer::find_name(std::size_t node,
                                               std::string_view name) {
  const Seq<String> &names = this->node(node).names;
  if (names.size() <= few_names) {
    const auto it = std::ranges::find(names, name);
    if (it == names.end())
      return std::nullopt;
    return static_cast<std::size_t>(it - names.begin());
  }
  NameIndex &index = names_[node];
  for (; index.count < names.size(); index.count++)
    index.first.try_emplace(names[index.count], index.count);
  const auto it = index.first.find(name);
  if (it == index.first.end())
    return std::nullopt;
  return it->second;
}

void Preparer::drop_nodes(std::size_t kept) {
  schema_.nodes.resize(kept);
  kept_.resize(kept);
  names_.erase(names_.lower_bound(kept), names_.end());
  members_.erase(members_.lower_bound(kept), members_.end());
  layout_columns_.erase(layout_columns_.lower_bound(kept),
                        layout_columns_.end());
  // Later nodes take the same numbers, so what is known by record goes too.
  // An empty path comes first, and only dropped records follow `kept`
  while (!requirements_.empty() && (requirements_.back().record >= kept))
    requirements_.pop_back();
  decided_by_.erase(decided_by_.lower_bound({kept, {}}), decided_by_.end());
  compared_.erase(compared_.lower_bound({kept, {}}), compared_.end());
  narrowed_.erase(narrowed_.lower_bound({kept, 0, {}}), narrowed_.end());
  copies_.erase(copies_.lower_bound({kept, {}}), copies_.end());
  copied_.erase(copied_.lower_bound({kept, {}, 0}), copied_.end());
}

void Preparer::make_optional(std::size_t node) {
  schema_.nodes[node].may_be_absent = true;
  schema_.nodes[node].optional = true;
}

std::size_t Preparer::copy_node(std::size_t node, bool declared) {
  const std::size_t copy = add_node(this->node(node).kind);
  kept_[copy] = true;
  schema_.nodes[copy].may_be_absent = this->node(node).may_be_absent;
  schema_.nodes[copy].optional =
      declared ? this->node(node).may_be_absent : this->node(node).optional;
  schema_.nodes[copy].names = this->node(node).names;
  schema_.nodes[copy].places = this->node(node).places;
  if (!declared) {
    schema_.nodes[copy].known_arm = this->node(node).known_arm;
    if (const auto table = layout_columns_.find(node);
        table != layout_columns_.end())
      layout_columns_.insert_or_assign(copy, table->second);
  }
  // The schema grows while the children are copied, so the children are
  // taken by index
  const std::size_t children = this->node(node).children.size();
  for (std::size_t i = 0; i < children; i++)
    add_element(copy, copy_node(this->node(node).children[i], declared));
  return copy;
}

void Preparer::unscale(std::size_t node) {
  schema_.nodes[node].places.reset();
  for (const std::size_t child : this->node(node).children)
    unscale(child);
}

bool Preparer::same_schema(std::size_t a, std::size_t b, bool presence) const {
  const SchemaNode &x = node(a);
  const SchemaNode &y = node(b);
  if ((x.kind != y.kind) ||
      (presence && (x.may_be_absent != y.may_be_absent)) ||
      (x.places != y.places) || (x.names != y.names) ||
      (x.children.size() != y.children.size()))
    return false;
  for (std::size_t i = 0; i < x.children.size(); i++)
    if (!same_schema(x.children[i], y.children[i]))
      return false;
  return true;
}

std::size_t Preparer::type_node(const Type &type, std::size_t layer) {
  if (layer == type.layers.size()) {
    std::size_t copy = 0;
    if (type.node == no_node) {
      copy = add_node(type.string     ? Kind::String
                      : type.floating ? Kind::Float
                      : type.bigint   ? Kind::BigInt
                      : type.boolean  ? Kind::Bool
                                      : Kind::Int);
      kept_[copy] = true;
    } else {
      copy = copy_node(type.node, true);
      schema_.nodes[copy].may_be_absent = false;
      schema_.nodes[copy].optional = false;
      // A computed value has no places
      unscale(copy);
    }
    return copy;
  }
  if (type.layers[layer] == Layer::Optional) {
    const std::size_t value = type_node(type, layer + 1);
    make_optional(value);
    return value;
  }
  const std::size_t array = add_node(Kind::Array);
  kept_[array] = true;
  add_element(array, type_node(type, layer + 1));
  return array;
}

void Preparer::keep(std::size_t node) {
  while (true) {
    kept_[node] = true;
    const Kind kind = this->node(node).kind;
    if ((kind != Kind::Array) && (kind != Kind::Matrix))
      return;
    node = this->node(node).children.front();
  }
}

void Preparer::keep_tree(std::size_t node) {
  kept_[node] = true;
  for (const std::size_t child : this->node(node).children)
    keep_tree(child);
}

const Entry *Preparer::lookup(std::string_view name, std::size_t &level) const {
  for (std::size_t at = scopes_.size(); at-- > 0;) {
    const Scope &scope = scopes_[at];
    const auto it = scope.names.find(name);
    if ((it != scope.names.end()) && (it->second < scope.visible)) {
      level = at;
      return &scope.entries[it->second];
    }
  }
  return nullptr;
}

std::size_t Preparer::bind_value(std::string_view name, Type type) {
  owners_.emplace_back(no_node, 0);
  return scopes_.back()
      .add_value(
          {.name = name, .type = std::move(type), .value = owners_.size() - 1})
      .slot;
}

Entry &Preparer::declare_field(std::string_view name, std::size_t record,
                               std::size_t node) {
  add_field(record, name, node);
  bind_value(name, node_type(node));
  Entry &entry = scopes_.back().entries.back();
  entry.record = record;
  entry.field = this->node(record).children.size() - 1;
  owners_[entry.value] = {entry.record, entry.field};
  return entry;
}

const Entry *Preparer::entry_at(std::size_t level, std::size_t slot) const {
  const Scope &scope = scopes_[level];
  return (slot < scope.values.size()) ? &scope.entries[scope.values[slot]]
                                      : nullptr;
}

void Preparer::pop_into_enclosing() {
  const Scope inner = std::move(scopes_.back());
  scopes_.pop_back();
  Scope &scope = scopes_.back();
  for (const FactPath &fact : inner.always.facts())
    scope.always.add(fact);
  for (const FactPath &fact : inner.accepted.facts())
    scope.accepted.add(fact);
}

void Preparer::bindable(const Name &name) const {
  if (name.text == "_")
    fail(ErrorCode::SourceName, "only a read can discard its result",
         name.range);
  if (is_reserved(name.text))
    fail(ErrorCode::SourceName, "this name is reserved", name.range);
}

void Preparer::declarable(const Name &name, const Target &target) {
  bindable(name);
  const auto declares = [&](std::size_t level) {
    return scopes_[level].names.contains(std::string_view(name.text));
  };
  const bool spliced =
      target.enclosing && ((!target.fresh && declares(*target.enclosing)) ||
                           find_name(target.record, name.text));
  if (declares(level()) || spliced)
    fail(ErrorCode::SourceDuplicate, "the name is already declared here",
         name.range);
}

/*
 * Statements
 */

/// Prepare `instances [COUNT] [key PATH] { ... }` after the prefix, whose
/// body writes the fields of the root record `root` after the prefix's, in
/// a scope inside the prefix's
PlanInstances Preparer::instances(const InstanceBlock &block,
                                  std::size_t root) {
  size_++;
  reach(block.keyword.start);
  PlanInstances plan{.keyword = block.keyword};
  if (block.count) {
    Typed count = expression(*block.count);
    if (!is_integer(count.type))
      fail(ErrorCode::SourceType, "a count must be an integer",
           block.count->range);
    plan.count = std::move(count.expr);
  }
  plan.first_column = schema_.nodes.size();
  const Target target{.record = root, .enclosing = level(), .fresh = true};
  push_scope();
  in_instance_ = true;
  {
    const Depth depth(depth_);
    plan.body = statements(block.body, target, LineContext::Unbounded);
  }
  // The key belongs to the completed record
  reach(block.close);
  if (block.key) {
    Typed key = expression(*block.key);
    if (!is_integer(key.type) && !is_string(key.type))
      fail(ErrorCode::SourceType, "an instance key is an int or a string",
           block.key->range);
    plan.key_kind = is_integer(key.type) ? Kind::Int : Kind::String;
    plan.key = std::move(key.expr);
  }
  pop_scope();
  if (!plan.count) {
    const std::optional<Start> start = start_of(plan.body);
    if (!start)
      fail(ErrorCode::SourceContext,
           "instances without a count need a body that reads input",
           block.keyword);
    plan.start = start->mode;
    plan.start_keyword = start->keyword;
  }
  return plan;
}

Seq<Node<PlanStmt>> Preparer::statements(const Seq<Node<Stmt>> &body,
                                         const Target &target,
                                         LineContext context) {
  Seq<Node<PlanStmt>> plans;
  for (const Node<Stmt> &stmt : body)
    if (Node<PlanStmt> plan = statement(*stmt, target, context))
      plans.push_back(std::move(plan));
  return plans;
}

Node<PlanStmt> Preparer::statement(const Stmt &stmt, const Target &target,
                                   LineContext context) {
  size_++;
  reach((stmt.keyword.end != 0) ? stmt.keyword.start : stmt.name.range.start);
  switch (stmt.kind) {
  case StmtKind::Read:
    return read(stmt, target, context);
  case StmtKind::Compute:
  case StmtKind::Let:
    return computed(stmt, target);
  case StmtKind::Type:
    define(stmt, target);
    return nullptr;
  case StmtKind::Check:
    return check(stmt, target);
  case StmtKind::Expect:
    return make_filled<PlanStmt>([&](PlanStmt &made) {
      made.kind = PlanStmtKind::Expect;
      made.keyword = stmt.keyword;
      made.text = stmt.text;
      made.literal = stmt.literal;
    });
  case StmtKind::SkipBlankLines:
    line_boundary(stmt.keyword, context);
    return make_filled<PlanStmt>([&](PlanStmt &made) {
      made.kind = PlanStmtKind::SkipBlankLines;
      made.keyword = stmt.keyword;
    });
  case StmtKind::LineOf: {
    line_boundary(stmt.keyword, context);
    const std::string_view text = stmt.text;
    if (text.empty() || (first_character(text).size() != text.size()) ||
        (text == " ") || (text == "\t"))
      fail(ErrorCode::SourcePattern,
           "`line of` needs one character other than space or tab",
           stmt.literal);
    return make_filled<PlanStmt>([&](PlanStmt &made) {
      made.kind = PlanStmtKind::LineOf;
      made.keyword = stmt.keyword;
      made.text = stmt.text;
      made.literal = stmt.literal;
    });
  }
  case StmtKind::Line:
    return line_statement(stmt, target, context);
  case StmtKind::Sections:
    return sections(stmt, target, context);
  case StmtKind::Param:
    return param(stmt, target);
  }
  std::unreachable();
}

/// Prepare `param name: reader [= default]`, which binds a value but adds
/// no field. Its reader converts one token to a fixed type, so that a
/// textual and a typed argument agree: no adjustment, exact decimal or
/// index mapping. The default sees the earlier parameters and the library
/// constants, which alone come before it.
Node<PlanStmt> Preparer::param(const Stmt &stmt, const Target &target) {
  declarable(stmt.name, target);
  auto plan = make_filled<PlanStmt>([&](PlanStmt &made) {
    made.kind = PlanStmtKind::Param;
    made.name = stmt.name.text;
    made.keyword = stmt.name.range;
  });
  const Reader &declared = *stmt.reader;
  plan->reader = reader(declared, LineContext::Unbounded);
  const PlanReader &scalar = *plan->reader;
  schema_.nodes[scalar.column].parent = target.record;
  const auto context = [&](Bytes keyword, ReaderKind direct) {
    fail(ErrorCode::SourceContext,
         "a parameter has no adjustment, exact decimal or index mapping",
         (declared.kind == direct) ? keyword : declared.range);
  };
  const bool token = (scalar.kind == PlanReaderKind::Scalar) &&
                     (scalar.scalar != ScalarKind::Raw) &&
                     (scalar.scalar != ScalarKind::Rest) &&
                     (scalar.scalar != ScalarKind::Layouts);
  if (!token)
    fail(ErrorCode::SourceType, "a parameter reads one token scalar",
         declared.extent);
  if (scalar.adjustment)
    context(scalar.subtract, ReaderKind::Int);
  if (scalar.scalar == ScalarKind::Decimal)
    context({.start = declared.range.start,
             .end = declared.range.start + std::string_view("decimal").size()},
            ReaderKind::Decimal);
  if (scalar.index_base)
    context(declared.index_keyword, ReaderKind::Vocabulary);
  const Type type{.string = (scalar.scalar == ScalarKind::Word) ||
                            (scalar.scalar == ScalarKind::Vocabulary),
                  .floating = scalar.scalar == ScalarKind::Float,
                  .bigint = scalar.scalar == ScalarKind::BigInt};
  if (stmt.expr) {
    Typed fallback = expression(*stmt.expr);
    if (operand_of(fallback.type) != operand_of(type))
      fail(ErrorCode::SourceType, "the default needs the parameter's type",
           stmt.expr->range);
    plan->expr = std::move(fallback.expr);
  }
  bind_value(stmt.name.text, type);
  params_.emplace_back(stmt.name.text);
  return plan;
}

/// Prepare `name: reader`, or `_: reader`, which reads into a field that
/// the record does not list
Node<PlanStmt> Preparer::read(const Stmt &stmt, const Target &target,
                              LineContext context) {
  const bool discarded = stmt.name.text == "_";
  if (!discarded)
    declarable(stmt.name, target);
  auto plan = make_filled<PlanStmt>(
      [&](PlanStmt &made) { made.kind = PlanStmtKind::Read; });
  plan->reader = reader(*stmt.reader, context);
  const std::size_t column = plan->reader->column;
  if (discarded) {
    schema_.nodes[column].parent = target.record;
  } else {
    plan->name = stmt.name.text;
    declare_field(stmt.name.text, target.record, column);
  }
  return plan;
}

/// Prepare a computed field `name = expr` or a binding `let name = expr`.
/// A computed field copies its value, an array of scalars included, into
/// columns of its own; a binding of a boolean keeps what it establishes.
Node<PlanStmt> Preparer::computed(const Stmt &stmt, const Target &target) {
  declarable(stmt.name, target);
  const bool field = stmt.kind == StmtKind::Compute;
  auto plan = make_filled<PlanStmt>([&](PlanStmt &made) {
    made.kind = field ? PlanStmtKind::Compute : PlanStmtKind::Let;
    made.name = stmt.name.text;
  });
  Typed typed = expression(*stmt.expr);
  const Type &type = typed.type;
  const bool boolean = is_boolean(type);
  plan->expr = std::move(typed.expr);
  Entry *entry = nullptr;
  if (field) {
    // A copy's values are located through the values it copies, whose
    // origins must therefore be kept, its records' fields and its variants'
    // arms included
    if (type.node != no_node)
      keep_tree(type.node);
    plan->column = type_node(type, 0);
    // The node stays optional where a rejected instance leaves it absent
    if (typed.certain)
      schema_.nodes[plan->column].optional = false;
    entry = &declare_field(stmt.name.text, target.record, plan->column);
    // An element that a literal index selects shares its schema with the
    // others, so what a later check tells of it narrows this field
    if (typed.direct && typed.direct->first_element())
      copies_[{target.record, *typed.direct}].push_back(plan->column);
  } else {
    bind_value(stmt.name.text, type);
    entry = &scopes_.back().entries.back();
  }
  entry->certain = typed.certain;
  if (boolean) {
    entry->test = std::move(typed.facts);
    entry->decision = typed.decision;
  } else
    entry->alias = std::move(typed.direct);
  return plan;
}

/// Prepare `check condition "message"`, with the `at` path that locates
/// its failure if it names one. What the condition guarantees present when
/// it holds is required in the schema of the fields of `target`, and the
/// facts it guarantees hold in the rest of the scope, since reading ends
/// where it fails.
Node<PlanStmt> Preparer::check(const Stmt &stmt, const Target &target) {
  auto plan = make_filled<PlanStmt>([&](PlanStmt &made) {
    made.kind = PlanStmtKind::Check;
    made.keyword = stmt.keyword;
    made.message = stmt.message;
  });
  checking_ = true;
  Typed typed = expression(*stmt.expr);
  if (!is_boolean(typed.type))
    fail(ErrorCode::SourceType, "a check needs a boolean condition",
         stmt.expr->range);
  plan->expr = std::move(typed.expr);
  establish(typed.facts, target);
  if (stmt.at)
    plan->at = check_location(*stmt.at);
  checking_ = false;
  return plan;
}

/// Prepare the `at` path of a check, which must name a value, and keep the
/// input locations of the values it can select: a scalar locates a failure
/// at its token, and a collection or record at the zero-width start of its
/// input
Node<PlanExpr> Preparer::check_location(const Expr &expr) {
  Typed typed = expression(expr);
  if (typed.expr->kind != PlanExprKind::Path)
    fail(ErrorCode::SourceType, "a check location must name a value",
         expr.range);
  return std::move(typed.expr);
}

/// Define the named reader `type Name = reader`, which sees what is visible
/// here and not itself, and check it where it is defined
void Preparer::define(const Stmt &stmt, const Target &target) {
  declarable(stmt.name, target);
  const std::size_t index = add_definition(stmt);
  // The check makes nodes that no field has
  const std::size_t nodes = schema_.nodes.size();
  static_cast<void>(expand(index, LineContext::Unknown));
  drop_nodes(nodes);
}

/// Bind the named reader of `stmt` in the innermost scope, and return its
/// definition
std::size_t Preparer::add_definition(const Stmt &stmt) {
  Definition definition{.reader = stmt.reader.get()};
  for (const Scope &scope : scopes_) {
    definition.snapshot.push_back(
        std::min(scope.visible, scope.entries.size()));
    definition.always_snapshot.push_back(
        std::min(scope.visible_always, scope.always.size()));
    definition.accepted_snapshot.push_back(
        std::min(scope.visible_accepted, scope.accepted.size()));
  }
  const std::size_t index = definitions_.size();
  definitions_.push_back(std::move(definition));
  static_cast<void>(
      scopes_.back().add({.name = stmt.name.text, .definition = index}));
  return index;
}

/// Prepare `line { ... }` or `line "pattern"`, which add their fields to
/// the enclosing record, in a scope of their own
Node<PlanStmt> Preparer::line_statement(const Stmt &stmt, const Target &target,
                                        LineContext context) {
  line_boundary(stmt.keyword, context);
  const Reader &line = *stmt.reader;
  const std::size_t first = node(target.record).names.size();
  const Target inner{.record = target.record, .enclosing = level()};
  push_scope();
  auto plan = make_filled<PlanStmt>(
      [&](PlanStmt &made) { made.keyword = stmt.keyword; });
  if (line.kind == ReaderKind::Pattern) {
    plan->kind = PlanStmtKind::LinePattern;
    plan->reader = make_filled<PlanReader>([&](PlanReader &made) {
      made.kind = PlanReaderKind::Pattern;
      made.range = line.range;
      made.literal = line.literal;
      made.parts = pattern(line.parts, line.literal, inner);
      made.column = target.record;
    });
  } else {
    const Depth depth(depth_);
    plan->kind = PlanStmtKind::LineBlock;
    plan->body = statements(line.element->body, inner, LineContext::Bounded);
  }
  // The fields are bound in the enclosing scope after the line
  Seq<Entry> fields;
  for (std::size_t i = first; i < node(target.record).names.size(); i++) {
    std::size_t at = 0;
    const Entry *entry = lookup(node(target.record).names[i], at);
    plan->exports.push_back(entry->slot);
    fields.push_back(*entry);
  }
  pop_into_enclosing();
  for (Entry &entry : fields)
    static_cast<void>(scopes_.back().add_value(std::move(entry)));
  return plan;
}

void Preparer::line_boundary(Bytes keyword, LineContext context) const {
  if (context == LineContext::Bounded)
    fail(ErrorCode::SourceContext,
         "this starts a new line inside a bounded line", keyword);
}

/*
 * Readers
 */

Node<PlanReader> Preparer::reader(const Reader &reader, LineContext context) {
  // A named reader is prepared as its definition at each use, so the plan
  // can nest deeper than the syntax: count the levels as the parser does
  const Depth depth(depth_);
  size_++;
  switch (reader.kind) {
  case ReaderKind::Int:
  case ReaderKind::BigInt:
  case ReaderKind::Float:
  case ReaderKind::Decimal:
  case ReaderKind::Layouts:
  case ReaderKind::Word:
  case ReaderKind::Rest:
  case ReaderKind::Raw:
    return scalar(reader, context, true);
  case ReaderKind::Conditional:
    return conditional(reader, context);
  case ReaderKind::Keyed:
    return keyed_rows(reader, context);
  case ReaderKind::Named:
    return named(reader, context);
  case ReaderKind::Block: {
    auto plan = make_filled<PlanReader>([&](PlanReader &made) {
      made.kind = PlanReaderKind::Block;
      made.range = reader.range;
    });
    plan->column = add_node(Kind::Record);
    push_scope();
    plan->body = statements(reader.body, {.record = plan->column}, context);
    pop_scope();
    return plan;
  }
  case ReaderKind::Repeat:
    return repeat(reader, context);
  case ReaderKind::Matrix:
    return matrix(reader, context);
  case ReaderKind::Line: {
    line_boundary(reader.range, context);
    auto plan = make_filled<PlanReader>([&](PlanReader &made) {
      made.kind = PlanReaderKind::Line;
      made.range = reader.range;
    });
    plan->element = this->reader(*reader.element, LineContext::Bounded);
    plan->column = plan->element->column;
    return plan;
  }
  case ReaderKind::Pattern:
    return pattern_reader(reader, context);
  case ReaderKind::Vocabulary:
    return vocabulary(reader);
  case ReaderKind::Chars:
    return chars(reader, context);
  case ReaderKind::Choice:
    return choice(reader, context);
  }
  std::unreachable();
}

/// Prepare `one of "a" | "b"`, which reads a token that is one of the
/// words, as a string or, after `as indices from INT`, as the base plus its
/// position
Node<PlanReader> Preparer::vocabulary(const Reader &reader) {
  auto plan = make_filled<PlanReader>([&](PlanReader &made) {
    made.kind = PlanReaderKind::Scalar;
    made.range = reader.range;
    made.scalar = ScalarKind::Vocabulary;
  });
  if (const std::optional<std::size_t> repeated = plan->word_index.assign(
          reader.words, [](const Label &word) { return word.text; }))
    fail(ErrorCode::SourceDuplicate, "this word is already in the vocabulary",
         reader.words[*repeated].range);
  for (const Label &word : reader.words)
    plan->words.push_back(word.text);
  plan->index_base = index_base(reader, plan->words.size());
  plan->column = add_node(plan->index_base ? Kind::Int : Kind::String);
  return plan;
}

/// Prepare `chars`, which reads the rest of a bounded line as an array of
/// one-scalar strings; an alphabet admits only its symbols and may read
/// them as indices
Node<PlanReader> Preparer::chars(const Reader &reader, LineContext context) {
  if (context == LineContext::Unbounded)
    fail(ErrorCode::SourceContext, "this reader needs a bounded line",
         chars_keyword(reader.range));
  auto plan = make_filled<PlanReader>([&](PlanReader &made) {
    made.kind = PlanReaderKind::Chars;
    made.range = reader.range;
  });
  if (const std::optional<std::size_t> repeated = plan->word_index.assign(
          reader.words, [](const Label &symbol) { return symbol.text; }))
    fail(ErrorCode::SourceDuplicate,
         "this character is already in the alphabet",
         reader.words[*repeated].range);
  for (const Label &symbol : reader.words)
    plan->words.push_back(symbol.text);
  const bool alphabet = reader.literal.end > reader.literal.start;
  if (alphabet && plan->words.empty())
    fail(ErrorCode::SourceType, "an alphabet needs at least one character",
         reader.literal);
  plan->index_base = index_base(reader, plan->words.size());
  plan->column = add_node(Kind::Array);
  add_element(plan->column,
              add_node(plan->index_base ? Kind::Int : Kind::String));
  return plan;
}

/// Return the base of `as indices from INT` of `reader`, if it has one,
/// whose last index for `count` words or symbols must be an int
std::optional<std::int64_t> Preparer::index_base(const Reader &reader,
                                                 std::size_t count) const {
  if (!reader.index_base)
    return std::nullopt;
  if (!checked_add(*reader.index_base, static_cast<std::int64_t>(count - 1)))
    fail(ErrorCode::SourceNumber,
         "the last index is outside the signed 64-bit range",
         reader.index_range);
  return reader.index_base;
}

/// Prepare a scalar reader, which writes a column if `stored`
Node<PlanReader> Preparer::scalar(const Reader &reader, LineContext context,
                                  bool stored) {
  auto plan = make_filled<PlanReader>([&](PlanReader &made) {
    made.kind = PlanReaderKind::Scalar;
    made.range = reader.range;
  });
  Kind kind = Kind::String;
  switch (reader.kind) {
  case ReaderKind::Int:
    kind = range(reader, *plan);
    break;
  case ReaderKind::BigInt:
    kind = Kind::BigInt;
    plan->scalar = ScalarKind::BigInt;
    break;
  case ReaderKind::Float:
    kind = Kind::Float;
    plan->scalar = ScalarKind::Float;
    break;
  case ReaderKind::Decimal:
    kind = Kind::Int;
    decimal(reader, *plan);
    break;
  case ReaderKind::Layouts:
    layouts(reader, *plan);
    break;
  case ReaderKind::Word:
    plan->scalar = ScalarKind::Word;
    break;
  default:
    if (context == LineContext::Unbounded)
      fail(ErrorCode::SourceContext, "this reader needs a bounded line",
           reader.range);
    plan->scalar =
        (reader.kind == ReaderKind::Rest) ? ScalarKind::Rest : ScalarKind::Raw;
    break;
  }
  if (stored) {
    plan->column = add_node(kind);
    if (plan->scalar == ScalarKind::Decimal)
      schema_.nodes[plan->column].places = plan->places;
    if (plan->scalar == ScalarKind::Layouts) {
      Seq<LayoutEntry> table = plan->layouts;
      std::ranges::sort(table, {}, &LayoutEntry::word);
      layout_columns_.insert_or_assign(plan->column, std::move(table));
    }
  }
  return plan;
}

/// Prepare the bounds and adjustment of `int` or a numeric range. Its
/// bounds have one type, int, bigint or float, which its values have; only
/// an int reader can subtract.
Kind Preparer::range(const Reader &reader, PlanReader &plan) {
  Typed lower;
  Typed upper;
  if (reader.lower)
    lower = expression(*reader.lower);
  if (reader.upper)
    upper = expression(*reader.upper);
  std::optional<Operand> operand;
  bool mixed = false;
  for (const Typed *bound : {&lower, &upper}) {
    if (!bound->expr)
      continue;
    const std::optional<Operand> type = operand_of(bound->type);
    const bool numeric =
        type && ((*type == Operand::Int) || (*type == Operand::BigInt) ||
                 (*type == Operand::Float));
    if (!numeric || (operand && (*operand != *type)))
      mixed = true;
    operand = type;
  }
  if (mixed)
    fail(ErrorCode::SourceType, "the bounds of a range need one numeric type",
         reader.range);
  const bool floating = operand == Operand::Float;
  const bool bigint = operand == Operand::BigInt;
  plan.scalar = floating ? ScalarKind::Float
                : bigint ? ScalarKind::BigInt
                         : ScalarKind::Int;
  plan.lower = std::move(lower.expr);
  plan.upper = std::move(upper.expr);
  plan.exclusive = reader.exclusive;
  if (reader.adjustment) {
    // An incompatible adjustment selects its keyword
    if (floating || bigint)
      fail(ErrorCode::SourceType, "only an int reader can subtract",
           reader.subtract);
    Typed amount = expression(*reader.adjustment);
    if (!is_integer(amount.type))
      fail(ErrorCode::SourceType, "an adjustment must be an integer",
           reader.subtract);
    plan.subtract = reader.subtract;
    plan.adjustment = std::move(amount.expr);
  }
  return floating ? Kind::Float : bigint ? Kind::BigInt : Kind::Int;
}

/// Prepare `decimal places p`, whose bound bounds the scaled int
void Preparer::decimal(const Reader &reader, PlanReader &plan) {
  plan.scalar = ScalarKind::Decimal;
  const std::string_view digits = spec_.bytes.substr(
      reader.places.start, reader.places.end - reader.places.start);
  int places = 0;
  for (const char digit : digits) {
    places = (places * 10) + (digit - '0');
    if (places > 18)
      break;
  }
  if (places > 18)
    fail(ErrorCode::SourceNumber, "a decimal has 0 through 18 places",
         reader.places);
  plan.places = places;
  const auto bound = [&](const Expr &expr) {
    Typed typed = expression(expr);
    if (!is_integer(typed.type))
      fail(ErrorCode::SourceType, "the bound of a decimal is an int",
           expr.range);
    return std::move(typed.expr);
  };
  if (reader.lower)
    plan.lower = bound(*reader.lower);
  if (reader.upper)
    plan.upper = bound(*reader.upper);
  plan.lower_exclusive = reader.lower_exclusive;
  plan.exclusive = reader.exclusive;
}

/// Prepare `layouts { "W" => order, ... }`, whose words are distinct
void Preparer::layouts(const Reader &reader, PlanReader &plan) const {
  plan.scalar = ScalarKind::Layouts;
  if (const std::optional<std::size_t> repeated =
          plan.word_index.assign(reader.layouts, &LayoutEntry::word))
    fail(ErrorCode::SourceDuplicate, "this word already names a layout",
         reader.layouts[*repeated].range);
  for (const LayoutEntry &entry : reader.layouts)
    plan.layouts.push_back(entry);
}

/// Prepare a use of a named reader
Node<PlanReader> Preparer::named(const Reader &reader, LineContext context) {
  std::size_t at = 0;
  const Entry *entry = lookup(reader.name.text, at);
  if (entry == nullptr)
    fail(ErrorCode::SourceName, "no reader of this name is declared before",
         reader.range);
  if (!entry->definition)
    fail(ErrorCode::SourceType, "a value is not a reader", reader.range);
  return expand(*entry->definition, context);
}

/// Prepare the named reader `definition` for a use in `context`, seeing
/// only what it saw where it was defined
Node<PlanReader> Preparer::expand(std::size_t definition, LineContext context) {
  Seq<std::array<std::size_t, 3>> saved;
  const Definition &seen = definitions_[definition];
  for (std::size_t i = 0; i < scopes_.size(); i++) {
    Scope &scope = scopes_[i];
    const bool before = i < seen.snapshot.size();
    saved.push_back(
        {scope.visible, scope.visible_always, scope.visible_accepted});
    scope.visible = before ? seen.snapshot[i] : 0;
    scope.visible_always = before ? seen.always_snapshot[i] : 0;
    scope.visible_accepted = before ? seen.accepted_snapshot[i] : 0;
  }
  Node<PlanReader> plan = reader(*seen.reader, context);
  for (std::size_t i = 0; i < saved.size(); i++)
    std::tie(scopes_[i].visible, scopes_[i].visible_always,
             scopes_[i].visible_accepted) = saved[i];
  return plan;
}

Node<PlanReader> Preparer::repeat(const Reader &reader, LineContext context) {
  auto plan = make_filled<PlanReader>([&](PlanReader &made) {
    made.kind = PlanReaderKind::Repeat;
    made.range = reader.range;
    made.form = reader.form;
  });
  if (reader.count)
    plan->count = integer(*reader.count, reader.count->range,
                          "a count must be an integer");
  if (reader.count_reader) {
    plan->count_reader = scalar(*reader.count_reader, context, false);
    if (plan->count_reader->scalar != ScalarKind::Int)
      fail(ErrorCode::SourceType, "a count is an int",
           reader.count_reader->range);
  }
  plan->column = add_node(Kind::Array);
  if (reader.index) {
    bindable(*reader.index);
    push_scope();
    bind_value(reader.index->text, {});
    plan->indexed = true;
  }
  plan->element = this->reader(*reader.element, context);
  if (reader.index)
    pop_scope();
  schema_.nodes[plan->column].children.push_back(plan->element->column);
  schema_.nodes[plan->element->column].parent = plan->column;
  finish_repeat(reader, *plan, context);
  return plan;
}

/// Prepare what ends the repetition `plan`, whose element is prepared
void Preparer::finish_repeat(const Reader &reader, PlanReader &plan,
                             LineContext context) const {
  const PlanReader &element = *plan.element;
  switch (reader.form) {
  case RepeatForm::Count:
  case RepeatForm::CountRange:
    break;
  case RepeatForm::Open: {
    plan.delimiter = reader.range;
    if ((element.kind == PlanReaderKind::Chars) ||
        ((element.kind == PlanReaderKind::Scalar) &&
         ((element.scalar == ScalarKind::Rest) ||
          (element.scalar == ScalarKind::Raw))))
      fail(ErrorCode::SourceContext,
           "an open repetition cannot read the whole line",
           (element.kind == PlanReaderKind::Chars)
               ? chars_keyword(element.range)
               : element.range);
    const std::optional<Start> start = start_of(element);
    if (!start)
      fail(ErrorCode::SourceContext,
           "an open repetition needs an element that reads input",
           reader.range);
    plan.start = start->mode;
    plan.start_keyword = start->keyword;
    break;
  }
  case RepeatForm::UntilBlank:
  case RepeatForm::UntilBlankOrEof:
  case RepeatForm::UntilSentinel:
    until(reader, plan, context);
    break;
  }
}

/// Prepare `matrix[r, c] T`, whose cells T reads as ints, decimals or
/// floats, whose `strict` or `wrapped` rows start new lines, and whose
/// `layout` names the order of its cells
Node<PlanReader> Preparer::matrix(const Reader &reader, LineContext context) {
  auto plan = make_filled<PlanReader>([&](PlanReader &made) {
    made.kind = PlanReaderKind::Matrix;
    made.range = reader.range;
    made.boundary = reader.boundary;
    made.boundary_keyword = reader.boundary_keyword;
  });
  plan->row_count = integer(*reader.row_count, reader.row_count->range);
  plan->column_count =
      integer(*reader.column_count, reader.column_count->range);
  if (reader.layout)
    layout(reader, *plan);
  if (reader.boundary != RowBoundary::Free)
    line_boundary(reader.boundary_keyword, context);
  plan->column = add_node(Kind::Matrix);
  plan->element = this->reader(*reader.element, context);
  const PlanReader &cell = *plan->element;
  const bool numeric = (cell.kind == PlanReaderKind::Scalar) &&
                       ((cell.scalar == ScalarKind::Int) ||
                        (cell.scalar == ScalarKind::BigInt) ||
                        (cell.scalar == ScalarKind::Decimal) ||
                        (cell.scalar == ScalarKind::Float));
  if (!numeric)
    fail(ErrorCode::SourceType,
         "a matrix reads int, bigint, decimal or float cells", cell.range);
  schema_.nodes[plan->column].children.push_back(cell.column);
  schema_.nodes[cell.column].parent = plan->column;
  return plan;
}

/// Return the columns of the values that `steps` select from those of the
/// column `node`: one in each arm that has a member
Seq<std::size_t> Preparer::columns_at(std::size_t node,
                                      const Seq<PlanPathStep> &steps) const {
  Seq<std::size_t> columns{node};
  for (const PlanPathStep &step : steps) {
    Seq<std::size_t> below;
    for (const std::size_t at : columns) {
      const Seq<std::size_t> &children = this->node(at).children;
      switch (step.kind) {
      case PathStepKind::Subscript:
        below.push_back(children.front());
        break;
      case PathStepKind::Field:
        below.push_back(children[step.field]);
        break;
      case PathStepKind::Member:
        for (const auto &[arm, field] : *step.arms)
          below.push_back(this->node(children[arm]).children[field]);
        break;
      }
    }
    columns = std::move(below);
  }
  return columns;
}

/// Prepare `layout path`, which names a present string that layouts readers
/// of one table read: a field, or a value of one through its fields, its
/// elements and the members of its variants
void Preparer::layout(const Reader &reader, PlanReader &plan) {
  const Expr &selector = *reader.layout;
  Typed typed = expression(selector);
  if (!typed.type.layers.empty() || !is_string(typed.type))
    fail(ErrorCode::SourceType, "a layout needs a present string",
         selector.range);
  const Seq<LayoutEntry> *table = nullptr;
  const Entry *entry = (typed.expr->kind == PlanExprKind::Path)
                           ? entry_at(typed.expr->level, typed.expr->slot)
                           : nullptr;
  // A copy has columns of its own, which no layouts reader reads
  if ((entry != nullptr) && (entry->record != no_node)) {
    bool one = true;
    for (const std::size_t column :
         columns_at(entry->type.node, typed.expr->steps)) {
      const auto read = layout_columns_.find(column);
      one = one && (read != layout_columns_.end()) &&
            ((table == nullptr) || (*table == read->second));
      if (!one)
        break;
      table = &read->second;
    }
    if (!one)
      table = nullptr;
  }
  if (table == nullptr)
    fail(ErrorCode::SourceType,
         "a layout needs a field read by one layouts reader", selector.range);
  plan.layouts = *table;
  static_cast<void>(plan.word_index.assign(plan.layouts, &LayoutEntry::word));
  plan.layout = std::move(typed.expr);
  plan.layout_keyword = reader.layout_keyword;
}

/// Prepare `keyed n by key from base line { key: int, ... }`: n lines, each
/// a record placed at its key minus the base. Each row is read into a
/// record column of its own and moved into place when all are read.
Node<PlanReader> Preparer::keyed_rows(const Reader &reader,
                                      LineContext context) {
  line_boundary(reader.line_keyword, context);
  auto plan = make_filled<PlanReader>([&](PlanReader &made) {
    made.kind = PlanReaderKind::Keyed;
    made.range = reader.range;
    made.start = StartMode::Line;
    made.start_keyword = reader.line_keyword;
    made.keyword = reader.keyword;
    made.base = reader.base;
  });
  plan->count = integer(*reader.count, reader.count->range);
  plan->column = add_node(Kind::Array);
  plan->element = this->reader(*reader.element, LineContext::Bounded);
  const PlanReader &row = *plan->element;
  const std::size_t record = row.column;
  const PlanStmt *first = row.body.empty() ? nullptr : row.body.front().get();
  const bool reads_key =
      (first != nullptr) && (first->kind == PlanStmtKind::Read) &&
      (first->name == reader.key.text) && !node(record).names.empty() &&
      (node(record).names.front() == reader.key.text) &&
      (first->reader->kind == PlanReaderKind::Scalar) &&
      (first->reader->scalar == ScalarKind::Int);
  if (!reads_key)
    fail(ErrorCode::SourceType,
         "the first field of a keyed row must read this int key",
         reader.key.range);
  // The rows move with their inputs
  schema_.nodes[record].parent = plan->column;
  keep_tree(record);
  add_element(plan->column, copy_node(record, false));
  kept_[plan->column] = true;
  return plan;
}

/// Check and prepare the `until` form of the repetition `reader`
void Preparer::until(const Reader &reader, PlanReader &plan,
                     LineContext context) const {
  plan.delimiter = reader.until;
  const PlanReader &element = *plan.element;
  if (reader.form != RepeatForm::UntilSentinel) {
    if (input_.ignore_blank_lines || (context == LineContext::Bounded))
      fail(ErrorCode::SourceContext, "a blank line cannot delimit here",
           reader.until);
    const std::optional<Start> start = start_of(element);
    if (!start || (start->mode != StartMode::Line))
      fail(ErrorCode::SourceContext,
           "a blank-delimited repetition reads whole lines", reader.until);
    return;
  }
  const Expr &sentinel = *reader.sentinel;
  const ScalarKind scalar = (sentinel.kind == ExprKind::Int) ? ScalarKind::Int
                            : (sentinel.kind == ExprKind::BigInt)
                                ? ScalarKind::BigInt
                                : ScalarKind::Word;
  if ((element.kind != PlanReaderKind::Scalar) || (element.scalar != scalar))
    fail(ErrorCode::SourceType,
         "the sentinel does not match the element reader", element.range);
  plan.sentinel = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.kind = (scalar == ScalarKind::Int)      ? PlanExprKind::Int
                : (scalar == ScalarKind::BigInt) ? PlanExprKind::BigInt
                                                 : PlanExprKind::String;
    made.range = sentinel.range;
    made.value = sentinel.value;
    made.text = sentinel.text;
  });
}

/// Prepare the record of the captures of a line pattern
Node<PlanReader> Preparer::pattern_reader(const Reader &reader,
                                          LineContext context) {
  line_boundary(reader.range, context);
  auto plan = make_filled<PlanReader>([&](PlanReader &made) {
    made.kind = PlanReaderKind::Pattern;
    made.range = reader.range;
    made.literal = reader.literal;
  });
  plan->column = add_node(Kind::Record);
  push_scope();
  plan->parts = pattern(reader.parts, reader.literal, {.record = plan->column});
  pop_scope();
  return plan;
}

/// Prepare the parts `parts` of the pattern at `literal`, whose captures
/// declare fields of the record of `target` and bind them in the innermost
/// scope
Seq<PlanPatternPart> Preparer::pattern(const Seq<PatternPart> &parts,
                                       Bytes literal, const Target &target) {
  Seq<PlanPatternPart> plans;
  for (const PatternPart &part : parts) {
    PlanPatternPart plan{
        .kind = part.kind, .text = part.text, .optional = part.optional};
    if (part.kind == PatternPartKind::Capture) {
      const bool discarded = part.name.text == "_";
      if (!discarded)
        declarable(part.name, target);
      plan.reader = this->reader(*part.reader, LineContext::Bounded);
      const PlanReader &capture = *plan.reader;
      if (capture.kind == PlanReaderKind::Choice)
        fail(ErrorCode::SourceType, "a capture cannot read a choice",
             part.reader->range);
      // A named reader of another form selects its name
      if ((capture.kind != PlanReaderKind::Scalar) ||
          (capture.scalar == ScalarKind::Raw))
        fail(ErrorCode::SourceType,
             "a capture reads one token or the rest of the line",
             part.reader->range);
      if (discarded) {
        schema_.nodes[capture.column].parent = target.record;
      } else {
        plan.name = part.name.text;
        declare_field(part.name.text, target.record, capture.column);
      }
    }
    plans.push_back(std::move(plan));
  }
  for (std::size_t i = 0; i + 1 < plans.size(); i++)
    if ((plans[i].kind == PatternPartKind::Capture) &&
        (plans[i].reader->scalar == ScalarKind::Rest))
      fail(ErrorCode::SourcePattern,
           "only the last capture can read the rest of the line", literal);
  return plans;
}

Plan prepare(const SpecSyntax &syntax, std::span<const Library> libraries,
             const Text &spec) {
  if (!syntax.deferred)
    return Preparer(libraries, spec).plan(syntax);
  // A library's own error has no place among the errors of the reader spec
  std::optional<Preparer> preparer;
  try {
    preparer.emplace(libraries, spec);
  } catch (const Error &) {
    throw Error(*syntax.deferred);
  }
  try {
    static_cast<void>(preparer->plan(syntax));
  } catch (const Error &error) {
    if (preparer->place(error) < syntax.deferred->spec_span()->start)
      throw;
  }
  throw Error(*syntax.deferred);
}

} // namespace iris::detail
