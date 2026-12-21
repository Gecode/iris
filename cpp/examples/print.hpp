#pragma once

// What the examples print: lists of values, and the members
// of a language error.

#include <iris/data.hpp>
#include <iris/error.hpp>
#include <iris/instances.hpp>

#include <concepts>
#include <cstddef>
#include <filesystem>
#include <format>
#include <fstream>
#include <iterator>
#include <optional>
#include <print>
#include <ranges>
#include <string>
#include <string_view>
#include <variant>

template <class Range> std::string list(const Range &range);

/// The integer or text of `key`
inline std::string shown(const iris::InstanceKey &key) {
  return key.kind() == iris::Kind::Int ? std::to_string(key.integer())
                                       : std::string(key.text());
}

/// `value` as text, a range of values as a list
template <class T> std::string shown(const T &value) {
  if constexpr (std::ranges::range<T> &&
                !std::convertible_to<T, std::string_view>)
    return list(value);
  else
    return std::format("{}", value);
}

/// `value` as text, or `absent`
template <class T> std::string shown(const std::optional<T> &value) {
  return value ? shown(*value) : "absent";
}

/// The values of `range` as `[1, 2, 3]`, and nested ranges as nested lists
template <class Range> std::string list(const Range &range) {
  std::string text;
  for (const auto &value : range)
    text += (text.empty() ? "[" : ", ") + shown(value);
  return text.empty() ? "[]" : text + "]";
}

/// `path` as `jobs[0].steps[1].machine`
inline std::string path_text(const iris::Path &path) {
  std::string text;
  for (const iris::PathElement &step : path) {
    if (const auto *index = std::get_if<std::size_t>(&step))
      text += std::format("[{}]", *index);
    else
      text += (text.empty() ? "" : ".") + std::get<std::string>(step);
  }
  return text;
}

/// `path` as path_text() does, or `(no path)`
inline std::string path_text(const std::optional<iris::Path> &path) {
  return path ? path_text(*path) : "(no path)";
}

/// The bytes of the input that `span` selects, read from the file it names
inline std::string token(const iris::Span &span) {
  std::ifstream file(span.origin, std::ios::binary);
  const std::string input{std::istreambuf_iterator<char>(file), {}};
  return input.substr(span.start, span.end - span.start);
}

/// Prints the members of `error` that do not depend on the compiler: its code,
/// where it is in the input, its message, the token there, its path, and the
/// file and line of the builder statement it belongs to. what() also names
/// the column of the call site, which compilers count differently.
inline void print_error(const iris::Error &error) {
  std::println("\n{}: {}", iris::code_name(error.code()), error.message());
  if (const auto &at = error.input_span()) {
    // The span of an array or a missing token is empty.
    const std::string text = token(*at);
    std::println("at {}:{}:{}{}", at->origin, at->line, at->column,
                 text.empty() ? "" : std::format(", token '{}'", text));
  }
  if (const auto &path = error.path())
    std::println("path {}", path_text(*path));
  if (const auto &site = error.call_site()) {
    const std::filesystem::path file = site->file_name();
    std::println("call site: {}:{}", file.filename().string(), site->line());
  }
}
