#include "preparer.hpp"

#include <algorithm>
#include <string_view>
#include <utility>

namespace iris::detail {

namespace {

/// Return `type` without its outer optional layer: the type of the value
/// that a use demands
Type demanded(Type type) {
  if (!type.layers.empty() && (type.layers.front() == Layer::Optional))
    type.layers.erase(type.layers.begin());
  return type;
}

/// Append `layer` to `layers`; an optional optional value is one optional
/// value
void add_layer(Seq<Layer> &layers, Layer layer) {
  if ((layer != Layer::Optional) || layers.empty() ||
      (layers.back() != Layer::Optional))
    layers.push_back(layer);
}

/// Return the facts of a comparison, which demands its operands
Facts compared(const Typed &left, const Typed &right) {
  Facts facts;
  for (const Typed *operand : {&left, &right})
    if (operand->direct)
      facts.when_true.push_back(*operand->direct);
  facts.when_false = facts.when_true;
  return facts;
}

} // namespace

/*
 * Types
 */

Type Preparer::node_type(std::size_t node) const {
  Type type{.node = node};
  if (this->node(node).may_be_absent)
    type.layers.push_back(Layer::Optional);
  return type;
}

bool Preparer::is_kind(const Type &type, Kind kind) const {
  const Type value = demanded(type);
  return !value.boolean && !value.string && !value.floating &&
         value.layers.empty() && (value.node != no_node) &&
         (node(value.node).kind == kind);
}

bool Preparer::is_integer(const Type &type) const {
  const Type value = demanded(type);
  return !value.boolean && !value.string && !value.floating &&
         value.layers.empty() &&
         ((value.node == no_node) || (node(value.node).kind == Kind::Int));
}

bool Preparer::is_float(const Type &type) const {
  return type.floating || is_kind(type, Kind::Float);
}

bool Preparer::is_string(const Type &type) const {
  return type.string || is_kind(type, Kind::String);
}

std::optional<Operand> Preparer::operand_of(const Type &type) const {
  if (type.boolean)
    return Operand::Bool;
  if (is_integer(type))
    return Operand::Int;
  if (is_float(type))
    return Operand::Float;
  if (is_string(type))
    return Operand::String;
  return std::nullopt;
}

std::optional<Type> Preparer::element_type(const Type &type) const {
  Type value = demanded(type);
  if (value.boolean || value.string || value.floating ||
      (value.node == no_node))
    return std::nullopt;
  if (!value.layers.empty()) {
    value.layers.erase(value.layers.begin());
    return value;
  }
  if (node(value.node).kind != Kind::Array)
    return std::nullopt;
  return node_type(node(value.node).children.front());
}

Node<PlanExpr> Preparer::integer(const Expr &expr, Bytes range) {
  Typed typed = expression(expr);
  if (!is_integer(typed.type))
    fail(ErrorCode::SourceType, "an integer is needed here", range);
  return std::move(typed.expr);
}

Typed Preparer::condition(const Expr &expr) {
  Typed typed = expression(expr);
  if (!typed.type.boolean)
    fail(ErrorCode::SourceType, "a condition must be a boolean", expr.range);
  return typed;
}

void Preparer::narrow(const Facts &facts, const Target &target) {
  for (const FactPath &path : facts.when_true) {
    const Entry *entry = entry_at(path.level, path.slot);
    if ((entry != nullptr) && (entry->record == target.record))
      require_present(schema_, node(entry->record).children[entry->field],
                      path.steps);
  }
}

/*
 * Expressions
 */

Typed Preparer::expression(const Expr &expr) {
  size_++;
  auto plan = make_node<PlanExpr>(PlanExpr{.range = expr.range, .op = expr.op});
  switch (expr.kind) {
  case ExprKind::Int:
    plan->kind = PlanExprKind::Int;
    plan->value = expr.value;
    return {.expr = std::move(plan)};
  case ExprKind::Float:
    plan->kind = PlanExprKind::Float;
    plan->number = expr.number;
    return {.expr = std::move(plan), .type = {.floating = true}};
  case ExprKind::String:
    plan->kind = PlanExprKind::String;
    plan->text = expr.text;
    return {.expr = std::move(plan), .type = {.string = true}};
  case ExprKind::Bool:
    plan->kind = PlanExprKind::Bool;
    plan->truth = expr.truth;
    return {.expr = std::move(plan), .type = {.boolean = true}};
  case ExprKind::Path:
    return path(expr);
  case ExprKind::Negate:
    return negation(expr);
  case ExprKind::Not: {
    plan->kind = PlanExprKind::Not;
    Typed operand = expression(*expr.left);
    if (!operand.type.boolean)
      fail(ErrorCode::SourceType, "`!` needs a boolean", expr.left->range);
    plan->left = std::move(operand.expr);
    return {.expr = std::move(plan),
            .type = {.boolean = true},
            .facts = negated(std::move(operand.facts))};
  }
  case ExprKind::Arithmetic:
    return arithmetic(expr);
  case ExprKind::Compare:
  case ExprKind::Logical:
    return operation(expr);
  case ExprKind::Call:
    return call(expr);
  }
  std::unreachable();
}

/// Prepare `-e` on an int or a float
Typed Preparer::negation(const Expr &expr) {
  auto plan = make_node<PlanExpr>(PlanExpr{
      .kind = PlanExprKind::Negate, .range = expr.range, .op = expr.op});
  Typed operand = expression(*expr.left);
  const bool floating = is_float(operand.type);
  if (!floating && !is_integer(operand.type))
    fail(ErrorCode::SourceType, "`-` needs an int or a float",
         expr.left->range);
  plan->operand = floating ? Operand::Float : Operand::Int;
  plan->left = std::move(operand.expr);
  return {.expr = std::move(plan), .type = {.floating = floating}};
}

/// Prepare an arithmetic operation on two ints or two floats; the
/// remainder takes ints only
Typed Preparer::arithmetic(const Expr &expr) {
  auto plan = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Arithmetic,
                                           .range = expr.range,
                                           .arithmetic = expr.arithmetic,
                                           .op = expr.op});
  Typed left = expression(*expr.left);
  Typed right = expression(*expr.right);
  const std::optional<Operand> operand = operand_of(left.type);
  const bool floating = operand == Operand::Float;
  const bool numeric = (operand == Operand::Int) ||
                       (floating && (expr.arithmetic != Arithmetic::Remainder));
  if (!numeric || (operand_of(right.type) != operand))
    fail(ErrorCode::SourceType,
         (floating && (expr.arithmetic == Arithmetic::Remainder))
             ? "the remainder needs two ints"
             : "arithmetic needs two ints or two floats",
         expr.op);
  plan->operand = *operand;
  plan->left = std::move(left.expr);
  plan->right = std::move(right.expr);
  return {.expr = std::move(plan), .type = {.floating = floating}};
}

