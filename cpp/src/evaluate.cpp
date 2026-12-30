#include "executor.hpp"

#include "numbers.hpp"

#include <algorithm>
#include <array>
#include <bit>
#include <cmath>
#include <cstddef>
#include <optional>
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

bool holds(Comparison comparison, std::strong_ordering order) {
  switch (comparison) {
  case Comparison::Equal:
    return order == 0;
  case Comparison::NotEqual:
    return order != 0;
  case Comparison::Less:
    return order < 0;
  case Comparison::Greater:
    return order > 0;
  case Comparison::LessEqual:
    return order <= 0;
  case Comparison::GreaterEqual:
    return order >= 0;
  }
  std::unreachable();
}

/// Return the order of the finite floats `a` and `b`, whose zeros are equal
std::strong_ordering float_order(double a, double b) {
  if (a < b)
    return std::strong_ordering::less;
  if (a > b)
    return std::strong_ordering::greater;
  return std::strong_ordering::equal;
}

/// Return a key of the finite float `value` whose order is the order of
/// the floats and whose zeros are equal
std::int64_t float_key(double value) {
  if (value == 0.0)
    return 0;
  const auto bits = std::bit_cast<std::int64_t>(std::fabs(value));
  return (value < 0.0) ? -bits : bits;
}

/// Return the int that `function` rounds the finite `value` to, if it is
/// in the signed 64-bit range
std::optional<std::int64_t> round_to_int(Function function, double value) {
  double rounded = 0.0;
  switch (function) {
  case Function::Floor:
    rounded = std::floor(value);
    break;
  case Function::Ceil:
    rounded = std::ceil(value);
    break;
  default:
    // Exact halves go away from zero
    rounded = std::round(value);
    break;
  }
  // Both ends are powers of two, so the comparisons are exact
  constexpr double limit = 9223372036854775808.0;
  if ((rounded < -limit) || (rounded >= limit))
    return std::nullopt;
  return static_cast<std::int64_t>(rounded);
}

/// Return the number of Unicode scalar values of the valid UTF-8 `text`
std::int64_t scalars(std::string_view text) {
  return std::ranges::count_if(text, [](char c) {
    return (static_cast<unsigned char>(c) & 0xc0U) != 0x80U;
  });
}

/// Return the zero of the numbers of type `operand`: positive zero for
/// floats
Evaluated zero(Operand operand) {
  if (operand == Operand::BigInt)
    return {.digits = String("0")};
  return {};
}

