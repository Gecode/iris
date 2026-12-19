#include "preparer.hpp"

#include <algorithm>
#include <iterator>
#include <span>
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
  return !value.boolean && !value.string && !value.floating && !value.bigint &&
         value.layers.empty() && (value.node != no_node) &&
         (node(value.node).kind == kind);
}

bool Preparer::is_integer(const Type &type) const {
  const Type value = demanded(type);
  return !value.boolean && !value.string && !value.floating && !value.bigint &&
         value.layers.empty() &&
         ((value.node == no_node) || (node(value.node).kind == Kind::Int));
}

bool Preparer::is_float(const Type &type) const {
  return type.floating || is_kind(type, Kind::Float);
}

bool Preparer::is_bigint(const Type &type) const {
  return type.bigint || is_kind(type, Kind::BigInt);
}

bool Preparer::is_boolean(const Type &type) const {
  return type.boolean || is_kind(type, Kind::Bool);
}

bool Preparer::is_string(const Type &type) const {
  return type.string || is_kind(type, Kind::String);
}

std::optional<Operand> Preparer::operand_of(const Type &type) const {
  if (is_boolean(type))
    return Operand::Bool;
  if (is_integer(type))
    return Operand::Int;
  if (is_bigint(type))
    return Operand::BigInt;
  if (is_float(type))
    return Operand::Float;
  if (is_string(type))
    return Operand::String;
  return std::nullopt;
}

std::optional<Type> Preparer::element_type(const Type &type) const {
  Type value = demanded(type);
  if (value.boolean || value.string || value.floating || value.bigint ||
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
  if (!is_boolean(typed.type))
    fail(ErrorCode::SourceType, "a condition must be a boolean", expr.range);
  return typed;
}

void Preparer::assume(Seq<FactPath> tags) {
  Seq<FactPath> &assumed = scopes_.back().tags;
  assumed.insert(assumed.end(), std::make_move_iterator(tags.begin()),
                 std::make_move_iterator(tags.end()));
}

std::optional<std::size_t> Preparer::known_tag(const FactPath &path) const {
  for (const Scope &scope : scopes_) {
    const std::size_t visible = std::min(scope.visible_tags, scope.tags.size());
    for (const FactPath &fact : std::span(scope.tags).first(visible)) {
      if ((fact.level != path.level) || (fact.slot != path.slot) ||
          (fact.steps.size() != path.steps.size() + 1) || !fact.is_tag())
        continue;
      if (std::ranges::equal(std::span(fact.steps).first(path.steps.size()),
                             path.steps))
        return fact.steps.back().field;
    }
  }
  return std::nullopt;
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
  case ExprKind::BigInt:
    plan->kind = PlanExprKind::BigInt;
    plan->text = expr.text;
    return {.expr = std::move(plan), .type = {.bigint = true}};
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
    if (!is_boolean(operand.type))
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
  case ExprKind::TagTest:
    return tag_test(expr);
  }
  std::unreachable();
}

/// Prepare `-e` on an int, a bigint or a float
Typed Preparer::negation(const Expr &expr) {
  auto plan = make_node<PlanExpr>(PlanExpr{
      .kind = PlanExprKind::Negate, .range = expr.range, .op = expr.op});
  Typed operand = expression(*expr.left);
  const std::optional<Operand> type = operand_of(operand.type);
  if ((type != Operand::Int) && (type != Operand::BigInt) &&
      (type != Operand::Float))
    fail(ErrorCode::SourceType, "`-` needs an int, a bigint or a float",
         expr.left->range);
  plan->operand = *type;
  plan->left = std::move(operand.expr);
  return {.expr = std::move(plan),
          .type = {.floating = type == Operand::Float,
                   .bigint = type == Operand::BigInt}};
}

/// Prepare an arithmetic operation on two ints or two floats, or the sum
/// or difference of two bigints; the remainder takes ints only
Typed Preparer::arithmetic(const Expr &expr) {
  auto plan = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Arithmetic,
                                           .range = expr.range,
                                           .arithmetic = expr.arithmetic,
                                           .op = expr.op});
  Typed left = expression(*expr.left);
  Typed right = expression(*expr.right);
  const std::optional<Operand> operand = operand_of(left.type);
  const bool floating = operand == Operand::Float;
  const bool bigint = operand == Operand::BigInt;
  const bool additive = (expr.arithmetic == Arithmetic::Add) ||
                        (expr.arithmetic == Arithmetic::Subtract);
  const bool numeric =
      (operand == Operand::Int) ||
      (floating && (expr.arithmetic != Arithmetic::Remainder)) ||
      (bigint && additive);
  if (!numeric || (operand_of(right.type) != operand))
    fail(ErrorCode::SourceType,
         (floating && (expr.arithmetic == Arithmetic::Remainder))
             ? "the remainder needs two ints"
         : bigint ? "bigints take only `+` and `-` with another bigint"
                  : "arithmetic needs two ints or two floats",
         expr.op);
  plan->operand = *operand;
  plan->left = std::move(left.expr);
  plan->right = std::move(right.expr);
  return {.expr = std::move(plan),
          .type = {.floating = floating, .bigint = bigint}};
}

