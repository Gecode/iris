#include "diagnostics.hpp"

#include "excerpt.hpp"

#include <algorithm>
#include <utility>

namespace iris::detail {

Span span_in(const Text &text, Bytes range) {
  CountedLines none;
  return span_in(text, range, none);
}

Span span_in(const Text &text, Bytes range, CountedLines &last) {
  const std::string_view before = text.bytes.substr(0, range.start);
  const std::size_t line_start = before.rfind('\n');
  const auto [first, end] = std::minmax({last.offset, range.start});
  const auto between = static_cast<std::size_t>(
      std::ranges::count(text.bytes.substr(first, end - first), '\n'));
  const std::size_t lines = (range.start < last.offset)
                                ? last.line_feeds - between
                                : last.line_feeds + between;
  last = {.offset = range.start, .line_feeds = lines};
  return {.origin = std::string(text.origin),
          .start = range.start,
          .end = range.end,
          .line = lines + 1,
          .column = (line_start == std::string_view::npos)
                        ? range.start + 1
                        : range.start - line_start};
}

std::string diagnostic(ErrorCode code, std::string_view message,
                       const ErrorDetails &details,
                       std::optional<std::string_view> primary) {
  const std::optional<Span> &at =
      details.input_span ? details.input_span : details.spec_span;
  std::string text;
  if (at)
    text = at->origin + ':' + std::to_string(at->line) + ':' +
           std::to_string(at->column) + ": ";
  text += message;
  text += " [";
  text += code_name(code);
  text += ']';
  if (at && primary) {
    const std::size_t line_start = at->start - (at->column - 1);
    const Excerpt excerpt =
        Excerpt::of(primary->substr(line_start), at->column - 1);
    const std::string number = std::to_string(at->line);
    text += '\n' +
            std::string(6 - std::min<std::size_t>(6, number.size()), ' ') +
            number + " | " + excerpt.text;
    text += "\n       | " + std::string(excerpt.caret, ' ') + '^';
  }
  if (details.input_span && details.spec_span)
    text += "\n  spec: " + details.spec_span->origin + ':' +
            std::to_string(details.spec_span->line) + ':' +
            std::to_string(details.spec_span->column);
  if (details.call_site)
    text += "\ncall site: " + call_site_text(*details.call_site);
  return text;
}

std::string call_site_text(const std::source_location &site) {
  std::string text = site.file_name();
  text +=
      ':' + std::to_string(site.line()) + ':' + std::to_string(site.column());
  return text;
}

Error make_error(ErrorCode code, std::string_view message, ErrorDetails details,
                 const Text &spec, const Text *input) {
  std::optional<std::string_view> primary;
  if (details.input_span && (input != nullptr))
    primary = input->bytes;
  else if (!details.input_span && details.spec_span)
    primary = spec.bytes;
  const std::string text = diagnostic(code, message, details, primary);
  return ErrorAccess::make(code, std::string(message), std::move(details),
                           text);
}

Error source_error(ErrorCode code, std::string_view message, const Text &spec,
                   Bytes range) {
  return make_error(code, message, {.spec_span = span_in(spec, range)}, spec);
}

} // namespace iris::detail