/// Return a key of the int, float or boolean `value` whose order is the
/// order of its type, and whose float zeros are equal
std::int64_t sort_key(Operand operand, const Evaluated &value) {
  if (operand == Operand::Float)
    return float_key(value.number);
  if (operand == Operand::Bool)
    return value.truth ? 1 : 0;
  return value.integer;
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

// An Evaluated is large, and the operands of an expression nest up to
// max_nesting deep, so what evaluating an operand recurses through has few
// of them in its frame, unoptimized builds included: evaluate() and value()
// have none, each operation has a function of its own, and the work on
// operands that are evaluated has further functions.

Evaluated Executor::evaluate(const PlanExpr &expr) {
  work_.charge();
  switch (expr.kind) {
  case PlanExprKind::Int:
  case PlanExprKind::BigInt:
  case PlanExprKind::Float:
  case PlanExprKind::String:
  case PlanExprKind::Bool:
    return literal(expr);
  case PlanExprKind::Path:
    return path(expr);
  case PlanExprKind::Negate:
    return negate(expr);
  case PlanExprKind::Not:
    return negation(expr);
  case PlanExprKind::Arithmetic:
    return arithmetic(expr);
  case PlanExprKind::Compare:
    return compare(expr);
  case PlanExprKind::Logical:
    return logical(expr);
  case PlanExprKind::Length:
    return length(expr);
  case PlanExprKind::Aggregate:
    return aggregate(expr);
  case PlanExprKind::Present:
    return present(expr);
  case PlanExprKind::Flatten:
    return flatten(expr);
  case PlanExprKind::Quantifier:
    return (expr.function == Function::Sum) ? summation(expr)
                                            : quantifier(expr);
  case PlanExprKind::Round:
    return rounded(expr);
  case PlanExprKind::TagTest:
    return tag_test(expr);
  }
  std::unreachable();
}

Evaluated Executor::literal(const PlanExpr &expr) {
  Evaluated value;
  value.integer = expr.value;
  value.number = expr.number;
  value.truth = expr.truth;
  value.text = expr.text;
  return value;
}

Evaluated Executor::negate(const PlanExpr &expr) {
  const Evaluated operand = this->operand(*expr.left);
  return negated(expr, operand);
}

Evaluated Executor::negated(const PlanExpr &expr, const Evaluated &operand) {
  if (expr.operand == Operand::Float)
    // Negating a float is exact
    return {.number = -operand.number};
  if (expr.operand == Operand::BigInt) {
    const std::string_view digits = bigint_of(operand);
    charge_digits(digits.size());
    return {.digits = negate_bigint(digits)};
  }
  const std::optional<std::int64_t> opposite = checked_neg(operand.integer);
  if (!opposite)
    throw evaluation_error(ErrorCode::EvalOverflow, "integer overflow",
                           expr.op);
  return {.integer = *opposite};
}

Evaluated Executor::negation(const PlanExpr &expr) {
  Evaluated operand = value(*expr.left);
  operand.truth = !operand.truth;
  // A negated path keeps its location, but no witness descends through a
  // negation into a compound operand
  if (expr.left->kind != PlanExprKind::Path)
    unlocate(operand);
  return operand;
}

Evaluated Executor::logical(const PlanExpr &expr) {
  const std::size_t mark = subscripts_.size();
  Evaluated result = value(*expr.left);
  const bool decided =
      (expr.logical == Logical::And) ? !result.truth : result.truth;
  if (!decided) {
    // Only the deciding operand's subscripts locate
    subscripts_.resize(mark);
    result = value(*expr.right);
  }
  return result;
}

Evaluated Executor::length(const PlanExpr &expr) {
  // A size is located by its string
  const Evaluated operand = value(*expr.left);
  const std::string_view text = text_of(operand);
  work_.charge(text.size());
  Evaluated counted;
  counted.integer = scalars(text);
  counted.source = location(operand);
  if (witnesses(*expr.left))
    counted.witness = counted.source;
  return counted;
}

Evaluated Executor::present(const PlanExpr &expr) {
  const std::size_t mark = subscripts_.size();
  const Evaluated operand = evaluate(*expr.left);
  Evaluated present;
  present.truth = !operand.absent;
  if (witnesses(*expr.left))
    present.witness = location(operand);
  subscripted(present, mark);
  return present;
}

Evaluated Executor::tag_test(const PlanExpr &expr) {
  const std::size_t mark = subscripts_.size();
  const Evaluated operand = value(*expr.left);
  const Cell cell = operand.cell();
  Evaluated tested;
  tested.truth = columns_.columns[cell.column].tags[cell.row] == expr.arm;
  if (witnesses(*expr.left))
    tested.witness = location(operand);
  subscripted(tested, mark);
  return tested;
}

Evaluated Executor::value(const PlanExpr &expr) {
  Evaluated value = evaluate(expr);
  if (value.absent)
    fail_absent(value, expr.range);
  return value;
}

Evaluated Executor::settled(const PlanExpr &expr) {
  Evaluated settled = value(expr);
  subscripts_.clear();
  return settled;
}

std::optional<std::int64_t> Executor::plain_integer(const PlanExpr &expr) {
  const bool negated = expr.kind == PlanExprKind::Negate;
  const PlanExpr &operand = negated ? *expr.left : expr;
  std::int64_t value = operand.value;
  if ((operand.kind == PlanExprKind::Path) && operand.steps.empty()) {
    const Binding &binding = bindings_[frames_[operand.level] + operand.slot];
    if (const auto *cell = std::get_if<Cell>(&binding)) {
      const Column &values = columns_.columns[cell->column];
      if (columns_.node(cell->column).may_be_absent &&
          !values.present[cell->row])
        return std::nullopt;
      value = values.ints[cell->row];
    } else if (const auto &found = std::get<Evaluated>(binding);
               !found.absent) {
      value = found.integer;
    } else {
      return std::nullopt;
    }
  } else if (operand.kind != PlanExprKind::Int) {
    return std::nullopt;
  }
  const std::optional<std::int64_t> result =
      negated ? checked_neg(value) : value;
  if (result)
    work_.charge(negated ? 2 : 1);
  return result;
}

Evaluated Executor::operand(const PlanExpr &expr) {
  Evaluated operand = value(expr);
  contribute(operand);
  return operand;
}

void Executor::contribute(const Evaluated &value) {
  if (const std::optional<Cell> at = location(value))
    subscripts_.push_back(*at);
  else if (value.source)
    subscripts_.push_back(*value.source);
}

Evaluated Executor::demand(Evaluated value, Bytes range) const {
  if (value.absent)
    fail_absent(value, range);
  return value;
}

void Executor::fail_absent(const Evaluated &value, Bytes range) const {
  throw make_error(
      ErrorCode::EvalAbsent, "the value is absent",
      {.spec_span = span_in(spec_, range), .path = value_path(value.cell())},
      spec_, &input_);
}

void Executor::unlocate(Evaluated &value) {
  value.stored.reset();
  value.witness.reset();
  value.context.clear();
  value.subscripts.clear();
  value.source.reset();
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
  if (node.kind == Kind::Int) {
    value.integer = values.ints[cell.row];
  } else if (node.kind == Kind::Float) {
    value.number = values.floats[cell.row];
  } else if (node.kind == Kind::Bool) {
    // A stored boolean fails at the value that locates it
    value.truth = values.ints[cell.row] != 0;
    value.witness = location_at(cell);
  }
  return value;
}

Evaluated Executor::bound(const Binding &binding) const {
  if (const auto *cell = std::get_if<Cell>(&binding))
    return resolve(*cell);
  return std::get<Evaluated>(binding);
}

Evaluated Executor::field(Evaluated value, std::size_t field) const {
  if (value.absent)
    return value;
  if (value.gathered) {
    auto elements = make_shared<Seq<Evaluated>>();
    for (const Evaluated &element : *value.gathered)
      elements->push_back(this->field(element, field));
    return {.gathered = std::move(elements), .source = value.source};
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
    value.fields.push_back({.field = field});
  return value;
}

Evaluated Executor::member(Evaluated value, const PlanPathStep &step) const {
  if (value.absent)
    return value;
  if (value.gathered) {
    auto elements = make_shared<Seq<Evaluated>>();
    for (const Evaluated &element : *value.gathered)
      elements->push_back(member(element, step));
    return {.gathered = std::move(elements), .source = value.source};
  }
  const Cell cell = value.cell();
  const SchemaNode &node = columns_.node(cell.column);
  if (node.kind != Kind::Variant) {
    // A member of the elements of an array
    value.fields.push_back({.member = &step});
    return value;
  }
  const Column &variant = columns_.columns[cell.column];
  const std::size_t arm = variant.tags[cell.row];
  const auto it = std::ranges::lower_bound(
      *step.arms, arm, {}, &std::pair<std::size_t, std::size_t>::first);
  if ((it == step.arms->end()) || (it->first != arm))
    return {.stored =
                Cell{.column = cell.column, .row = cell.row, .part = &step},
            .absent = true};
  return resolve(
      {.column = columns_.node(node.children[arm]).children[it->second],
       .row = variant.rows[cell.row]});
}

Evaluated Executor::selected(Evaluated value, Select select) const {
  if (select.member != nullptr)
    return member(std::move(value), *select.member);
  return field(std::move(value), select.field);
}

std::string_view Executor::bigint_of(const Evaluated &value) const {
  if (value.stored)
    return columns_.columns[value.stored->column].text(value.stored->row);
  if (!value.digits.empty())
    return value.digits;
  return value.text;
}

Evaluated Executor::add(Operand operand, const Evaluated &a, const Evaluated &b,
                        Arithmetic arithmetic, Bytes op) {
  const bool adds = arithmetic == Arithmetic::Add;
  switch (operand) {
  case Operand::Float: {
    // Binary64 arithmetic rounded once, to a finite result
    const double result = adds ? (a.number + b.number) : (a.number - b.number);
    if (!std::isfinite(result))
      throw evaluation_error(ErrorCode::EvalNonfinite,
                             "the result is not a finite float", op);
    return {.number = result};
  }
  case Operand::BigInt: {
    // Charged by the longer operand
    const std::string_view x = bigint_of(a);
    const std::string_view y = bigint_of(b);
    charge_digits(std::max(x.size(), y.size()));
    return {.digits = adds ? add_bigint(x, y) : subtract_bigint(x, y)};
  }
  default: {
    const std::optional<std::int64_t> result =
        adds ? checked_add(a.integer, b.integer)
             : checked_sub(a.integer, b.integer);
    if (!result)
      throw evaluation_error(ErrorCode::EvalOverflow, "integer overflow", op);
    return {.integer = *result};
  }
  }
}

std::size_t Executor::size_of(const Evaluated &array) const {
  if (array.gathered)
    return array.gathered->size();
  const Cell cell = array.cell();
  const Column &values = columns_.columns[cell.column];
  // The elements of a matrix are its rows, and those of a row its cells
  if (columns_.node(cell.column).kind == Kind::Matrix)
    return (cell.matrix_row() != nullptr) ? values.shapes[cell.row].columns
                                          : values.shapes[cell.row].rows;
  return values.offsets[cell.row + 1] - values.offsets[cell.row];
}

Evaluated Executor::element_of(const Evaluated &array,
                               std::size_t index) const {
  if (array.gathered)
    return (*array.gathered)[index];
  const Cell cell = array.cell();
  if (columns_.node(cell.column).kind == Kind::Matrix) {
    if (cell.matrix_row() == nullptr)
      return {.stored =
                  Cell{.column = cell.column, .row = cell.row, .part = index}};
    const Column &values = columns_.columns[cell.column];
    const std::size_t width = values.shapes[cell.row].columns;
    return resolve({.column = columns_.node(cell.column).children.front(),
                    .row = values.offsets[cell.row] +
                           (*cell.matrix_row() * width) + index});
  }
  const std::size_t element = (array.element == no_node)
                                  ? columns_.node(cell.column).children.front()
                                  : array.element;
  const std::size_t row = columns_.columns[cell.column].offsets[cell.row];
  Evaluated value = resolve({.column = element, .row = row + index});
  for (const Select select : array.fields)
    value = selected(std::move(value), select);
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
  if (cell.matrix_row() != nullptr) {
    // A row is located in its matrix
    std::optional<Cell> matrix =
        location_at({.column = cell.column, .row = cell.row});
    if (matrix)
      matrix->part = cell.part;
    return matrix;
  }
  if (!plan_.kept[cell.column] || (cell.row >= origins_[cell.column].size()))
    return cell;
  const Origin origin = origins_[cell.column][cell.row];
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
  Evaluated value = bound(bindings_[frames_[expr.level] + expr.slot]);
  for (const PlanPathStep &step : expr.steps) {
    if (!step.subscript) {
      select(value, step);
      continue;
    }
    if (value.absent)
      fail_absent(value, step.base);
    enter(value, step, subscript(*step.subscript));
  }
  // An outer boolean cannot locate a failure inside a quantifier, also when
  // it is a field or an element of an outer value
  if (!witnesses(expr)) {
    value.witness.reset();
    value.context.clear();
    value.subscripts.clear();
  }
  return value;
}

void Executor::select(Evaluated &value, const PlanPathStep &step) const {
  if (step.kind == PathStepKind::Field)
    select_field(value, step.field);
  else
    value = member(std::move(value), step);
}

void Executor::select_field(Evaluated &value, std::size_t field) const {
  value = this->field(std::move(value), field);
}

std::int64_t Executor::subscript(const PlanExpr &expr) {
  return operand(expr).integer;
}

void Executor::enter(Evaluated &value, const PlanPathStep &step,
                     std::int64_t index) const {
  if ((index < 0) || std::cmp_greater_equal(index, size_of(value)))
    throw evaluation_error(ErrorCode::EvalIndex, "index out of range",
                           step.range);
  value = element_of(value, static_cast<std::size_t>(index));
}

Evaluated Executor::compare(const PlanExpr &expr) {
  // The subscripts of operand i lie from bounds[i] to bounds[i + 1]
  std::array<std::size_t, 3> bounds{subscripts_.size()};
  const Evaluated left = value(*expr.left);
  bounds[1] = subscripts_.size();
  const Evaluated right = value(*expr.right);
  bounds[2] = subscripts_.size();
  return compared(expr, left, right, bounds);
}

Evaluated Executor::compared(const PlanExpr &expr, const Evaluated &left,
                             const Evaluated &right,
                             const std::array<std::size_t, 3> &bounds) {
  // A failed comparison reports its first operand that is a path with a
  // location, which inside a quantifier must depend on its binder. Outside
  // one its first uniquely selected value comes next, but a witness does not
  // descend into a computed boolean.
  std::optional<std::pair<Cell, std::size_t>> selected;
  for (const bool paths : {true, false}) {
    if (selected ||
        (!paths && (!binders_.empty() || (expr.operand == Operand::Bool))))
      break;
    std::size_t at = 0;
    for (const auto &[operand, evaluated] :
         {std::pair{expr.left.get(), &left},
          std::pair{expr.right.get(), &right}}) {
      const std::size_t side = at++;
      if (selected || (paths && ((operand->kind != PlanExprKind::Path) ||
                                 !witnesses(*operand))))
        continue;
      if (const std::optional<Cell> located = location(*evaluated))
        selected = {*located, side};
    }
  }
  charge_compared(expr.operand, left, right);
  Evaluated compared{
      .truth = holds(expr.comparison, order(expr.operand, left, right))};
  if (selected) {
    compared.witness = selected->first;
    // The witness keeps the subscripts of its own operand
    compared.subscripts.assign(
        subscripts_.begin() +
            static_cast<std::ptrdiff_t>(bounds[selected->second]),
        subscripts_.begin() +
            static_cast<std::ptrdiff_t>(bounds[selected->second + 1]));
  }
  subscripts_.resize(bounds[0]);
  return compared;
}

void Executor::charge_compared(Operand operand, const Evaluated &a,
                               const Evaluated &b) {
  if (operand == Operand::String)
    charge_digits(std::min(text_of(a).size(), text_of(b).size()));
  else if (operand == Operand::BigInt)
    charge_digits(std::min(bigint_of(a).size(), bigint_of(b).size()));
}

std::strong_ordering Executor::order(Operand operand, const Evaluated &a,
                                     const Evaluated &b) const {
  switch (operand) {
  case Operand::Int:
    return a.integer <=> b.integer;
  case Operand::BigInt:
    return compare_bigint(bigint_of(a), bigint_of(b));
  case Operand::Float:
    return float_order(a.number, b.number);
  case Operand::String: {
    // Strings compare by their bytes
    const int compared = text_of(a).compare(text_of(b));
    return compared <=> 0;
  }
  case Operand::Bool:
    return a.truth <=> b.truth;
  }
  std::unreachable();
}

Evaluated Executor::rounded(const PlanExpr &expr) {
  const std::optional<std::int64_t> rounded =
      round_to_int(expr.function, operand(*expr.left).number);
  if (!rounded)
    throw evaluation_error(ErrorCode::EvalOverflow,
                           "the integer is outside the signed 64-bit range",
                           expr.op);
  return {.integer = *rounded};
}

Evaluated Executor::arithmetic(const PlanExpr &expr) {
  const Evaluated a = operand(*expr.left);
  const Evaluated b = operand(*expr.right);
  return calculated(expr, a, b);
}

Evaluated Executor::calculated(const PlanExpr &expr, const Evaluated &a,
                               const Evaluated &b) {
  if (expr.operand == Operand::Float)
    return {.number = calculate(expr, a.number, b.number)};
  // A bigint takes only `+` and `-`
  if (expr.operand == Operand::BigInt)
    return add(Operand::BigInt, a, b, expr.arithmetic, expr.op);
  return {.integer = calculate(expr, a.integer, b.integer)};
}

double Executor::calculate(const PlanExpr &expr, double a, double b) const {
  // Binary64 arithmetic rounded once, to a finite result
  double result = 0.0;
  switch (expr.arithmetic) {
  case Arithmetic::Add:
    result = a + b;
    break;
  case Arithmetic::Subtract:
    result = a - b;
    break;
  case Arithmetic::Multiply:
    result = a * b;
    break;
  case Arithmetic::Divide:
    if (b == 0.0)
      throw evaluation_error(ErrorCode::EvalDivision, "division by zero",
                             expr.op);
    result = a / b;
    break;
  case Arithmetic::Remainder:
    std::unreachable();
  }
  if (!std::isfinite(result))
    throw evaluation_error(ErrorCode::EvalNonfinite,
                           "the result is not a finite float", expr.op);
  return result;
}

std::int64_t Executor::calculate(const PlanExpr &expr, std::int64_t x,
                                 std::int64_t y) const {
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
  return *value;
}

Evaluated Executor::aggregate(const PlanExpr &expr) {
  const std::size_t mark = subscripts_.size();
  const Evaluated array = value(*expr.left);
  return aggregated(expr, array, mark);
}

/// Each element is demanded at the argument
Evaluated Executor::aggregated(const PlanExpr &expr, const Evaluated &array,
                               std::size_t mark) {
  const Bytes range = expr.left->range;
  const std::size_t size = size_of(array);
  switch (expr.function) {
  case Function::Size: {
    // A size is located by its array, but one that `flatten` gathers only
    // contributes to a subscript
    Evaluated counted{.integer = static_cast<std::int64_t>(size),
                      .source = location(array)};
    if (!counted.source)
      contribute(array);
    if (witnesses(*expr.left))
      counted.witness = counted.source;
    return counted;
  }
  case Function::Sum: {
    // Added in order from zero, a float one rounded at each step
    contribute(array);
    // An overflow fails below, where the elements are added again
    if (const auto ints = stored_ints(array)) {
      std::optional<std::int64_t> total = 0;
      for (auto at = ints->begin(); total && (at != ints->end()); ++at)
        total = checked_add(*total, *at);
      if (total) {
        work_.charge(size);
        return {.integer = *total};
      }
    }
    Evaluated sum = zero(expr.operand);
    for (std::size_t index = 0; index < size; index++) {
      work_.charge();
      sum = add(expr.operand, sum, demand(element_of(array, index), range),
                Arithmetic::Add, expr.op);
    }
    return sum;
  }
  case Function::Min:
  case Function::Max:
    return extremum(expr, array);
  case Function::Distinct: {
    Evaluated distinct = this->distinct(array, expr.operand, range);
    if (!witnesses(*expr.left))
      distinct.witness.reset();
    subscripted(distinct, mark);
    return distinct;
  }
  default:
    std::unreachable();
  }
}

/// Return the first least or greatest element of `array`, which keeps its
/// path and input
Evaluated Executor::extremum(const PlanExpr &expr, const Evaluated &array) {
  const bool least = expr.function == Function::Min;
  std::optional<Evaluated> best;
  const std::size_t size = size_of(array);
  if (const auto ints = stored_ints(array); ints && !ints->empty()) {
    work_.charge(size);
    // Of equal elements, the first is wanted
    const auto at = least ? std::ranges::min_element(*ints)
                          : std::ranges::max_element(*ints);
    return element_of(array, static_cast<std::size_t>(at - ints->begin()));
  }
  for (std::size_t index = 0; index < size; index++) {
    work_.charge();
    Evaluated element = demand(element_of(array, index), expr.left->range);
    if (best)
      charge_compared(expr.operand, element, *best);
    const std::strong_ordering compared =
        best ? order(expr.operand, element, *best)
             : std::strong_ordering::equal;
    if (!best || (least ? (compared < 0) : (compared > 0)))
      best = std::move(element);
  }
  if (!best)
    throw evaluation_error(ErrorCode::EvalEmpty, "the array has no elements",
                           expr.op);
  return std::move(*best);
}

std::optional<std::span<const std::int64_t>>
Executor::stored_ints(const Evaluated &array) const {
  if (array.gathered || !array.fields.empty())
    return std::nullopt;
  const Cell cell = array.cell();
  const SchemaNode &node = columns_.node(cell.column);
  const std::size_t element =
      (array.element == no_node) ? node.children.front() : array.element;
  const SchemaNode &held = columns_.node(element);
  if ((held.kind != Kind::Int) || held.may_be_absent)
    return std::nullopt;
  const Column &values = columns_.columns[cell.column];
  std::size_t first = values.offsets[cell.row];
  if (node.kind == Kind::Matrix) {
    if (cell.matrix_row() == nullptr)
      return std::nullopt;
    first += *cell.matrix_row() * values.shapes[cell.row].columns;
  }
  return std::span<const std::int64_t>(columns_.columns[element].ints)
      .subspan(first, size_of(array));
}

/// Return whether the scalars of `array` are distinct, with the first
/// repeated one as witness when they are not. The elements are demanded in
/// order, so a repeat before the first absent element decides.
Evaluated Executor::distinct(const Evaluated &array, Operand operand,
                             Bytes range) {
  scratch_.clear();
  texts_.clear();
  std::optional<Evaluated> absent;
  const std::size_t size = size_of(array);
  const std::optional<std::span<const std::int64_t>> ints = stored_ints(array);
  // Comparing the elements of a short array costs less than sorting them
  if (ints && (size <= 16)) {
    work_.charge(size);
    for (auto at = ints->begin(); at != ints->end(); ++at)
      if (std::find(ints->begin(), at, *at) != at)
        return {.truth = false,
                .witness = location(element_of(
                    array, static_cast<std::size_t>(at - ints->begin())))};
    return {.truth = true};
  }
  for (std::size_t index = 0; index < size; index++) {
    work_.charge();
    if (ints) {
      scratch_.emplace_back((*ints)[index], index);
      continue;
    }
    Evaluated element = element_of(array, index);
    if (element.absent) {
      absent = std::move(element);
      break;
    }
    // A bigint is its canonical text, so equal values have equal texts.
    // The elements of an array are stored, so the texts stay valid.
    // Each text is charged by its bytes once; sorting compares it a
    // logarithmic number of times, so the charge is within that factor
    if (operand == Operand::String) {
      texts_.emplace_back(text_of(element), index);
      charge_digits(texts_.back().first.size());
    } else if (operand == Operand::BigInt) {
      texts_.emplace_back(bigint_of(element), index);
      charge_digits(texts_.back().first.size());
    } else
      scratch_.emplace_back(sort_key(operand, element), index);
  }
  // The second of equal values that comes first in the array repeats
  const auto first_repeat = [&](auto &values) {
    std::ranges::sort(values);
    std::optional<std::size_t> repeated;
    for (std::size_t i = 1; i < values.size(); i++) {
      work_.charge();
      if ((values[i].first == values[i - 1].first) &&
          ((i < 2) || (values[i - 2].first != values[i].first)) &&
          (!repeated || (values[i].second < *repeated)))
        repeated = values[i].second;
    }
    return repeated;
  };
  const bool texts =
      (operand == Operand::String) || (operand == Operand::BigInt);
  const std::optional<std::size_t> repeated =
      texts ? first_repeat(texts_) : first_repeat(scratch_);
  if (repeated)
    return {.truth = false, .witness = location(element_of(array, *repeated))};
  if (absent)
    static_cast<void>(demand(std::move(*absent), range));
  return {.truth = true};
}

Evaluated Executor::flatten(const PlanExpr &expr) {
  const Evaluated array = value(*expr.left);
  return flattened(expr, array);
}

Evaluated Executor::flattened(const PlanExpr &expr, const Evaluated &array) {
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
  return {.gathered = std::move(elements),
          .source = array.gathered ? array.source : location(array)};
}

void Executor::bind_element(const PlanExpr &expr, const Evaluated &array,
                            std::size_t index) {
  work_.charge();
  push_frame();
  bindings_.emplace_back(element_of(array, index));
  binders_.push_back(expr.level);
}

void Executor::unbind_element() {
  binders_.pop_back();
  pop_frame();
}

/// Return whether all or any of the elements of an array satisfy the
/// condition, each bound in a scope of its own. A failing `all` is located
/// by its condition's witness, or else by the failing element; a failing
/// `any` by the array.
Evaluated Executor::quantifier(const PlanExpr &expr) {
  const std::size_t start = subscripts_.size();
  const Evaluated array = value(*expr.left);
  // The subscripts of the array come before those of an element
  const std::size_t collection = subscripts_.size();
  const bool all = expr.function == Function::All;
  Evaluated result;
  result.truth = all;
  const std::size_t size = size_of(array);
  for (std::size_t index = 0; index < size; index++) {
    bind_element(expr, array, index);
    const bool decided = decides(expr, collection, result);
    unbind_element();
    if (decided)
      break;
  }
  if (all || !result.truth)
    locate(expr, array, start, collection, result);
  return result;
}

bool Executor::decides(const PlanExpr &expr, std::size_t collection,
                       Evaluated &result) {
  const bool selected = !expr.filter || truth(*expr.filter);
  subscripts_.resize(collection);
  if (!selected)
    return false;
  Evaluated condition = value(*expr.right);
  subscripted(condition, collection);
  if (condition.truth == result.truth)
    return false;
  result.truth = condition.truth;
  if (!result.truth)
    blame(condition, result);
  return true;
}

void Executor::blame(Evaluated &condition, Evaluated &result) const {
  const auto &element = std::get<Evaluated>(bindings_.back());
  if (!condition.witness) {
    result.witness = location(element);
    return;
  }
  enclose(condition, element);
  result.witness = condition.witness;
  result.context = std::move(condition.context);
  result.subscripts = std::move(condition.subscripts);
}

void Executor::locate(const PlanExpr &expr, const Evaluated &array,
                      std::size_t start, std::size_t collection,
                      Evaluated &result) const {
  const bool all = expr.function == Function::All;
  if (!all)
    result.witness = location(array);
  if (result.witness)
    result.subscripts.insert(
        result.subscripts.begin(),
        subscripts_.begin() + static_cast<std::ptrdiff_t>(start),
        subscripts_.begin() + static_cast<std::ptrdiff_t>(collection));
  // A failing `all` descends into its failing element; the array of a
  // failing `any` locates only when it depends on the current binder
  if (!all && !witnesses(*expr.left)) {
    result.witness.reset();
    result.context.clear();
    result.subscripts.clear();
  }
}

/// The term is demanded at itself, and the sum fails at the function name
Evaluated Executor::summation(const PlanExpr &expr) {
  const Evaluated array = operand(*expr.left);
  const std::size_t collection = subscripts_.size();
  Evaluated sum = zero(expr.operand);
  const std::size_t size = size_of(array);
  for (std::size_t index = 0; index < size; index++) {
    bind_element(expr, array, index);
    add_term(expr, collection, sum);
  }
  return sum;
}

void Executor::add_term(const PlanExpr &expr, std::size_t collection,
                        Evaluated &sum) {
  const bool selected = !expr.filter || truth(*expr.filter);
  if (!selected) {
    subscripts_.resize(collection);
    unbind_element();
    return;
  }
  const Evaluated term = value(*expr.right);
  subscripts_.resize(collection);
  unbind_element();
  accumulate(expr, term, sum);
}

void Executor::accumulate(const PlanExpr &expr, const Evaluated &term,
                          Evaluated &sum) {
  sum = add(expr.operand, sum, term, Arithmetic::Add, expr.op);
}

void Executor::enclose(Evaluated &condition, const Evaluated &element) const {
  if (element.absent)
    return;
  const std::optional<Cell> at = location(element);
  if (!at || (at == condition.witness) ||
      (std::ranges::find(condition.context, *at) != condition.context.end()))
    return;
  condition.context.insert(condition.context.begin(), *at);
}

void Executor::subscripted(Evaluated &value, std::size_t mark) {
  if (value.witness)
    value.subscripts.insert(value.subscripts.end(),
                            subscripts_.begin() +
                                static_cast<std::ptrdiff_t>(mark),
                            subscripts_.end());
  subscripts_.resize(mark);
}

std::optional<Cell> Executor::named_by(const PlanExpr &at) {
  const Evaluated named = evaluate(at);
  const std::optional<Cell> located = location(named);
  return located ? located : named.stored;
}

/// Append the path from the value that `cell` stores to the part of it that
/// `cell` is
static void append_part(Path &path, const Cell &cell) {
  if (const std::size_t *row = cell.matrix_row())
    path.emplace_back(*row);
  else if (const PlanPathStep *member = cell.missing())
    path.emplace_back(std::string(member->name));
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
    append_part(path, cell);
    return path;
  }
  Path path = path_of(columns_, cell.column, cell.row);
  append_part(path, cell);
  return path;
}

Witness Executor::witness_of(Cell cell) const {
  Witness witness{.path = value_path(cell), .input_span = std::nullopt};
  if (cell.matrix_row() != nullptr) {
    if (const std::optional<std::size_t> at = start(cell))
      witness.input_span = input_span({.start = *at, .end = *at});
    return witness;
  }
  // A missing member has a path and no input
  if (cell.missing() != nullptr)
    return witness;
  while (plan_.kept[cell.column] && (cell.row < origins_[cell.column].size())) {
    const Origin origin = origins_[cell.column][cell.row];
    if (origin.kind == OriginKind::Value) {
      cell = origin.cell;
      continue;
    }
    if (origin.kind != OriginKind::None)
      witness.input_span = input_span(origin.bytes);
    break;
  }
  return witness;
}

Error Executor::check_failed(const PlanStmt &statement,
                             std::optional<Cell> witness,
                             const Seq<Cell> &context,
                             const Seq<Cell> &subscripts) const {
  ErrorDetails details{.spec_span = span_in(spec_, statement.keyword)};
  if (witness) {
    Witness selected = witness_of(*witness);
    details.path = std::move(selected.path);
    details.input_span = selected.input_span;
    // The quantifier elements, then the subscripts, each once and without
    // the witness
    Seq<Cell> shown;
    for (const Seq<Cell> *cells : {&context, &subscripts})
      for (const Cell cell : *cells)
        if ((cell != *witness) &&
            (std::ranges::find(shown, cell) == shown.end()))
          shown.push_back(cell);
    for (const Cell cell : shown)
      details.context.push_back(witness_of(cell));
  } else {
    const std::size_t start = records_.back().start();
    details.input_span = input_span({start, start});
    details.path = current_path();
  }
  return make_error(ErrorCode::CheckFailed, statement.message,
                    std::move(details), spec_, &input_);
}

} // namespace iris::detail
