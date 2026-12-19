#include "execute.hpp"

#include "executor.hpp"
#include "numbers.hpp"
#include "pattern.hpp"
#include "text.hpp"

#include <algorithm>
#include <limits>
#include <string>
#include <utility>

namespace iris::detail {

namespace {

/// The work a read may do: a fixed allowance and a multiple of the input
/// size and the size of the plan, so that a read with little input cannot
/// repeat without end
std::uint64_t work_limit(const Plan &plan, std::size_t input_size) {
  constexpr std::uint64_t base = std::uint64_t{1} << 22;
  constexpr std::uint64_t per_byte = 16;
  const std::uint64_t scale = (input_size + 1) * (plan.size + 1);
  if (scale > (std::numeric_limits<std::uint64_t>::max() - base) / per_byte)
    return std::numeric_limits<std::uint64_t>::max();
  return base + (per_byte * scale);
}

/// Return whether `text` is one or more copies of `symbol`
bool repeats(std::string_view text, std::string_view symbol) {
  if (text.empty() || (text.size() % symbol.size() != 0))
    return false;
  for (std::size_t at = 0; at < text.size(); at += symbol.size())
    if (text.substr(at, symbol.size()) != symbol)
      return false;
  return true;
}

} // namespace

bool Limits::admits_bigint(std::string_view value) const {
  if (lower) {
    const std::strong_ordering order = compare_bigint(value, lower->digits);
    if (lower->exclusive ? (order <= 0) : (order < 0))
      return false;
  }
  if (upper) {
    const std::strong_ordering order = compare_bigint(value, upper->digits);
    if (upper->exclusive ? (order >= 0) : (order > 0))
      return false;
  }
  return true;
}

Executor::Executor(const Plan &plan, const Text &spec, const Text &input)
    : plan_(plan), spec_(spec), input_(input),
      work_(work_limit(plan, input.bytes.size())),
      cursor_(input, spec, plan.input, work_), columns_(plan.schema),
      origins_(columns_.columns.size()) {}

Columns Executor::run() {
  reader(*plan_.root);
  if (const std::optional<Bytes> extra = cursor_.next_token())
    throw make_error(ErrorCode::TrailingInput,
                     "input remains after the reader spec ends",
                     {.input_span = span_in(input_, *extra), .path = Path{}},
                     spec_, &input_);
  cursor_.validate_rest();
  return std::move(columns_);
}

/*
 * Errors
 */

Path Executor::current_path() const {
  // A keyed payload continues the path before its temporary part
  Path path;
  for (const auto &part : path_) {
    if (const auto *name = std::get_if<std::string_view>(&part))
      path.emplace_back(std::string(*name));
    else if (const auto *index = std::get_if<std::size_t>(&part))
      path.emplace_back(*index);
  }
  return path;
}

Error Executor::input_error(ErrorCode code, std::string_view message,
                            Bytes range, Bytes bytes) const {
  return make_error(code, message,
                    {.spec_span = span_in(spec_, range),
                     .input_span = span_in(input_, bytes),
                     .path = current_path()},
                    spec_, &input_);
}

Error Executor::cursor_error(ErrorCode code, std::string_view message,
                             Bytes range) const {
  return input_error(code, message, range,
                     {.start = cursor_.offset(), .end = cursor_.offset()});
}

Error Executor::evaluation_error(ErrorCode code, std::string_view message,
                                 Bytes range) const {
  return make_error(
      code, message,
      {.spec_span = span_in(spec_, range), .path = current_path()}, spec_,
      &input_);
}

/*
 * Statements, records and lines
 */

void Executor::pop_frame() {
  bindings_.resize(frames_.back());
  frames_.pop_back();
}

void Executor::statements(const Seq<Node<PlanStmt>> &body) {
  for (const Node<PlanStmt> &statement : body)
    this->statement(*statement);
}

void Executor::statement(const PlanStmt &statement) {
  work_.charge();
  switch (statement.kind) {
  case PlanStmtKind::Read: {
    if (statement.name.empty()) {
      static_cast<void>(reader(*statement.reader));
      break;
    }
    path_.emplace_back(std::string_view(statement.name));
    const std::size_t row = reader(*statement.reader);
    path_.pop_back();
    bindings_.push_back(
        resolve({.column = statement.reader->column, .row = row}));
    break;
  }
  case PlanStmtKind::Compute: {
    path_.emplace_back(std::string_view(statement.name));
    const Evaluated value = evaluate(*statement.expr);
    copy(value, statement.column, CopyMode::Alias, statement.expr->range);
    path_.pop_back();
    bindings_.push_back(resolve({.column = statement.column,
                                 .row = columns_.size(statement.column) - 1}));
    break;
  }
  case PlanStmtKind::Let: {
    path_.emplace_back(std::string_view(statement.name));
    Evaluated value = evaluate(*statement.expr);
    path_.pop_back();
    bindings_.push_back(value);
    break;
  }
  case PlanStmtKind::Check: {
    const Evaluated value = this->value(*statement.expr);
    if (value.truth)
      break;
    // The location is evaluated only when the check fails, and has no
    // context
    if (statement.at)
      throw check_failed(statement, location(evaluate(*statement.at)), {});
    throw check_failed(statement, value.witness, value.context);
  }
  case PlanStmtKind::Expect:
    expect(statement);
    break;
  case PlanStmtKind::SkipBlankLines:
    finish_line(statement.keyword);
    cursor_.skip_blank_lines();
    break;
  case PlanStmtKind::LineOf:
    line_of(statement);
    break;
  case PlanStmtKind::LineBlock:
  case PlanStmtKind::LinePattern:
    line_statement(statement);
    break;
  case PlanStmtKind::Sections:
    sections(statement);
    break;
  }
}

void Executor::line_statement(const PlanStmt &statement) {
  const bool block = statement.kind == PlanStmtKind::LineBlock;
  if (block)
    begin_line(statement.keyword);
  push_frame();
  if (block)
    statements(statement.body);
  else
    pattern(*statement.reader);
  Seq<Evaluated> exported;
  for (const std::size_t slot : statement.exports)
    exported.push_back(bindings_[frames_.back() + slot]);
  pop_frame();
  if (block)
    end_line(statement.keyword);
  bindings_.insert(bindings_.end(), exported.begin(), exported.end());
}

void Executor::expect(const PlanStmt &statement) {
  const std::optional<Bytes> token = cursor_.next_token();
  if (!token)
    throw cursor_error(ErrorCode::InputMissing, "expected a literal token",
                       statement.literal);
  if (input_text(*token) != std::string_view(statement.text))
    throw input_error(ErrorCode::InputLiteral,
                      "the token does not match the expected literal",
                      statement.literal, *token);
  cursor_.consume(token->end);
  note_read(token->start);
}

void Executor::line_of(const PlanStmt &statement) {
  begin_line(statement.keyword);
  const Bytes line = cursor_.trimmed_rest();
  work_.charge(line.end - line.start);
  if (!repeats(input_text(line), statement.text))
    throw input_error(ErrorCode::InputLiteral,
                      "the line does not match the repeated character",
                      statement.literal, line);
  note_read(line.start);
  cursor_.consume(cursor_.rest_of_line().end);
  end_line(statement.keyword);
}

std::size_t Executor::reader(const PlanReader &reader) {
  work_.charge();
  switch (reader.kind) {
  case PlanReaderKind::Scalar:
    return scalar(reader);
  case PlanReaderKind::Block:
    return block(reader);
  case PlanReaderKind::Repeat:
    return repeat(reader);
  case PlanReaderKind::Matrix:
    return matrix(reader);
  case PlanReaderKind::Keyed:
    return keyed_rows(reader);
  case PlanReaderKind::Conditional:
    return conditional(reader);
  case PlanReaderKind::Choice:
    return choice(reader);
  case PlanReaderKind::Line: {
    begin_line(reader.range);
    const std::size_t row = this->reader(*reader.element);
    end_line(reader.range);
    return row;
  }
  case PlanReaderKind::Pattern: {
    push_frame();
    records_.push_back({.entry = cursor_.offset()});
    pattern(reader);
    const std::size_t start = close_record();
    pop_frame();
    return finish_record(reader.column, start);
  }
  }
  std::unreachable();
}

std::size_t Executor::block(const PlanReader &reader) {
  push_frame();
  records_.push_back({.entry = cursor_.offset()});
  statements(reader.body);
  const std::size_t start = close_record();
  pop_frame();
  return finish_record(reader.column, start);
}

std::size_t Executor::close_record() {
  const RecordStart done = records_.back();
  records_.pop_back();
  if (!records_.empty() && !records_.back().first_token)
    records_.back().first_token = done.first_token;
  return done.start();
}

std::size_t Executor::finish_record(std::size_t column, std::size_t start) {
  added(column,
        {.kind = OriginKind::Start, .bytes = {.start = start, .end = start}});
  return columns_.columns[column].records++;
}

void Executor::pattern(const PlanReader &reader) {
  begin_line(reader.range);
  const Bytes line = cursor_.trimmed_rest();
  work_.charge(line.end - line.start + reader.parts.size());
  captures_.clear();
  if (!match_pattern(input_.bytes, line, reader.parts, captures_))
    throw input_error(ErrorCode::InputLiteral,
                      "the line does not match the pattern", reader.literal,
                      line);
  std::size_t capture = 0;
  for (const PlanPatternPart &part : reader.parts) {
    if (part.kind != PatternPartKind::Capture)
      continue;
    work_.charge();
    const Bytes bytes = captures_[capture++];
    const PlanReader &scalar = *part.reader;
    const bool named = !part.name.empty();
    if (named)
      path_.emplace_back(std::string_view(part.name));
    const Limits limits = this->limits(scalar);
    const std::size_t row = store(scalar, limits, bytes);
    if (named) {
      path_.pop_back();
      bindings_.push_back(resolve({.column = scalar.column, .row = row}));
    }
  }
  cursor_.consume(cursor_.rest_of_line().end);
  end_line(reader.range);
}

void Executor::finish_line(Bytes keyword) {
  if (const std::optional<Bytes> extra = cursor_.finish_line())
    throw input_error(ErrorCode::InputLineExtra,
                      "unexpected input at the end of the line", keyword,
                      *extra);
}

void Executor::begin_line(Bytes keyword) {
  finish_line(keyword);
  if (!cursor_.enter_line())
    throw cursor_error(ErrorCode::InputMissing, "expected a line", keyword);
}

void Executor::end_line(Bytes keyword) {
  if (const std::optional<Bytes> extra = cursor_.leave_line())
    throw input_error(ErrorCode::InputLineExtra,
                      "unexpected input at the end of the line", keyword,
                      *extra);
}

/*
 * Scalars
 */

std::size_t Executor::scalar(const PlanReader &reader) {
  const Limits limits = this->limits(reader);
  Bytes bytes;
  std::size_t end = 0;
  switch (reader.scalar) {
  case ScalarKind::Raw:
    bytes = cursor_.rest_of_line();
    end = bytes.end;
    work_.charge(bytes.end - bytes.start);
    break;
  case ScalarKind::Rest:
    bytes = cursor_.trimmed_rest();
    end = cursor_.rest_of_line().end;
    work_.charge(end - cursor_.offset());
    break;
  case ScalarKind::Int:
  case ScalarKind::BigInt:
  case ScalarKind::Float:
  case ScalarKind::Decimal:
  case ScalarKind::Layouts:
  case ScalarKind::Word:
  case ScalarKind::Vocabulary:
    bytes = token(reader);
    end = bytes.end;
    break;
  }
  const std::size_t row = store(reader, limits, bytes);
  cursor_.consume(end);
  return row;
}

Limits Executor::limits(const PlanReader &reader) {
  // The bounds are evaluated from left to right
  const auto limit = [&](const PlanExpr &bound, bool exclusive) {
    const Evaluated end = value(bound);
    Limit limit{
        .integer = end.integer, .number = end.number, .exclusive = exclusive};
    if (reader.scalar == ScalarKind::BigInt)
      limit.digits = bigint_of(end);
    return limit;
  };
  Limits limits;
  if (reader.lower)
    limits.lower = limit(*reader.lower, reader.lower_exclusive);
  if (reader.upper)
    limits.upper = limit(*reader.upper, reader.exclusive);
  if (reader.adjustment)
    limits.adjustment = integer(*reader.adjustment);
  return limits;
}

Bytes Executor::token(const PlanReader &reader) {
  const std::optional<Bytes> token = cursor_.next_token();
  if (!token) {
    std::string_view expected = "expected a word";
    switch (reader.scalar) {
    case ScalarKind::Int:
    case ScalarKind::BigInt:
      expected = "expected an integer";
      break;
    case ScalarKind::Float:
    case ScalarKind::Decimal:
      expected = "expected a number";
      break;
    case ScalarKind::Layouts:
      expected = "expected a layout word";
      break;
    case ScalarKind::Vocabulary:
      expected = "expected a listed word";
      break;
    default:
      break;
    }
    throw cursor_error(ErrorCode::InputMissing, expected, reader.range);
  }
  return *token;
}

std::size_t Executor::store(const PlanReader &reader, const Limits &limits,
                            Bytes bytes) {
  const auto bounded = [&](bool admitted) {
    if (!admitted)
      throw input_error(ErrorCode::InputBounds,
                        "the number is outside the declared range",
                        reader.range, bytes);
  };
  switch (reader.scalar) {
  case ScalarKind::Int: {
    const std::int64_t value = check_integer(
        limits, parse_integer(reader.range, bytes), reader, bytes);
    return store_integer(reader.column, value, bytes);
  }
  case ScalarKind::BigInt: {
    const String value = parse_big(reader.range, bytes);
    bounded(limits.admits_bigint(value));
    return store_bigint(reader.column, value, bytes);
  }
  case ScalarKind::Float: {
    const double value = parse_number(reader.range, bytes);
    bounded(limits.admits(value));
    return store_float(reader.column, value, bytes);
  }
  case ScalarKind::Decimal: {
    const std::int64_t value = parse_decimal(reader, bytes);
    bounded(limits.admits(value));
    return store_integer(reader.column, value, bytes);
  }
  case ScalarKind::Vocabulary:
    if (std::ranges::find(reader.words, input_text(bytes)) ==
        reader.words.end())
      throw input_error(ErrorCode::InputSymbol,
                        "the word is not in the vocabulary", reader.range,
                        bytes);
    break;
  case ScalarKind::Layouts:
    if (std::ranges::find(reader.layouts, input_text(bytes),
                          &LayoutEntry::word) == reader.layouts.end())
      throw input_error(ErrorCode::InputSymbol, "the word names no layout",
                        reader.range, bytes);
    break;
  default:
    break;
  }
  return store_text(reader.column, bytes);
}

double Executor::parse_number(Bytes range, Bytes bytes) const {
  double value = 0.0;
  switch (read_float(input_text(bytes), value)) {
  case NumberRead::Value:
    return value;
  case NumberRead::Overflow:
    throw input_error(ErrorCode::InputOverflow,
                      "the number is too large for a float", range, bytes);
  default:
    throw input_error(ErrorCode::InputToken, "expected a number", range, bytes);
  }
}

std::int64_t Executor::parse_decimal(const PlanReader &reader,
                                     Bytes bytes) const {
  std::int64_t value = 0;
  switch (read_decimal(input_text(bytes), reader.places, value)) {
  case NumberRead::Value:
    return value;
  case NumberRead::Places:
    throw input_error(ErrorCode::InputOverflow,
                      "the decimal has more places than the reader",
                      reader.range, bytes);
  case NumberRead::Overflow:
    throw input_error(ErrorCode::InputOverflow,
                      "the decimal is outside the signed 64-bit range",
                      reader.range, bytes);
  default:
    throw input_error(ErrorCode::InputToken, "expected a number", reader.range,
                      bytes);
  }
}

std::int64_t Executor::parse_integer(Bytes range, Bytes bytes) const {
  const std::string_view text = input_text(bytes);
  if (const std::optional<std::int64_t> value = parse_int(text))
    return *value;
  // A long run of digits overflows before the parser reaches a non-digit
  const std::string_view digits =
      (!text.empty() && is_sign(text[0])) ? text.substr(1) : text;
  if (!digits.empty() && std::ranges::all_of(digits, is_digit))
    throw input_error(ErrorCode::InputOverflow,
                      "the integer is outside the signed 64-bit range", range,
                      bytes);
  throw input_error(ErrorCode::InputToken, "expected an integer", range, bytes);
}

std::int64_t Executor::check_integer(const Limits &limits, std::int64_t value,
                                     const PlanReader &reader,
                                     Bytes bytes) const {
  if (!limits.admits(value))
    throw input_error(ErrorCode::InputBounds,
                      "the integer is outside the declared range", reader.range,
                      bytes);
  if (!limits.adjustment)
    return value;
  const std::optional<std::int64_t> adjusted =
      checked_sub(value, *limits.adjustment);
  if (!adjusted)
    throw evaluation_error(ErrorCode::EvalOverflow, "integer overflow",
                           reader.subtract);
  return *adjusted;
}

std::size_t Executor::store_integer(std::size_t column, std::int64_t value,
                                    Bytes bytes) {
  Column &values = columns_.columns[column];
  values.ints.push_back(value);
  added(column, {.kind = OriginKind::Token, .bytes = bytes});
  note_read(bytes.start);
  return values.ints.size() - 1;
}

std::size_t Executor::store_float(std::size_t column, double value,
                                  Bytes bytes) {
  Column &values = columns_.columns[column];
  values.floats.push_back(value);
  added(column, {.kind = OriginKind::Token, .bytes = bytes});
  note_read(bytes.start);
  return values.floats.size() - 1;
}

String Executor::parse_big(Bytes range, Bytes bytes) const {
  std::optional<String> value = parse_bigint(input_text(bytes));
  if (!value)
    throw input_error(ErrorCode::InputToken, "expected an integer", range,
                      bytes);
  return std::move(*value);
}

std::size_t Executor::store_bigint(std::size_t column, std::string_view value,
                                   Bytes bytes) {
  Column &values = columns_.columns[column];
  values.push_text(value);
  added(column, {.kind = OriginKind::Token, .bytes = bytes});
  note_read(bytes.start);
  return values.offsets.size() - 2;
}

std::size_t Executor::store_text(std::size_t column, Bytes bytes) {
  Column &values = columns_.columns[column];
  values.push_text(input_text(bytes));
  added(column, {.kind = OriginKind::Token, .bytes = bytes});
  note_read(bytes.start);
  return values.offsets.size() - 2;
}

void Executor::note_read(std::size_t start) {
  if (!records_.empty() && !records_.back().first_token)
    records_.back().first_token = start;
}

Columns execute(const Plan &plan, const Text &spec, const Text &input) {
  return Executor(plan, spec, input).run();
}

} // namespace iris::detail