/// Prepare a comparison or a logical operation
Typed Preparer::operation(const Expr &expr) {
  auto plan = make_node<PlanExpr>(PlanExpr{.range = expr.range,
                                           .comparison = expr.comparison,
                                           .logical = expr.logical,
                                           .op = expr.op});
  Typed left = expression(*expr.left);
  Typed right = expression(*expr.right);
  Facts facts;
  if (expr.kind == ExprKind::Compare) {
    plan->kind = PlanExprKind::Compare;
    // Booleans have equality, and the other scalars an order too
    const std::optional<Operand> operand = operand_of(left.type);
    const bool equality = (expr.comparison == Comparison::Equal) ||
                          (expr.comparison == Comparison::NotEqual);
    if (!operand || (operand_of(right.type) != operand) ||
        ((*operand == Operand::Bool) && !equality))
      fail(ErrorCode::SourceType, "a comparison needs two scalars of one type",
           expr.op);
    plan->operand = *operand;
    facts = compared(left, right);
  } else {
    plan->kind = PlanExprKind::Logical;
    if (!left.type.boolean || !right.type.boolean)
      fail(ErrorCode::SourceType, "a logical operator needs two booleans",
           expr.op);
    facts = (expr.logical == Logical::And)
                ? conjunction(left.facts, right.facts)
                : disjunction(left.facts, right.facts);
  }
  plan->left = std::move(left.expr);
  plan->right = std::move(right.expr);
  return {.expr = std::move(plan),
          .type = {.boolean = true},
          .facts = std::move(facts)};
}

/// Prepare a call: a function of an array or string, `present`, `flatten`
/// or a quantifier
Typed Preparer::call(const Expr &expr) {
  // The parser gives every quantifier its binder
  if (expr.binder)
    return quantifier(expr, *expr.binder);
  Typed arg = expression(*expr.left);
  switch (expr.function) {
  case Function::Present: {
    auto plan = make_node<PlanExpr>(PlanExpr{
        .kind = PlanExprKind::Present, .range = expr.range, .op = expr.op});
    plan->left = std::move(arg.expr);
    Typed typed{.expr = std::move(plan), .type = {.boolean = true}};
    if (arg.direct)
      typed.facts.when_true.push_back(std::move(*arg.direct));
    return typed;
  }
  case Function::Flatten:
    return flatten(expr, std::move(arg));
  case Function::Floor:
  case Function::Ceil:
  case Function::Round:
    return rounding(expr, std::move(arg));
  default:
    return aggregate(expr, std::move(arg));
  }
}

