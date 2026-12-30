#include "executor.hpp"

#include <algorithm>
#include <utility>

namespace iris::detail {

// Repetition (spec/1.0/reading.md, repetition): evaluated and read counts,
// open repetition, blank-line delimiters and sentinels. Elements are
// appended as they are read; a count reserves no more storage than the rest
// of the input could fill.

std::size_t Executor::repeat(const PlanReader &reader) {
  const std::size_t entry = cursor_.offset();
  std::optional<Limits> limits;
  switch (reader.form) {
  case RepeatForm::Count: {
    const std::int64_t count = integer(*reader.count);
    if (count < 0)
      throw evaluation_error(ErrorCode::EvalCount, "the count is negative",
                             reader.count->range);
    reserve(reader.element->column, static_cast<std::size_t>(count));
    for (std::size_t at = 0; std::cmp_less(at, count); at++)
      element(reader, at, limits);
    break;
  }
  case RepeatForm::CountRange: {
    const std::size_t count = read_count(*reader.count_reader);
    reserve(reader.element->column, count);
    for (std::size_t at = 0; at < count; at++)
      element(reader, at, limits);
    break;
  }
  case RepeatForm::Open:
    for (std::size_t at = 0; has_next(reader.start, reader.start_keyword);
         at++) {
      const std::size_t before = cursor_.offset();
      element(reader, at, limits);
      if (cursor_.offset() == before) {
        path_.emplace_back(at);
        throw cursor_error(ErrorCode::NoProgress,
                           "an element of an open repetition read no input",
                           reader.delimiter);
      }
    }
    break;
  case RepeatForm::UntilBlank:
  case RepeatForm::UntilBlankOrEof:
    for (std::size_t at = 0; !blank_delimiter(reader); at++)
      element(reader, at, limits);
    break;
  case RepeatForm::UntilSentinel:
    for (std::size_t at = 0; !sentinel(reader, at, limits); at++) {
    }
    break;
  }
  Column &column = columns_.columns[reader.column];
  column.offsets.push_back(columns_.size(reader.element->column));
  finish_collection(reader.column, entry);
  return column.offsets.size() - 2;
}

void Executor::bind_index(std::size_t at) {
  push_frame();
  bindings_.emplace_back(Evaluated{.integer = static_cast<std::int64_t>(at)});
}

void Executor::reserve(std::size_t column, std::size_t count) {
  if (count < 64)
    return;
  const std::size_t input = input_.bytes.size() - cursor_.offset();
  const SchemaNode &node = columns_.node(column);
  const bool record = node.kind == Kind::Record;
  const std::size_t values =
      record ? std::max<std::size_t>(node.children.size(), 1) : 1;
  const std::size_t rows = std::min(count, (input / (2 * values)) + 1);
  const auto reserve_in = [&](std::size_t at) {
    columns_.reserve(at, rows);
    if (plan_.kept[at])
      origins_[at].reserve(rows);
  };
  reserve_in(column);
  if (record)
    std::ranges::for_each(node.children, reserve_in);
}

void Executor::element(const PlanReader &reader, std::size_t at,
                       std::optional<Limits> &limits) {
  work_.charge();
  path_.emplace_back(at);
  if (reader.element->kind == PlanReaderKind::Scalar) {
    work_.charge();
    if (reader.indexed) {
      bind_index(at);
      limits.reset();
    }
    static_cast<void>(scalar(*reader.element, limits));
    if (reader.indexed)
      pop_frame();
  } else if (reader.indexed) {
    bind_index(at);
    static_cast<void>(this->reader(*reader.element));
    pop_frame();
  } else {
    static_cast<void>(this->reader(*reader.element));
  }
  path_.pop_back();
}

std::size_t Executor::read_count(const PlanReader &reader) {
  const Limits limits = this->limits(reader);
  const Bytes bytes = token(reader);
  const std::int64_t value =
      check_integer(limits, parse_integer(reader.range, bytes), reader, bytes);
  cursor_.consume(bytes.end);
  note_read(bytes.start);
  if (value < 0)
    throw input_error(ErrorCode::InputBounds, "a count cannot be negative",
                      reader.range, bytes);
  return static_cast<std::size_t>(value);
}

bool Executor::has_next(StartMode start, Bytes keyword) {
  work_.charge();
  if (start == StartMode::Token)
    return cursor_.next_token().has_value();
  finish_line(keyword);
  cursor_.settle();
  return !cursor_.at_end();
}

bool Executor::blank_delimiter(const PlanReader &reader) {
  work_.charge();
  finish_line(reader.delimiter);
  cursor_.settle();
  if (cursor_.at_end()) {
    if (reader.form == RepeatForm::UntilBlankOrEof)
      return true;
    throw cursor_error(ErrorCode::StructureTerminator, "expected a blank line",
                       reader.delimiter);
  }
  if (cursor_.blank_line()) {
    cursor_.skip_line();
    return true;
  }
  return false;
}

bool Executor::sentinel(const PlanReader &reader, std::size_t at,
                        std::optional<Limits> &limits) {
  work_.charge();
  const std::optional<Bytes> token = cursor_.next_token();
  if (!token)
    throw cursor_error(ErrorCode::InputSentinel,
                       "input ended before the sentinel", reader.delimiter);
  const PlanReader &element = *reader.element;
  const PlanExpr &sentinel = *reader.sentinel;
  path_.emplace_back(at);
  if (!limits)
    limits = this->limits(element);
  bool ended = false;
  if (element.scalar == ScalarKind::Int) {
    const std::int64_t value = parse_integer(element.range, *token);
    ended = value == sentinel.value;
    if (!ended)
      store_integer(element.column,
                    check_integer(*limits, value, element, *token), *token);
  } else if (element.scalar == ScalarKind::BigInt) {
    // The sentinel ends the list by its value, whatever the bounds
    const String value = parse_big(element.range, *token);
    ended = std::string_view(value) == std::string_view(sentinel.text);
    if (!ended && !limits->admits_bigint(value))
      throw input_error(ErrorCode::InputBounds,
                        "the number is outside the declared range",
                        element.range, *token);
    if (!ended)
      store_bigint(element.column, value, *token);
  } else {
    ended = input_text(*token) == std::string_view(sentinel.text);
    if (!ended)
      store_text(element.column, *token);
  }
  path_.pop_back();
  cursor_.consume(token->end);
  return ended;
}

} // namespace iris::detail
