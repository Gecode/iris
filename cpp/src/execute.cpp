#include "execute.hpp"

#include "executor.hpp"
#include "numbers.hpp"
#include "pattern.hpp"
#include "text.hpp"

#include <algorithm>
#include <cstdint>
#include <limits>
#include <optional>
#include <string>
#include <utility>

namespace iris::detail {

namespace {

/// The implementation's maximum of the work a read may do: a fixed allowance
/// and a multiple of the input size and the size of the plan, so that a read
/// with little input cannot repeat without end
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

Executor::Executor(const Plan &plan, const Text &spec, const Text &input,
                   const Params &params, const ReadOptions &options)
    : plan_(plan), spec_(spec), input_(input), params_(params),
      work_(work_limit(plan, input.bytes.size()), options.max_work),
      cursor_(input, spec, plan.input, work_), columns_(plan.schema),
      origins_(columns_.columns.size()) {}

void Executor::run(Sink &sink) {
  if (!plan_.instances) {
    // One instance, at index 0 without a key
    reader(*plan_.root);
    exhaust();
    columns_.work = work_;
    sink.accept_whole(std::move(columns_));
    return;
  }
  instances(*plan_.instances, sink);
  exhaust();
}

/*
 * Instances
 */

void Executor::instances(const PlanInstances &instances, Sink &sink) {
  work_.charge();
  push_frame();
  records_.push_back({.entry = cursor_.offset()});
  statements(plan_.root->body);
  std::optional<std::uint64_t> count;
  if (instances.count) {
    const std::int64_t value = integer(*instances.count);
    if (value < 0)
      throw evaluation_error(ErrorCode::EvalCount, "count is negative",
                             instances.count->range);
    count = static_cast<std::uint64_t>(value);
  }
  for (std::size_t index = 0;; index++) {
    work_.charge();
    if (count ? (index >= *count)
              : !has_next(instances.start, instances.start_keyword))
      break;
    // The record of an instance, the prefix's fields and its own, starts
    // where the instance does
    records_.back() = {.entry = cursor_.offset()};
    instance_ = index;
    std::optional<InstanceKey> key;
    try {
      key = instance(instances, !count);
    } catch (const Error &error) {
      throw ErrorAccess::in_instance(error, index);
    }
    instance_.reset();
    finish_record(0, records_.back().start());
    columns_.work = work_;
    sink.accept(index, std::move(key), std::exchange(rejection_, std::nullopt),
                columns_);
    // Only the prefix stays for the next instance
    columns_.columns[0].records = 0;
    if (plan_.kept[0])
      origins_[0].pop_back();
    for (std::size_t column = instances.first_column;
         column < columns_.columns.size(); column++) {
      columns_.clear(column);
      origins_[column].clear();
    }
  }
  records_.pop_back();
  pop_frame();
}

std::optional<InstanceKey> Executor::instance(const PlanInstances &instances,
                                              bool uncounted) {
  const std::size_t entry = cursor_.offset();
  push_frame();
  statements(instances.body);
  if (uncounted && (cursor_.offset() == entry))
    throw cursor_error(ErrorCode::NoProgress, "an instance read no input",
                       instances.keyword);
  std::optional<InstanceKey> key;
  if (instances.key) {
    const Evaluated value = evaluate(*instances.key);
    if (!value.absent) {
      if (instances.key_kind == Kind::Int)
        key.emplace(value.integer);
      else
        key.emplace(text_of(value), Allocator<char>().memory());
    }
  }
  pop_frame();
  return key;
}

void Executor::exhaust() {
  instance_.reset();
  if (const std::optional<Bytes> extra = cursor_.next_token())
    throw make_error(
        ErrorCode::TrailingInput, "input remains after the reader spec ends",
        {.input_span = input_span(*extra), .path = Path{}}, spec_, &input_);
  cursor_.validate_rest();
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
                     .input_span = input_span(bytes),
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
  // No witness is pending between statements
  subscripts_.clear();
  switch (statement.kind) {
  case PlanStmtKind::Read:
    read(statement);
    break;
  case PlanStmtKind::Compute:
    compute(statement);
    break;
  case PlanStmtKind::Let:
    let(statement);
    break;
  case PlanStmtKind::Check:
    check(statement);
    break;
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
  case PlanStmtKind::Param:
    path_.emplace_back(std::string_view(statement.name));
    bindings_.emplace_back(parameter(statement));
    path_.pop_back();
    break;
  }
}

void Executor::bind(Cell cell) { bindings_.emplace_back(binding(cell)); }

Binding Executor::binding(Cell cell) const {
  // A boolean keeps the place that locates it now
  if (columns_.node(cell.column).kind == Kind::Bool)
    return resolve(cell);
  return cell;
}

void Executor::read(const PlanStmt &statement) {
  if (statement.name.empty()) {
    static_cast<void>(reader(*statement.reader));
    return;
  }
  path_.emplace_back(std::string_view(statement.name));
  const std::size_t row = reader(*statement.reader);
  path_.pop_back();
  bind({.column = statement.reader->column, .row = row});
}

void Executor::compute(const PlanStmt &statement) {
  path_.emplace_back(std::string_view(statement.name));
  const Evaluated value = evaluate(*statement.expr);
  copy(value, statement.column, CopyMode::Alias, statement.expr->range);
  path_.pop_back();
  bind(
      {.column = statement.column, .row = columns_.size(statement.column) - 1});
}

void Executor::let(const PlanStmt &statement) {
  path_.emplace_back(std::string_view(statement.name));
  Evaluated value = evaluate(*statement.expr);
  path_.pop_back();
  // A local boolean keeps the context of its condition
  subscripted(value, 0);
  bindings_.emplace_back(std::move(value));
}

void Executor::check(const PlanStmt &statement) {
  // A rejected instance skips its later checks, but goes on reading
  if (rejection_)
    return;
  Evaluated value = this->value(*statement.expr);
  subscripted(value, 0);
  if (value.truth)
    return;
  // The location is evaluated only when the check fails, and has no context
  Error failed = statement.at
                     ? check_failed(statement, named_by(*statement.at), {}, {})
                     : check_failed(statement, value.witness, value.context,
                                    value.subscripts);
  if (!instance_)
    throw failed;
  rejection_ = ErrorAccess::in_instance(failed, *instance_);
}

/*
 * Parameters
 */

Evaluated Executor::parameter(const PlanStmt &statement) {
  const PlanReader &reader = *statement.reader;
  Evaluated value;
  if (const std::optional<std::string_view> text =
          params_.get(statement.name)) {
    if (!argument(reader, *text, value))
      throw parameter_error(statement,
                            "the argument does not fit the parameter");
  } else if (statement.expr) {
    value = this->value(*statement.expr);
  } else {
    throw parameter_error(statement, "the parameter needs an argument");
  }
  const Limits limits = this->limits(reader);
  bool admitted = true;
  switch (reader.scalar) {
  case ScalarKind::Int:
    admitted = limits.admits(value.integer);
    break;
  case ScalarKind::BigInt:
    admitted = limits.admits_bigint(bigint_of(value));
    break;
  case ScalarKind::Float:
    admitted = limits.admits(value.number);
    break;
  case ScalarKind::Vocabulary:
    admitted = reader.word_index.find(text_of(value)).has_value();
    break;
  default:
    break;
  }
  if (!admitted)
    throw parameter_error(statement, "the value is outside the declared range");
  return value;
}

bool Executor::argument(const PlanReader &reader, std::string_view text,
                        Evaluated &value) {
  work_.charge(text.size());
  if (text.empty() || find_invalid_utf8(text) ||
      (text.find_first_of(" \t\n") != std::string_view::npos) ||
      std::ranges::any_of(plan_.input.separators, [&](const String &separator) {
        return text.contains(std::string_view(separator));
      }))
    return false;
  switch (reader.scalar) {
  case ScalarKind::Int: {
    const std::optional<std::int64_t> integer = parse_int(text);
    value.integer = integer.value_or(0);
    return integer.has_value();
  }
  case ScalarKind::BigInt: {
    std::optional<String> digits = parse_bigint(text);
    if (digits)
      value.digits = std::move(*digits);
    return digits.has_value();
  }
  case ScalarKind::Float:
    return read_float(text, value.number) == NumberRead::Value;
  default:
    value.text = text;
    return true;
  }
}

Error Executor::parameter_error(const PlanStmt &statement,
                                std::string_view message) const {
  return make_error(ErrorCode::CallParameter, message,
                    {.spec_span = span_in(spec_, statement.keyword)}, spec_);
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
  Seq<Binding> exported;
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
  case PlanReaderKind::Chars:
    return chars(reader);
  case PlanReaderKind::Line: {
    begin_line(reader.range);
    const std::size_t row = this->reader(*reader.element);
    end_line(reader.range);
    return row;
  }
  case PlanReaderKind::Pattern:
    return captured(reader);
  }
  std::unreachable();
}

std::size_t Executor::captured(const PlanReader &reader) {
  push_frame();
  records_.push_back({.entry = cursor_.offset()});
  pattern(reader);
  const std::size_t start = close_record();
  pop_frame();
  return finish_record(reader.column, start);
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
  const RecordStart done = std::move(records_.back());
  records_.pop_back();
  if (done.first_token)
    note_read(*done.first_token);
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
      bind({.column = scalar.column, .row = row});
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

std::size_t Executor::scalar(const PlanReader &reader,
                             std::optional<Limits> &limits) {
  if (!limits)
    limits = this->limits(reader);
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
  const std::size_t row = store(reader, *limits, bytes);
  cursor_.consume(end);
  return row;
}

std::size_t Executor::chars(const PlanReader &reader) {
  const std::size_t entry = cursor_.offset();
  const std::size_t element = columns_.node(reader.column).children.front();
  // Lines are checked for UTF-8 before they are read
  const Bytes line = cursor_.rest_of_line();
  std::size_t at = 0;
  for (std::size_t offset = line.start; offset < line.end; at++) {
    work_.charge();
    const std::size_t size =
        decode_character(input_.bytes.substr(offset, line.end - offset)).size;
    const Bytes symbol{.start = offset, .end = offset + size};
    offset = symbol.end;
    if (reader.words.empty()) {
      store_text(element, symbol);
      continue;
    }
    const std::optional<std::size_t> found =
        reader.word_index.find(input_text(symbol));
    if (!found) {
      path_.emplace_back(at);
      throw input_error(ErrorCode::InputSymbol,
                        "the character is not in the alphabet", reader.range,
                        symbol);
    }
    if (reader.index_base)
      store_integer(element,
                    *reader.index_base + static_cast<std::int64_t>(*found),
                    symbol);
    else
      store_text(element, symbol);
  }
  cursor_.consume(line.end);
  Column &column = columns_.columns[reader.column];
  column.offsets.push_back(columns_.size(element));
  finish_collection(reader.column, entry);
  return column.offsets.size() - 2;
}

Limits Executor::limits(const PlanReader &reader) {
  // The bounds are evaluated from left to right
  Limits limits;
  if ((reader.scalar == ScalarKind::Int) ||
      (reader.scalar == ScalarKind::Decimal)) {
    // An exclusive bound at an end of the range leaves no int
    bool empty = false;
    if (reader.lower) {
      const std::int64_t lower = integer(*reader.lower);
      empty = reader.lower_exclusive && (lower == limits.greatest);
      limits.least = lower + ((reader.lower_exclusive && !empty) ? 1 : 0);
    }
    if (reader.upper) {
      const std::int64_t upper = integer(*reader.upper);
      const bool none = reader.exclusive &&
                        (upper == std::numeric_limits<std::int64_t>::min());
      limits.greatest = upper - ((reader.exclusive && !none) ? 1 : 0);
      empty = empty || none;
    }
    if (empty) {
      limits.least = std::numeric_limits<std::int64_t>::max();
      limits.greatest = std::numeric_limits<std::int64_t>::min();
    }
    if (reader.adjustment)
      limits.adjustment = integer(*reader.adjustment);
    return limits;
  }
  const auto limit = [&](const PlanExpr &bound, bool exclusive) {
    const Evaluated end = settled(bound);
    Limit result{.number = end.number, .exclusive = exclusive};
    if (reader.scalar == ScalarKind::BigInt)
      result.digits = bigint_of(end);
    return result;
  };
  if (reader.lower)
    limits.lower = limit(*reader.lower, reader.lower_exclusive);
  if (reader.upper)
    limits.upper = limit(*reader.upper, reader.exclusive);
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
  case ScalarKind::Vocabulary: {
    const std::optional<std::size_t> found =
        reader.word_index.find(input_text(bytes));
    if (!found)
      throw input_error(ErrorCode::InputSymbol,
                        "the word is not in the vocabulary", reader.range,
                        bytes);
    if (reader.index_base)
      return store_integer(
          reader.column, *reader.index_base + static_cast<std::int64_t>(*found),
          bytes);
    break;
  }
  case ScalarKind::Layouts:
    if (!reader.word_index.find(input_text(bytes)))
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
  if (records_.empty() || records_.back().first_token)
    return;
  RecordStart &record = records_.back();
  record.first_token = start;
  for (const Cell cell : record.computed)
    origins_[cell.column].set(
        cell.row,
        {.kind = OriginKind::Start, .bytes = {.start = start, .end = start}});
  record.computed.clear();
}

Origin Executor::computed(std::size_t column) {
  RecordStart &record = records_.back();
  if (!record.first_token && plan_.kept[column])
    record.computed.push_back(
        {.column = column, .row = origins_[column].size()});
  const std::size_t at = record.start();
  return {.kind = OriginKind::Start, .bytes = {.start = at, .end = at}};
}

void execute(const Plan &plan, const Text &spec, const Text &input,
             const Params &params, const ReadOptions &options, Sink &sink) {
  Executor(plan, spec, input, params, options).run(sink);
}

} // namespace iris::detail