/// Prepare `floor`, `ceil` or `round` of a float, an int
Typed Preparer::rounding(const Expr &expr, Typed arg) {
  if (!is_float(arg.type))
    fail(ErrorCode::SourceType, "rounding needs a float", expr.left->range);
  auto plan = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Round,
                                           .range = expr.range,
                                           .function = expr.function,
                                           .op = expr.op});
  plan->left = std::move(arg.expr);
  return {.expr = std::move(plan)};
}

/// Prepare `size`, `sum`, `min`, `max` or `distinct`. Each but `size` of a
/// string takes the elements of one array level.
Typed Preparer::aggregate(const Expr &expr, Typed arg) {
  auto plan = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Aggregate,
                                           .range = expr.range,
                                           .function = expr.function,
                                           .op = expr.op});
  if ((expr.function == Function::Size) && is_string(arg.type)) {
    plan->kind = PlanExprKind::Length;
    plan->left = std::move(arg.expr);
    return {.expr = std::move(plan)};
  }
  if (is_kind(arg.type, Kind::Matrix))
    throw unsupported("a function of a matrix", "v1-034", spec_, expr.op);
  const std::optional<Type> element = element_type(arg.type);
  if (!element)
    fail(ErrorCode::SourceType, "the function needs an array", expr.op);
  // A sum takes numbers, and the others scalars of any order
  const std::optional<Operand> operand = operand_of(*element);
  if (expr.function != Function::Size) {
    const bool numeric =
        (operand == Operand::Int) || (operand == Operand::Float);
    const bool ordered = numeric || (operand == Operand::String);
    if ((expr.function == Function::Sum) ? !numeric : !ordered)
      fail(ErrorCode::SourceType,
           (expr.function == Function::Sum)
               ? "the function needs an array of numbers"
               : "the function needs an array of scalars",
           expr.op);
    plan->operand = *operand;
  }
  plan->left = std::move(arg.expr);
  switch (expr.function) {
  case Function::Min:
  case Function::Max:
    // The value is the first least or greatest element
    return {.expr = std::move(plan), .type = demanded(*element)};
  case Function::Distinct:
    return {.expr = std::move(plan), .type = {.boolean = true}};
  case Function::Sum: {
    // A sum is computed, so a decimal sum has no places
    const bool floating = operand == Operand::Float;
    return {.expr = std::move(plan), .type = {.floating = floating}};
  }
  default:
    return {.expr = std::move(plan)};
  }
}

/// Prepare `flatten(a)`, which removes one layer from the elements of `a`:
/// the absent ones of optional values, or the inner arrays
Typed Preparer::flatten(const Expr &expr, Typed arg) {
  if (is_kind(arg.type, Kind::Matrix))
    throw unsupported("a function of a matrix", "v1-034", spec_, expr.op);
  const std::optional<Type> element = element_type(arg.type);
  if (!element)
    fail(ErrorCode::SourceType,
         "flatten needs an array of optional values or of arrays", expr.op);
  auto plan = make_node<PlanExpr>(PlanExpr{
      .kind = PlanExprKind::Flatten, .range = expr.range, .op = expr.op});
  Type type;
  if (!element->layers.empty() &&
      (element->layers.front() == Layer::Optional)) {
    plan->layer = Layer::Optional;
    type = demanded(*element);
  } else if (is_kind(*element, Kind::Matrix)) {
    throw unsupported("a function of a matrix", "v1-034", spec_, expr.op);
  } else if (std::optional<Type> inner = element_type(*element)) {
    plan->layer = Layer::Array;
    type = std::move(*inner);
  } else {
    fail(ErrorCode::SourceType,
         "flatten needs an array of optional values or of arrays", expr.op);
  }
  type.layers.insert(type.layers.begin(), Layer::Array);
  plan->left = std::move(arg.expr);
  return {.expr = std::move(plan), .type = std::move(type)};
}

/// Prepare `all(x in a [where p]: q)` or the same with `any`, which binds
/// `binder` x to each element of a in a scope of its own
Typed Preparer::quantifier(const Expr &expr, const Name &binder) {
  Typed source = expression(*expr.left);
  if (is_kind(source.type, Kind::Matrix))
    throw unsupported("a function of a matrix", "v1-034", spec_, expr.op);
  const std::optional<Type> element = element_type(source.type);
  if (!element)
    fail(ErrorCode::SourceType, "a quantifier needs an array",
         expr.left->range);
  bindable(binder);
  push_scope();
  auto plan = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Quantifier,
                                           .range = expr.range,
                                           .level = level(),
                                           .function = expr.function,
                                           .op = expr.op});
  bind_value(binder.text, *element);
  if (expr.filter)
    plan->filter = condition(*expr.filter).expr;
  Typed body = condition(*expr.right);
  pop_scope();
  Facts facts;
  if ((expr.function == Function::All) && !expr.filter && source.direct)
    facts = lifted(*source.direct, body.facts, plan->level);
  plan->left = std::move(source.expr);
  plan->right = std::move(body.expr);
  return {.expr = std::move(plan),
          .type = {.boolean = true},
          .facts = std::move(facts)};
}

