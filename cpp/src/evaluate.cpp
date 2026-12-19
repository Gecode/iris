#include "executor.hpp"

#include "numbers.hpp"

#include <algorithm>
#include <string>
#include <utility>

namespace iris::detail {

// Expressions (spec/1.0/values.md): checked integer arithmetic, comparisons,
// short-circuit logic, paths, presence, the functions of arrays and
// quantifiers, with the value that a failed check reports. An optional
// value resolves to its value or to absence when it is selected; a use
// that needs a value demands it and fails at the demanding expression when
// it is absent.

namespace {

bool holds(Comparison comparison, std::int64_t a, std::int64_t b) {
  switch (comparison) {
  case Comparison::Equal:
    return a == b;
  case Comparison::NotEqual:
    return a != b;
  case Comparison::Less:
    return a < b;
  case Comparison::Greater:
    return a > b;
  case Comparison::LessEqual:
    return a <= b;
  case Comparison::GreaterEqual:
    return a >= b;
  }
  std::unreachable();
}

/// Return the number of Unicode scalar values of the valid UTF-8 `text`
std::int64_t scalars(std::string_view text) {
  return std::ranges::count_if(text, [](char c) {
    return (static_cast<unsigned char>(c) & 0xc0U) != 0x80U;
  });
}

/// Return whether `expr` uses the binding of scope level `level`, a
/// subscript included
bool mentions(const PlanExpr &expr, std::size_t level) {
  if (expr.kind == PlanExprKind::Path) {
    if (expr.level == level)
      return true;
    return std::ranges::any_of(expr.steps, [&](const PlanPathStep &step) {
      return step.subscript && mentions(*step.subscript, level);
    });
  }
  for (const Node<PlanExpr> *operand : {&expr.left, &expr.right, &expr.filter})
    if (*operand && mentions(**operand, level))
      return true;
  return false;
}

} // namespace

Evaluated Executor::evaluate(const PlanExpr &expr) {
  work_.charge();
  switch (expr.kind) {
  case PlanExprKind::Int:
    return {.integer = expr.value};
  case PlanExprKind::String:
    return {.text = expr.text};
  case PlanExprKind::Bool:
    return {.truth = expr.truth};
  case PlanExprKind::Path:
    return path(expr);
  case PlanExprKind::Negate: {
    const std::optional<std::int64_t> value = checked_neg(integer(*expr.left));
    if (!value)
      throw evaluation_error(ErrorCode::EvalOverflow, "integer overflow",
                             expr.op);
    return {.integer = *value};
  }
  case PlanExprKind::Not: {
    Evaluated operand = value(*expr.left);
    operand.truth = !operand.truth;
    return operand;
  }
  case PlanExprKind::Arithmetic:
    return arithmetic(expr);
  case PlanExprKind::Compare:
    return compare(expr);
  case PlanExprKind::Logical: {
    Evaluated left = value(*expr.left);
    const bool decided =
        (expr.logical == Logical::And) ? !left.truth : left.truth;
    return decided ? left : value(*expr.right);
  }
  case PlanExprKind::Length: {
    const std::string_view text = text_of(value(*expr.left));
    work_.charge(text.size());
    return {.integer = scalars(text)};
  }
  case PlanExprKind::Aggregate:
    return aggregate(expr);
  case PlanExprKind::Present: {
    const Evaluated operand = evaluate(*expr.left);
    Evaluated present{.truth = !operand.absent};
    if (witnesses(*expr.left))
      present.witness = location(operand);
    return present;
  }
  case PlanExprKind::Flatten:
    return flatten(expr);
  case PlanExprKind::Quantifier:
    return quantifier(expr);
  }
  std::unreachable();
}

Evaluated Executor::value(const PlanExpr &expr) {
  return demand(evaluate(expr), expr.range);
}

Evaluated Executor::demand(Evaluated value, Bytes range) const {
  if (value.absent)
    throw make_error(
        ErrorCode::EvalAbsent, "the value is absent",
        {.spec_span = span_in(spec_, range), .path = value_path(value.cell())},
        spec_, &input_);
  return value;
}

std::string_view Executor::text_of(const Evaluated &value) const {
  if (value.stored)
    return columns_.columns[value.stored->column].text(value.stored->row);
  return value.text;
}

/*
 * Stored values
 */

Evaluated Executor::resolve(Cell cell) const {
  const SchemaNode &node = columns_.node(cell.column);
  const Column &values = columns_.columns[cell.column];
  if (node.may_be_absent && !values.present[cell.row])
    return {.stored = cell, .absent = true};
  Evaluated value{.stored = cell};
  if (node.kind == Kind::Int)
    value.integer = values.ints[cell.row];
  return value;
}

Evaluated Executor::field(Evaluated value, std::size_t field) const {
  if (value.absent)
    return value;
  if (value.gathered) {
    auto elements = make_shared<Seq<Evaluated>>();
    for (const Evaluated &element : *value.gathered)
      elements->push_back(this->field(element, field));
    return {.gathered = std::move(elements)};
  }
  const Cell cell = value.cell();
  const SchemaNode &node = columns_.node(cell.column);
  if (node.kind == Kind::Record)
    return resolve({.column = node.children[field], .row = cell.row});
  // A field of the elements of an array: the fields of a record are
  // aligned with its rows unless the record may be absent
  const std::size_t element =
      (value.element == no_node) ? node.children.front() : value.element;
  const SchemaNode &holder = columns_.node(element);
  if (value.fields.empty() && (holder.kind == Kind::Record) &&
      !holder.may_be_absent)
    value.element = holder.children[field];
  else
    value.fields.push_back(field);
  return value;
}

std::size_t Executor::size_of(const Evaluated &array) const {
  if (array.gathered)
    return array.gathered->size();
  const Cell cell = array.cell();
  const Seq<std::size_t> &offsets = columns_.columns[cell.column].offsets;
  return offsets[cell.row + 1] - offsets[cell.row];
}

Evaluated Executor::element_of(const Evaluated &array,
                               std::size_t index) const {
  if (array.gathered)
    return (*array.gathered)[index];
  const Cell cell = array.cell();
  const std::size_t element = (array.element == no_node)
                                  ? columns_.node(cell.column).children.front()
                                  : array.element;
  const std::size_t row = columns_.columns[cell.column].offsets[cell.row];
  Evaluated value = resolve({.column = element, .row = row + index});
  for (const std::size_t field : array.fields)
    value = this->field(std::move(value), field);
  return value;
}

std::optional<Cell> Executor::location(const Evaluated &value) const {
  if (!value.stored)
    return value.witness;
  if (value.absent)
    return value.stored;
  return location_at(*value.stored);
}

std::optional<Cell> Executor::location_at(Cell cell) const {
  if (!plan_.kept[cell.column] || (cell.row >= origins_[cell.column].size()))
    return cell;
  const Origin &origin = origins_[cell.column][cell.row];
  switch (origin.kind) {
  case OriginKind::Value:
    return origin.cell;
  case OriginKind::None:
    return std::nullopt;
  default:
    return cell;
  }
}

bool Executor::witnesses(const PlanExpr &expr) const {
  return binders_.empty() || mentions(expr, binders_.back());
}

/*
 * Operations
 */

Evaluated Executor::path(const PlanExpr &expr) {
  Evaluated value = bindings_[frames_[expr.level] + expr.slot];
  // An outer boolean cannot locate a failure inside a quantifier
  if (!value.stored && !witnesses(expr))
    value.witness.reset();
  for (const PlanPathStep &step : expr.steps) {
    if (step.kind == PathStepKind::Field) {
      value = field(std::move(value), step.field);
      continue;
    }
    value = demand(std::move(value), step.base);
    const std::int64_t index = integer(*step.subscript);
    if ((index < 0) || std::cmp_greater_equal(index, size_of(value)))
      throw evaluation_error(ErrorCode::EvalIndex, "index out of range",
                             step.range);
    value = element_of(value, static_cast<std::size_t>(index));
  }
  return value;
}

Evaluated Executor::compare(const PlanExpr &expr) {
  const Evaluated left = value(*expr.left);
  const Evaluated right = value(*expr.right);
  // A failed comparison reports an operand read from the input, if any.
  // Inside a quantifier only an operand that is a path depending on its
  // binder can.
  std::optional<Cell> first;
  std::optional<Cell> token;
  for (const auto &[operand, evaluated] :
       {std::pair{expr.left.get(), &left},
        std::pair{expr.right.get(), &right}}) {
    if (!binders_.empty() &&
        ((operand->kind != PlanExprKind::Path) || !witnesses(*operand)))
      continue;
    const std::optional<Cell> at = location(*evaluated);
    if (!at)
      continue;
    if (!first)
      first = at;
    if (!token && from_token(*at))
      token = at;
  }
  return {.truth = holds(expr.comparison, left.integer, right.integer),
          .witness = token ? token : first};
}

Evaluated Executor::arithmetic(const PlanExpr &expr) {
  const std::int64_t x = integer(*expr.left);
  const std::int64_t y = integer(*expr.right);
  const bool divides = (expr.arithmetic == Arithmetic::Divide) ||
                       (expr.arithmetic == Arithmetic::Remainder);
  if (divides && (y == 0))
    throw evaluation_error(ErrorCode::EvalDivision, "division by zero",
                           expr.op);
  std::optional<std::int64_t> value;
  switch (expr.arithmetic) {
  case Arithmetic::Add:
    value = checked_add(x, y);
    break;
  case Arithmetic::Subtract:
    value = checked_sub(x, y);
    break;
  case Arithmetic::Multiply:
    value = checked_mul(x, y);
    break;
  case Arithmetic::Divide:
    value = checked_div(x, y);
    break;
  case Arithmetic::Remainder:
    // The remainder of the least integer by -1 is 0
    value = (y == -1) ? 0 : checked_rem(x, y);
    break;
  }
  if (!value)
    throw evaluation_error(ErrorCode::EvalOverflow, "integer overflow",
                           expr.op);
  return {.integer = *value};
}

/// Each element is demanded at the argument
Evaluated Executor::aggregate(const PlanExpr &expr) {
  const Evaluated array = value(*expr.left);
  const Bytes range = expr.left->range;
  const std::size_t size = size_of(array);
  switch (expr.function) {
  case Function::Size:
    return {.integer = static_cast<std::int64_t>(size)};
  case Function::Sum: {
    std::int64_t sum = 0;
    for (std::size_t index = 0; index < size; index++) {
      work_.charge();
      const std::optional<std::int64_t> next =
          checked_add(sum, demand(element_of(array, index), range).integer);
      if (!next)
        throw evaluation_error(ErrorCode::EvalOverflow, "integer overflow",
                               expr.op);
      sum = *next;
    }
    return {.integer = sum};
  }
  case Function::Min:
  case Function::Max: {
    std::optional<Evaluated> best;
    for (std::size_t index = 0; index < size; index++) {
      work_.charge();
      Evaluated element = demand(element_of(array, index), range);
      if (!best || ((expr.function == Function::Min)
                        ? (element.integer < best->integer)
                        : (element.integer > best->integer)))
        best = std::move(element);
    }
    if (!best)
      throw evaluation_error(ErrorCode::EvalEmpty, "the array has no elements",
                             expr.op);
    return std::move(*best);
  }
  case Function::Distinct: {
    Evaluated distinct = this->distinct(array, range);
    if (!witnesses(*expr.left))
      distinct.witness.reset();
    return distinct;
  }
  default:
    std::unreachable();
  }
}

/// Return whether the integers of `array` are distinct, with the first
/// repeated one as witness when they are not. The elements are demanded in
/// order, so a repeat before the first absent element decides.
Evaluated Executor::distinct(const Evaluated &array, Bytes range) {
  scratch_.clear();
  std::optional<Evaluated> absent;
  const std::size_t size = size_of(array);
  for (std::size_t index = 0; index < size; index++) {
    work_.charge();
    Evaluated element = element_of(array, index);
    if (element.absent) {
      absent = std::move(element);
      break;
    }
    scratch_.emplace_back(element.integer, index);
  }
  std::ranges::sort(scratch_);
  std::optional<std::size_t> repeated;
  for (std::size_t i = 1; i < scratch_.size(); i++) {
    work_.charge();
    if ((scratch_[i].first == scratch_[i - 1].first) &&
        ((i < 2) || (scratch_[i - 2].first != scratch_[i].first)) &&
        (!repeated || (scratch_[i].second < *repeated)))
      repeated = scratch_[i].second;
  }
  if (repeated)
    return {.truth = false, .witness = location(element_of(array, *repeated))};
  if (absent)
    static_cast<void>(demand(std::move(*absent), range));
  return {.truth = true};
}

/// Return the present elements of an array of optional values, or the
/// elements of the inner arrays of an array of arrays
Evaluated Executor::flatten(const PlanExpr &expr) {
  const Evaluated array = value(*expr.left);
  auto elements = make_shared<Seq<Evaluated>>();
  const std::size_t size = size_of(array);
  for (std::size_t index = 0; index < size; index++) {
    work_.charge();
    Evaluated element = element_of(array, index);
    if (expr.layer == Layer::Optional) {
      if (!element.absent)
        elements->push_back(std::move(element));
      continue;
    }
    element = demand(std::move(element), expr.left->range);
    const std::size_t inner = size_of(element);
    for (std::size_t at = 0; at < inner; at++) {
      work_.charge();
      elements->push_back(element_of(element, at));
    }
  }
  return {.gathered = std::move(elements)};
}

/// Return whether all or any of the elements of an array satisfy the
/// condition, each bound in a scope of its own. A failing `all` is located
/// by its condition's witness, or else by the failing element; a failing
/// `any` by the array.
Evaluated Executor::quantifier(const PlanExpr &expr) {
  const Evaluated array = value(*expr.left);
  const bool all = expr.function == Function::All;
  Evaluated result{.truth = all};
  const std::size_t size = size_of(array);
  for (std::size_t index = 0; index < size; index++) {
    work_.charge();
    const Evaluated element = element_of(array, index);
    push_frame();
    bindings_.push_back(element);
    binders_.push_back(expr.level);
    const bool selected = !expr.filter || value(*expr.filter).truth;
    Evaluated condition;
    if (selected)
      condition = value(*expr.right);
    binders_.pop_back();
    pop_frame();
    if (!selected || (condition.truth == all))
      continue;
    if (!all)
      return {.truth = true};
    result = {.truth = false,
              .witness =
                  condition.witness ? condition.witness : location(element)};
    break;
  }
  if (!all && !result.truth)
    result.witness = location(array);
  if (!witnesses(*expr.left))
    result.witness.reset();
  return result;
}

bool Executor::from_token(Cell cell) const {
  while (plan_.kept[cell.column] && (cell.row < origins_[cell.column].size())) {
    const Origin &origin = origins_[cell.column][cell.row];
    if (origin.kind != OriginKind::Value)
      return origin.kind == OriginKind::Token;
    cell = origin.cell;
  }
  return true;
}

Path Executor::value_path(Cell cell) const {
  // The payloads of a keyed arm continue the path before them
  for (std::size_t at = path_.size(); at-- > 0;) {
    const auto *temporary = std::get_if<Temporary>(&path_[at]);
    if (temporary == nullptr)
      continue;
    std::size_t column = cell.column;
    while ((column != temporary->root) &&
           (columns_.node(column).parent != no_node))
      column = columns_.node(column).parent;
    if (column != temporary->root)
      continue;
    Path path;
    for (std::size_t part = 0; part < at; part++) {
      if (const auto *name = std::get_if<std::string_view>(&path_[part]))
        path.emplace_back(std::string(*name));
      else if (const auto *index = std::get_if<std::size_t>(&path_[part]))
        path.emplace_back(*index);
    }
    for (PathElement &element :
         path_of(columns_, cell.column, cell.row, temporary->root))
      path.push_back(std::move(element));
    return path;
  }
  return path_of(columns_, cell.column, cell.row);
}

Error Executor::check_failed(const PlanStmt &statement,
                             std::optional<Cell> witness) const {
  ErrorDetails details{.spec_span = span_in(spec_, statement.keyword)};
  if (witness) {
    details.path = value_path(*witness);
    Cell cell = *witness;
    while (plan_.kept[cell.column] &&
           (cell.row < origins_[cell.column].size())) {
      const Origin &origin = origins_[cell.column][cell.row];
      if (origin.kind == OriginKind::Value) {
        cell = origin.cell;
        continue;
      }
      if (origin.kind != OriginKind::None)
        details.input_span = span_in(input_, origin.bytes);
      break;
    }
  } else {
    const std::size_t start = records_.back().start();
    details.input_span = span_in(input_, {start, start});
    details.path = current_path();
  }
  return make_error(ErrorCode::CheckFailed, statement.message,
                    std::move(details), spec_, &input_);
}

} // namespace iris::detail