/// Prepare a comparison or a logical operation
Typed Preparer::operation(const Expr &expr) {
  auto plan = make_node<PlanExpr>(PlanExpr{.range = expr.range,
                                           .comparison = expr.comparison,
                                           .logical = expr.logical,
                                           .op = expr.op});
  Typed left = expression(*expr.left);
  // The right operand of `a && b` is evaluated only where a holds, and of
  // `a || b` only where it fails, so it sees the tags that establishes
  const std::size_t kept = assumptions();
  if (expr.kind == ExprKind::Logical)
    assume(tag_facts(left.facts, expr.logical == Logical::And));
  Typed right = expression(*expr.right);
  forget(kept);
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
    if (!is_boolean(left.type) || !is_boolean(right.type))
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
    throw unsupported("a function of a matrix", "v1-035", spec_, expr.op);
  const std::optional<Type> element = element_type(arg.type);
  if (!element)
    fail(ErrorCode::SourceType, "the function needs an array", expr.op);
  // A sum takes numbers, `min` and `max` scalars of an order, and
  // `distinct` any scalars
  const std::optional<Operand> operand = operand_of(*element);
  if (expr.function != Function::Size) {
    const bool numeric = (operand == Operand::Int) ||
                         (operand == Operand::BigInt) ||
                         (operand == Operand::Float);
    const bool ordered = numeric || (operand == Operand::String);
    const bool takes = (expr.function == Function::Sum) ? numeric
                       : (expr.function == Function::Distinct)
                           ? operand.has_value()
                           : ordered;
    if (!takes)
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
  case Function::Sum:
    // A sum is computed, so a decimal sum has no places
    return {.expr = std::move(plan),
            .type = {.floating = operand == Operand::Float,
                     .bigint = operand == Operand::BigInt}};
  default:
    return {.expr = std::move(plan)};
  }
}

/// Prepare `flatten(a)`, which removes one layer from the elements of `a`:
/// the absent ones of optional values, or the inner arrays
Typed Preparer::flatten(const Expr &expr, Typed arg) {
  if (is_kind(arg.type, Kind::Matrix))
    throw unsupported("a function of a matrix", "v1-035", spec_, expr.op);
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
    throw unsupported("a function of a matrix", "v1-035", spec_, expr.op);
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

/// Prepare `all(x in a [where p]: q)` or the same with `any`, or the sum
/// `sum(x in a [where p]: e)` of a number, which binds `binder` x to each
/// element of a in a scope of its own, or to each row of a matrix a as an
/// array of its cells. The condition or term sees the tags that the filter
/// establishes.
Typed Preparer::quantifier(const Expr &expr, const Name &binder) {
  Typed source = expression(*expr.left);
  std::optional<Type> element = element_type(source.type);
  if (is_kind(source.type, Kind::Matrix))
    element = Type{.layers = {Layer::Array},
                   .node = node(demanded(source.type).node).children.front()};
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
  if (expr.filter) {
    Typed filter = condition(*expr.filter);
    assume(tag_facts(filter.facts, true));
    plan->filter = std::move(filter.expr);
  }
  const bool summation = expr.function == Function::Sum;
  Typed body = summation ? expression(*expr.right) : condition(*expr.right);
  pop_scope();
  Type type{.boolean = true};
  if (summation) {
    const std::optional<Operand> operand = operand_of(body.type);
    if ((operand != Operand::Int) && (operand != Operand::BigInt) &&
        (operand != Operand::Float))
      fail(ErrorCode::SourceType, "a sum needs a number", expr.right->range);
    plan->operand = *operand;
    type = {.floating = operand == Operand::Float,
            .bigint = operand == Operand::BigInt};
  }
  Facts facts;
  if ((expr.function == Function::All) && !expr.filter && source.direct)
    facts = lifted(*source.direct, body.facts, plan->level);
  plan->left = std::move(source.expr);
  plan->right = std::move(body.expr);
  return {.expr = std::move(plan),
          .type = std::move(type),
          .facts = std::move(facts)};
}

/// Prepare `v is tag`, which demands the variant v
Typed Preparer::tag_test(const Expr &expr) {
  Typed operand = expression(*expr.left);
  if (!is_kind(operand.type, Kind::Variant))
    fail(ErrorCode::SourceType, "a tag test needs a variant", expr.left->range);
  const SchemaNode &variant = node(demanded(operand.type).node);
  const auto it = std::ranges::find(variant.names, expr.head.text);
  if (it == variant.names.end())
    fail(ErrorCode::SourceName, "the variant has no arm with this tag",
         expr.head.range);
  const auto arm = static_cast<std::size_t>(it - variant.names.begin());
  auto plan = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::TagTest,
                                           .range = expr.range,
                                           .arm = arm,
                                           .op = expr.op});
  plan->left = std::move(operand.expr);
  Typed typed{.expr = std::move(plan), .type = {.boolean = true}};
  if (operand.direct) {
    FactPath tagged = *operand.direct;
    tagged.steps.push_back({.kind = FactStepKind::Tag, .field = arm});
    typed.facts.when_true = {*operand.direct, std::move(tagged)};
    typed.facts.when_false = {std::move(*operand.direct)};
  }
  return typed;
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
        throw unsupported("indexing a matrix", "v1-035", spec_, step.range);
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
      const std::optional<std::size_t> known =
          typed.direct ? known_tag(*typed.direct) : std::nullopt;
      PlanPathStep field = field_step(type, step, known);
      // A projection through an array names no fixed field path
      if (std::ranges::find(type.layers, Layer::Array) != type.layers.end())
        typed.direct.reset();
      else if (typed.direct && (field.kind == PathStepKind::Member))
        typed.direct->steps.push_back(
            {.kind = FactStepKind::Member, .name = field.name});
      else if (typed.direct)
        typed.direct->steps.push_back(
            {.kind = FactStepKind::Field, .field = field.field});
      plan->steps.push_back(std::move(field));
    }
    end = step.range.end;
  }
  typed.expr = std::move(plan);
  return typed;
}

