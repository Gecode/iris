#include "executor.hpp"

#include "numbers.hpp"

#include <algorithm>
#include <utility>

namespace iris::detail {

// Expressions (spec/1.0/values.md): checked integer arithmetic, comparisons,
// short-circuit logic, paths and the functions of arrays, with the value
// that a failed check reports.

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

} // namespace

Evaluated Executor::evaluate(const PlanExpr &expr) {
  work_.charge();
  switch (expr.kind) {
  case PlanExprKind::Int:
    return {.integer = expr.value};
  case PlanExprKind::String:
    return {.text = expr.text};
  case PlanExprKind::Path:
    return path(expr);
  case PlanExprKind::Negate: {
    const std::optional<std::int64_t> value = checked_neg(integer(*expr.left));
    if (!value)
      throw evaluation_error(ErrorCode::EvalOverflow, "integer overflow",
                             expr.op);
    return {.integer = *value};
  }
  case PlanExprKind::Arithmetic:
    return arithmetic(expr);
  case PlanExprKind::Compare:
    return compare(expr);
  case PlanExprKind::Logical: {
    Evaluated left = evaluate(*expr.left);
    const bool decided =
        (expr.logical == Logical::And) ? !left.truth : left.truth;
    return decided ? left : evaluate(*expr.right);
  }
  case PlanExprKind::Length: {
    const Evaluated value = evaluate(*expr.left);
    const std::string_view text = text_of(value);
    work_.charge(text.size());
    return {.integer = scalars(text)};
  }
  case PlanExprKind::Aggregate:
    return aggregate(expr);
  }
  std::unreachable();
}

std::string_view Executor::text_of(const Evaluated &value) const {
  if (value.stored)
    return columns_.columns[value.stored->column].text(value.stored->row);
  return value.text;
}

Selection Executor::select(const PlanExpr &expr) {
  // A path that selects rows starts from a stored binding
  const Cell cell =
      bindings_[frames_[expr.level] + expr.slot].stored.value_or(Cell{});
  Selection at{.column = cell.column, .first = cell.row, .last = cell.row + 1};
  for (const PlanPathStep &step : expr.steps) {
    switch (step.kind) {
    case PathStepKind::Field:
      at.field(columns_, step.field);
      break;
    case PathStepKind::Cross:
      static_cast<void>(at.cross(columns_));
      break;
    case PathStepKind::Subscript: {
      const std::int64_t index = integer(*step.subscript);
      const Seq<std::size_t> &offsets = columns_.columns[at.column].offsets;
      const std::size_t first = offsets[at.first];
      const std::size_t size = offsets[at.first + 1] - first;
      if ((index < 0) || std::cmp_greater_equal(index, size))
        throw evaluation_error(ErrorCode::EvalIndex, "index out of range",
                               step.range);
      const std::size_t row = first + static_cast<std::size_t>(index);
      at = {.column = columns_.node(at.column).children.front(),
            .first = row,
            .last = row + 1};
      break;
    }
    }
  }
  return at;
}

Evaluated Executor::path(const PlanExpr &expr) {
  const Evaluated &bound = bindings_[frames_[expr.level] + expr.slot];
  if (!bound.stored)
    return bound;
  const Selection at = select(expr);
  const Cell cell{.column = at.column, .row = at.first};
  Evaluated value{.stored = cell, .witness = cell};
  if (columns_.node(at.column).kind == Kind::Int)
    value.integer = columns_.columns[at.column].ints[at.first];
  return value;
}

Evaluated Executor::compare(const PlanExpr &expr) {
  const Evaluated left = evaluate(*expr.left);
  const Evaluated right = evaluate(*expr.right);
  // A failed comparison reports the operand read from the input, if any
  std::optional<Cell> witness;
  for (const Evaluated *operand : {&left, &right})
    if (operand->witness && !witness && from_token(*operand->witness))
      witness = operand->witness;
  if (!witness)
    witness = left.witness ? left.witness : right.witness;
  return {.truth = holds(expr.comparison, left.integer, right.integer),
          .witness = witness};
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

Evaluated Executor::aggregate(const PlanExpr &expr) {
  const Selection at = select(*expr.left);
  const Seq<std::int64_t> &values = columns_.columns[at.column].ints;
  switch (expr.function) {
  case Function::Size:
    return {.integer = static_cast<std::int64_t>(at.last - at.first)};
  case Function::Sum: {
    std::int64_t sum = 0;
    for (std::size_t row = at.first; row < at.last; row++) {
      work_.charge();
      const std::optional<std::int64_t> next = checked_add(sum, values[row]);
      if (!next)
        throw evaluation_error(ErrorCode::EvalOverflow, "integer overflow",
                               expr.op);
      sum = *next;
    }
    return {.integer = sum};
  }
  case Function::Min:
  case Function::Max: {
    if (at.first == at.last)
      throw evaluation_error(ErrorCode::EvalEmpty, "the array has no elements",
                             expr.op);
    std::size_t best = at.first;
    for (std::size_t row = at.first + 1; row < at.last; row++) {
      work_.charge();
      if ((expr.function == Function::Min) ? (values[row] < values[best])
                                           : (values[row] > values[best]))
        best = row;
    }
    const Cell cell{.column = at.column, .row = best};
    return {.stored = cell, .integer = values[best], .witness = cell};
  }
  case Function::Distinct:
    return distinct(at);
  }
  std::unreachable();
}

Evaluated Executor::distinct(const Selection &at) {
  const Seq<std::int64_t> &values = columns_.columns[at.column].ints;
  scratch_.clear();
  for (std::size_t row = at.first; row < at.last; row++) {
    work_.charge();
    scratch_.emplace_back(values[row], row);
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
  if (!repeated)
    return {.truth = true};
  return {.truth = false,
          .witness = Cell{.column = at.column, .row = *repeated}};
}

bool Executor::from_token(Cell cell) const {
  while (!sources_[cell.column].empty()) {
    const std::optional<Cell> alias = sources_[cell.column][cell.row].alias;
    if (!alias)
      return false;
    cell = *alias;
  }
  return true;
}

Error Executor::check_failed(const PlanStmt &statement,
                             std::optional<Cell> witness) const {
  ErrorDetails details{.spec_span = span_in(spec_, statement.keyword)};
  if (witness) {
    Cell cell = *witness;
    while (true) {
      if (!sources_[cell.column].empty()) {
        const Source &source = sources_[cell.column][cell.row];
        if (source.alias) {
          cell = *source.alias;
          continue;
        }
        details.input_span =
            span_in(input_, {source.record_start, source.record_start});
      } else {
        details.input_span = span_in(input_, spans_[cell.column][cell.row]);
      }
      details.path = path_of(columns_, cell.column, cell.row);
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
