#include "preparer.hpp"

#include <algorithm>
#include <string_view>
#include <utility>

namespace iris::detail {

bool Preparer::is_integer(const Type &type) const {
  return !type.boolean && !type.string && (type.rank == 0) &&
         ((type.node == no_node) || (node(type.node).kind == Kind::Int));
}

bool Preparer::is_string(const Type &type) const {
  return type.string || ((type.node != no_node) && (type.rank == 0) &&
                         (node(type.node).kind == Kind::String));
}

void Preparer::mark(const PlanExpr &expr) {
  if (expr.column != no_node)
    kept_[expr.column] = true;
  for (const PlanPathStep &step : expr.steps)
    if (step.subscript)
      mark(*step.subscript);
  if (expr.left)
    mark(*expr.left);
  if (expr.right)
    mark(*expr.right);
}

Node<PlanExpr> Preparer::integer(const Expr &expr, Bytes range) {
  Typed typed = expression(expr);
  if (!is_integer(typed.type))
    fail(ErrorCode::SourceType, "an integer is needed here", range);
  return std::move(typed.expr);
}

Typed Preparer::expression(const Expr &expr) {
  size_++;
  auto plan = make_node<PlanExpr>(PlanExpr{.range = expr.range, .op = expr.op});
  switch (expr.kind) {
  case ExprKind::Int:
    plan->kind = PlanExprKind::Int;
    plan->value = expr.value;
    return {.expr = std::move(plan)};
  case ExprKind::String:
    plan->kind = PlanExprKind::String;
    plan->text = expr.text;
    return {.expr = std::move(plan), .type = {.string = true}};
  case ExprKind::Path:
    return path(expr);
  case ExprKind::Negate:
    plan->kind = PlanExprKind::Negate;
    plan->left = integer(*expr.left, expr.left->range);
    return {.expr = std::move(plan)};
  case ExprKind::Arithmetic:
    plan->kind = PlanExprKind::Arithmetic;
    plan->arithmetic = expr.arithmetic;
    plan->left = integer(*expr.left, expr.op);
    plan->right = integer(*expr.right, expr.op);
    return {.expr = std::move(plan)};
  case ExprKind::Compare: {
    plan->kind = PlanExprKind::Compare;
    plan->comparison = expr.comparison;
    Typed left = expression(*expr.left);
    Typed right = expression(*expr.right);
    if (is_string(left.type) && is_string(right.type))
      throw unsupported("a comparison of strings", "v1-032", spec_, expr.op);
    if (!is_integer(left.type) || !is_integer(right.type))
      fail(ErrorCode::SourceType, "a comparison needs two integers", expr.op);
    plan->left = std::move(left.expr);
    plan->right = std::move(right.expr);
    return {.expr = std::move(plan), .type = {.boolean = true}};
  }
  case ExprKind::Logical: {
    plan->kind = PlanExprKind::Logical;
    plan->logical = expr.logical;
    Typed left = expression(*expr.left);
    Typed right = expression(*expr.right);
    if (!left.type.boolean || !right.type.boolean)
      fail(ErrorCode::SourceType, "a logical operator needs two booleans",
           expr.op);
    plan->left = std::move(left.expr);
    plan->right = std::move(right.expr);
    return {.expr = std::move(plan), .type = {.boolean = true}};
  }
  case ExprKind::Call:
    return call(expr);
  }
  std::unreachable();
}

/// Prepare `size`, `sum`, `min`, `max` or `distinct`. Each but `size` of a
/// string takes the elements of one array level.
Typed Preparer::call(const Expr &expr) {
  auto plan = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Aggregate,
                                           .range = expr.range,
                                           .function = expr.function,
                                           .op = expr.op});
  Typed arg = expression(*expr.left);
  if ((expr.function == Function::Size) && is_string(arg.type)) {
    plan->kind = PlanExprKind::Length;
    plan->left = std::move(arg.expr);
    return {.expr = std::move(plan)};
  }
  Type &type = arg.type;
  if ((arg.expr->kind != PlanExprKind::Path) || (type.node == no_node))
    fail(ErrorCode::SourceType, "the function needs an array", expr.op);
  if ((type.rank == 0) && (node(type.node).kind == Kind::Matrix))
    throw unsupported("a function of a matrix", "v1-034", spec_, expr.op);
  if ((type.rank == 0) && (node(type.node).kind == Kind::Array)) {
    arg.expr->steps.push_back({.kind = PathStepKind::Cross});
    type.node = node(type.node).children.front();
    type.rank = 1;
  }
  if (type.rank == 0)
    fail(ErrorCode::SourceType, "the function needs an array", expr.op);
  if (type.rank > 1)
    throw unsupported("a function of a projection through several arrays",
                      "v1-031", spec_, expr.op);
  const Kind element = node(type.node).kind;
  if (expr.function != Function::Size) {
    if ((element == Kind::String) && (expr.function != Function::Sum))
      throw unsupported("a function of strings", "v1-032", spec_, expr.op);
    if (element != Kind::Int)
      fail(ErrorCode::SourceType, "the function needs an array of integers",
           expr.op);
  }
  plan->column = type.node;
  plan->left = std::move(arg.expr);
  switch (expr.function) {
  case Function::Size:
  case Function::Sum:
    return {.expr = std::move(plan)};
  case Function::Min:
  case Function::Max:
    // The value is the first least or greatest element
    return {.expr = std::move(plan), .type = {.node = type.node}};
  case Function::Distinct:
    return {.expr = std::move(plan), .type = {.boolean = true}};
  }
  std::unreachable();
}