/// Replace `type` by the type of its field `step`: through optional values
/// an optional field, and through arrays an array of the field of each
/// element. Return the step that selects it.
PlanPathStep Preparer::field_step(Type &type, const PathStep &step,
                                  std::optional<std::size_t> known) {
  if (type.boolean || type.string || type.floating || type.bigint ||
      (type.node == no_node))
    fail(ErrorCode::SourceType, "a scalar has no fields", step.range);
  Seq<Layer> layers = type.layers;
  std::size_t at = type.node;
  while (node(at).kind == Kind::Array) {
    add_layer(layers, Layer::Array);
    at = node(at).children.front();
    if (node(at).may_be_absent)
      add_layer(layers, Layer::Optional);
    // A tag fact is about one variant, not the elements of an array
    known.reset();
  }
  if (node(at).kind == Kind::Variant)
    return member_step(std::move(layers), at, type, step, known);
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
  return {.kind = PathStepKind::Field, .field = field};
}

/// Replace `type` by the type of the member `step` of the variant
/// `variant` inside `layers`, the field of that name of its arms, or of the
/// arm `known` alone. It is optional unless every arm has it required, and
/// its arms must agree on its schema. Return the step that selects it.
PlanPathStep Preparer::member_step(Seq<Layer> layers, std::size_t variant,
                                   Type &type, const PathStep &step,
                                   std::optional<std::size_t> known) {
  PlanPathStep plan{.kind = PathStepKind::Member, .name = step.field.text};
  const std::size_t arms = node(variant).children.size();
  plan.arms.assign(arms, no_node);
  std::optional<std::size_t> first;
  bool required = true;
  for (std::size_t arm = 0; arm < arms; arm++) {
    if (known && (*known != arm))
      continue;
    const SchemaNode &record = node(node(variant).children[arm]);
    const auto it = std::ranges::find(record.names, step.field.text);
    if (it == record.names.end()) {
      required = false;
      continue;
    }
    const auto field = static_cast<std::size_t>(it - record.names.begin());
    const std::size_t child = record.children[field];
    if (first && !same_schema(*first, child, false))
      fail(ErrorCode::SourceType,
           "the arms give this field different types; test the tag first",
           step.range);
    required = required && !node(child).may_be_absent;
    plan.arms[arm] = field;
    keep(child);
    first = first.value_or(child);
  }
  if (!first)
    fail(ErrorCode::SourceName, "no arm of the variant has this field",
         step.range);
  if (!required)
    add_layer(layers, Layer::Optional);
  type = {.layers = std::move(layers), .node = *first};
  return plan;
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
