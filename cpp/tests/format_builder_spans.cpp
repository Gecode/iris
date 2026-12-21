// A format builder prints its own layout, so the spec spans of its errors
// select other bytes than the format's reader spec, whose spans the cases
// record. The spans translate when they select the same text.

#include "format_builder_spans.hpp"

#include <charconv>
#include <cstddef>
#include <format>
#include <optional>
#include <string>
#include <string_view>
#include <system_error>
#include <vector>

namespace {

constexpr std::string_view span_key = "\"spec_span\":{";

/// A spec span object in an answer: where its text is and the bytes it
/// selects, if its start and end are numbers
struct SpanText {
  std::size_t offset = 0;
  std::size_t length = 0;
  std::optional<std::size_t> start{};
  std::optional<std::size_t> end{};
};

/// The number after `"name":` in the span object `object`, if there is one
std::optional<std::size_t> member(std::string_view object,
                                  std::string_view name) {
  const std::string key = std::format("\"{}\":", name);
  const std::size_t at = object.find(key);
  if (at == std::string_view::npos)
    return std::nullopt;
  const char *first = object.data() + at + key.size();
  std::size_t value = 0;
  const auto [last, status] =
      std::from_chars(first, object.data() + object.size(), value);
  if (status != std::errc{} || last == first)
    return std::nullopt;
  return value;
}

/// The spec span objects of `answer`, in order. The members of a span are
/// numbers and an origin string, whose quotes and escapes the scan skips; a
/// string elsewhere in the answer escapes its quotes, so it never holds the
/// key.
std::vector<SpanText> spans(std::string_view answer) {
  std::vector<SpanText> found;
  std::size_t at = answer.find(span_key);
  while (at != std::string_view::npos) {
    const std::size_t open = at + span_key.size() - 1;
    std::size_t close = open + 1;
    bool quoted = false;
    for (; close < answer.size(); ++close) {
      const char c = answer[close];
      if (quoted && c == '\\')
        ++close;
      else if (c == '"')
        quoted = !quoted;
      else if (!quoted && c == '}')
        break;
    }
    const std::string_view object = answer.substr(open, close + 1 - open);
    found.push_back({.offset = open,
                     .length = object.size(),
                     .start = member(object, "start"),
                     .end = member(object, "end")});
    at = answer.find(span_key, close);
  }
  return found;
}

/// `answer` with every spec span object emptied
std::string masked(std::string_view answer,
                   const std::vector<SpanText> &found) {
  std::string text;
  std::size_t from = 0;
  for (const SpanText &span : found) {
    text += answer.substr(from, span.offset - from);
    text += "{}";
    from = span.offset + span.length;
  }
  text += answer.substr(from);
  return text;
}

/// The bytes of `source` that `span` selects, if it lies inside it
std::optional<std::string_view> selected(std::string_view source,
                                         const SpanText &span) {
  if (!span.start || !span.end || *span.start > *span.end ||
      *span.end > source.size())
    return std::nullopt;
  return source.substr(*span.start, *span.end - *span.start);
}

} // namespace

namespace iris::format_builders {

std::expected<std::string, std::string>
translate_spans(SpannedAnswer built, SpannedAnswer reference) {
  const std::vector<SpanText> built_spans = spans(built.answer);
  const std::vector<SpanText> reference_spans = spans(reference.answer);
  if (built_spans.size() != reference_spans.size() ||
      masked(built.answer, built_spans) !=
          masked(reference.answer, reference_spans))
    return std::unexpected("the answers differ outside their spec spans");
  for (std::size_t i = 0; i < built_spans.size(); ++i) {
    const auto built_text = selected(built.source, built_spans[i]);
    const auto reference_text = selected(reference.source, reference_spans[i]);
    if (!built_text || !reference_text)
      return std::unexpected(
          std::format("spec span {} lies outside its reader spec", i));
    if (*built_text != *reference_text)
      return std::unexpected(std::format(
          "spec span {} selects '{}' in the built spec but '{}' in the reader "
          "spec",
          i, *built_text, *reference_text));
  }
  return std::string(reference.answer);
}

} // namespace iris::format_builders
