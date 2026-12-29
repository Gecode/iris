#pragma once

#include <iris/error.hpp>

#include <cstddef>
#include <optional>
#include <source_location>
#include <string>
#include <string_view>

namespace iris::detail {

/// A half-open range of bytes in a reader spec or an input
struct Bytes {
  std::size_t start = 0;
  std::size_t end = 0;
};

/// The text that spans point into, with the name errors give it
struct Text {
  std::string_view origin;
  std::string_view bytes;
};

/// An offset in a text, with the number of line feeds before it
struct CountedLines {
  std::size_t offset = 0;
  std::size_t line_feeds = 0;
};

/// Return the span of `range` in `text`, with the line and byte column of
/// its start
Span span_in(const Text &text, Bytes range);
/// Return the same span, counting the line over the bytes between its start
/// and `last`, an earlier offset in `text`, which becomes its start
Span span_in(const Text &text, Bytes range, CountedLines &last);

/// Return `site` as `file:line:column`
std::string call_site_text(const std::source_location &site);

/// Make errors with the diagnostic of the library, which Error's public
/// constructor cannot show
struct ErrorAccess {
  /// Return the error `code` with `message`, `details` and `diagnostic`
  static Error make(ErrorCode code, std::string message, ErrorDetails details,
                    const std::string &diagnostic) {
    return {code, std::move(message), std::move(details), diagnostic};
  }
  /// Return `error` with the call site `site` of the statement it belongs to
  static Error located(const Error &error, const std::source_location &site) {
    ErrorDetails details = error.details_;
    details.call_site = site;
    return {error.code(), std::string(error.message()), std::move(details),
            std::string(error.what()) + "\ncall site: " + call_site_text(site)};
  }
  /// Return `error` as an error of the instance `instance`, unless it
  /// already names one, with the same diagnostic
  static Error in_instance(const Error &error, std::size_t instance) {
    ErrorDetails details = error.details_;
    if (!details.instance)
      details.instance = instance;
    return {error.code(), std::string(error.message()), std::move(details),
            std::string(error.what())};
  }
};

/**
 * Return the diagnostic of an error: `origin:line:column: message [CODE]` at
 * the input span, or else at the reader-spec span, followed by an excerpt
 * of the line of that span in `primary` when it is given
 */
std::string diagnostic(ErrorCode code, std::string_view message,
                       const ErrorDetails &details,
                       std::optional<std::string_view> primary);

/// Return an error whose diagnostic shows the input span in `input`, or else
/// the reader-spec span in `spec`, when the error has one
Error make_error(ErrorCode code, std::string_view message, ErrorDetails details,
                 const Text &spec, const Text *input = nullptr);

/// Return the source error `code` at `range` of the reader spec `spec`
Error source_error(ErrorCode code, std::string_view message, const Text &spec,
                   Bytes range);

} // namespace iris::detail