Typed Preparer::path(const Expr &expr) {
  std::size_t level = 0;
  const Entry *entry = lookup(expr.head.text, level);
  if (entry == nullptr)
    return qualified(expr);
  if (entry->definition)
    fail(ErrorCode::SourceType, "a reader is not a value", expr.head.range);
  if (collecting_ > 0)
    uses_.push_back(
        {.level = level, .slot = entry->slot, .range = expr.head.range});
  auto plan = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Path,
                                           .range = expr.range,
                                           .level = level,
                                           .slot = entry->slot});
  Typed typed{.type = entry->type,
              .direct = entry->alias.value_or(
                  FactPath{.level = level, .slot = entry->slot})};
  if (entry->test && expr.steps.empty())
    typed.facts = *entry->test;
  Type &type = typed.type;
  // The values a path selects can locate a failure
  if (type.node != no_node)
    keep(type.node);
  std::size_t end = expr.head.range.end;
  for (const PathStep &step : expr.steps) {
    if (step.subscript) {
      if (is_kind(type, Kind::Matrix))
        throw unsupported("indexing a matrix", "v1-034", spec_, step.range);
      std::optional<Type> element = element_type(type);
      if (!element)
        fail(ErrorCode::SourceType, "only an array can be indexed", step.range);
      plan->steps.push_back(
          {.kind = PathStepKind::Subscript,
           .subscript = integer(*step.subscript, step.subscript->range),
           .range = step.range,
           .base = {.start = expr.range.start, .end = end}});
      type = std::move(*element);
      typed.direct.reset();
    } else {
      const std::size_t field = field_step(type, step);
      plan->steps.push_back({.kind = PathStepKind::Field, .field = field});
      // A projection through an array names no fixed field path
      if (std::ranges::find(type.layers, Layer::Array) != type.layers.end())
        typed.direct.reset();
      else if (typed.direct)
        typed.direct->steps.push_back({.field = field});
    }
    end = step.range.end;
  }
  typed.expr = std::move(plan);
  return typed;
}

/// Replace `type` by the type of its field `step`: through optional values
/// an optional field, and through arrays an array of the field of each
/// element. Return the index of the field in its record.
std::size_t Preparer::field_step(Type &type, const PathStep &step) {
  if (type.boolean || type.string || (type.node == no_node))
    fail(ErrorCode::SourceType, "a scalar has no fields", step.range);
  Seq<Layer> layers = type.layers;
  std::size_t at = type.node;
  while (node(at).kind == Kind::Array) {
    add_layer(layers, Layer::Array);
    at = node(at).children.front();
    if (node(at).may_be_absent)
      add_layer(layers, Layer::Optional);
  }
  const SchemaNode &record = node(at);
  if (record.kind != Kind::Record)
    fail(ErrorCode::SourceType, "a scalar has no fields", step.range);
  const auto it = std::ranges::find(record.names, step.field.text);
  if (it == record.names.end())
    fail(ErrorCode::SourceName, "the record has no such field", step.range);
  const auto field = static_cast<std::size_t>(it - record.names.begin());
  const std::size_t child = record.children[field];
  if (node(child).may_be_absent)
    add_layer(layers, Layer::Optional);
  type = {.layers = std::move(layers), .node = child};
  keep(child);
  return field;
}

/// Resolve the path `expr`, whose first name is no binding, as a library
/// constant
Typed Preparer::qualified(const Expr &expr) {
  const Seq<PathStep> &steps = expr.steps;
  if (steps.empty() || steps.front().subscript)
    fail(ErrorCode::SourceName, "no such name is declared before this",
         expr.head.range);
  const Namespace *library = find_namespace(expr.head.text);
  if (library == nullptr)
    fail(ErrorCode::SourceLibrary, "no library has this namespace",
         expr.head.range);
  const Name &member = steps.front().field;
  const auto it =
      std::ranges::find(library->constants, std::string_view(member.text),
                        &Library::Constant::name);
  if (it == library->constants.end()) {
    if ((library->name == "iris") &&
        ((member.text == "min_float") || (member.text == "max_float")))
      throw unsupported("a float constant", "v1-035", spec_, member.range);
    fail(ErrorCode::SourceLibrary, "the library has no such constant",
         member.range);
  }
  if (steps.size() > 1)
    fail(ErrorCode::SourceType, "an integer has no fields", steps[1].range);
  return {.expr = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Int,
                                               .range = expr.range,
                                               .value = it->value})};
}

} // namespace iris::detail