Typed Preparer::path(const Expr &expr) {
  std::size_t level = 0;
  const Entry *entry = lookup(expr.head.text, level);
  if (entry == nullptr)
    return qualified(expr);
  if (entry->definition)
    fail(ErrorCode::SourceType, "a reader is not a value", expr.head.range);
  auto plan = make_node<PlanExpr>(PlanExpr{.kind = PlanExprKind::Path,
                                           .range = expr.range,
                                           .level = level,
                                           .slot = entry->slot});
  Type type = entry->type;
  for (const PathStep &step : expr.steps) {
    const bool scalar = (type.node == no_node) ||
                        (node(type.node).kind == Kind::Int) ||
                        (node(type.node).kind == Kind::String);
    if (step.subscript) {
      if (type.rank > 0)
        throw unsupported("indexing a projection", "v1-031", spec_, step.range);
      if (!scalar && (node(type.node).kind == Kind::Matrix))
        throw unsupported("indexing a matrix", "v1-034", spec_, step.range);
      if (scalar || (node(type.node).kind != Kind::Array))
        fail(ErrorCode::SourceType, "only an array can be indexed", step.range);
      plan->steps.push_back(
          {.kind = PathStepKind::Subscript,
           .subscript = integer(*step.subscript, step.subscript->range),
           .range = step.range});
      type.node = node(type.node).children.front();
      continue;
    }
    if (scalar || type.boolean)
      fail(ErrorCode::SourceType, "a scalar has no fields", step.range);
    while (node(type.node).kind == Kind::Array) {
      plan->steps.push_back({.kind = PathStepKind::Cross});
      type.node = node(type.node).children.front();
      type.rank++;
    }
    const SchemaNode &record = node(type.node);
    if (record.kind != Kind::Record)
      fail(ErrorCode::SourceType, "a scalar has no fields", step.range);
    const auto it = std::ranges::find(record.names, step.field.text);
    if (it == record.names.end())
      fail(ErrorCode::SourceName, "the record has no such field", step.range);
    const auto field = static_cast<std::size_t>(it - record.names.begin());
    plan->steps.push_back({.kind = PathStepKind::Field, .field = field});
    type.node = record.children[field];
  }
  if ((type.node != no_node) && (type.rank == 0) &&
      ((node(type.node).kind == Kind::Int) ||
       (node(type.node).kind == Kind::String)))
    plan->column = type.node;
  return {.expr = std::move(plan), .type = type};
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
      throw unsupported("a float constant", "v1-032", spec_, member.range);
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
