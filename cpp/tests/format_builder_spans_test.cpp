// Tests of the translation of spec spans in the format builder driver: spans
// translate only when they select the same text and the answers agree
// everywhere else.

#include "format_builder_spans.hpp"

#include <cstdlib>
#include <exception>
#include <format>
#include <iostream>
#include <source_location>
#include <string>
#include <string_view>

namespace {

using iris::format_builders::translate_spans;

int failures = 0;

void check(bool condition, std::string_view what,
           std::source_location where = std::source_location::current()) {
  if (condition)
    return;
  failures++;
  std::cerr << where.file_name() << ':' << where.line()
            << ": check failed: " << what << '\n';
}

// The same check in two layouts: the built one first, as a builder prints it.
constexpr std::string_view built_spec = "check x > 0 \"positive\"\nx: int\n";
constexpr std::string_view reader_spec = "x: int\ncheck x > 0 \"positive\"\n";

/// An error answer whose spec span, with the origin `origin`, runs from
/// `start` to `end`, followed by `rest`
std::string error_answer(std::string_view origin, std::size_t start,
                         std::size_t end, std::string_view rest = "") {
  return std::format(
      "{{\"code\":\"E-CHECK-FAILED\",\"spec_span\":{{\"origin\":\"{}\","
      "\"start\":{},\"end\":{},\"line\":1,\"column\":1}},\"input_span\":null{}}"
      "}"
      "\n",
      origin, start, end, rest);
}

void translates_spans_of_the_same_text() {
  const std::string built = error_answer("builder", 0, 22);
  const std::string reference = error_answer("spec.iris", 7, 29);
  const auto translated =
      translate_spans({.answer = built, .source = built_spec},
                      {.answer = reference, .source = reader_spec});
  check(translated == reference, "the reference spans replace the built ones");
}

void keeps_spans_of_other_text() {
  const std::string built = error_answer("builder", 0, 22);
  const std::string reference = error_answer("spec.iris", 0, 6);
  const auto translated =
      translate_spans({.answer = built, .source = built_spec},
                      {.answer = reference, .source = reader_spec});
  check(!translated && translated.error().starts_with("spec span 0 selects"),
        "spans of other text do not translate");
}

void keeps_answers_that_differ_elsewhere() {
  const std::string built = error_answer("builder", 0, 22, ",\"instance\":0");
  const std::string reference =
      error_answer("spec.iris", 7, 29, ",\"instance\":1");
  const auto translated =
      translate_spans({.answer = built, .source = built_spec},
                      {.answer = reference, .source = reader_spec});
  check(!translated &&
            translated.error() == "the answers differ outside their spec spans",
        "answers that differ outside their spans do not translate");
}

void keeps_spans_past_the_end() {
  const std::string built = error_answer("builder", 0, 99);
  const std::string reference = error_answer("spec.iris", 7, 29);
  const auto translated =
      translate_spans({.answer = built, .source = built_spec},
                      {.answer = reference, .source = reader_spec});
  check(!translated && translated.error().ends_with("outside its reader spec"),
        "a span past the end of its spec does not translate");
}

void skips_quoted_braces_in_origins() {
  const std::string built = error_answer("a}b\\\"", 0, 22);
  const std::string reference = error_answer("spec.iris", 7, 29);
  const auto translated =
      translate_spans({.answer = built, .source = built_spec},
                      {.answer = reference, .source = reader_spec});
  check(translated == reference, "a brace in a quoted origin ends no span");
}

void leaves_answers_without_spans() {
  const std::string answer = "{\"iris\":\"1.0\",\"spec_span\":null}\n";
  const auto translated =
      translate_spans({.answer = answer, .source = built_spec},
                      {.answer = answer, .source = reader_spec});
  check(translated == answer, "an answer without spans stays as it is");
}

} // namespace

int main() {
  try {
    translates_spans_of_the_same_text();
    keeps_spans_of_other_text();
    keeps_answers_that_differ_elsewhere();
    keeps_spans_past_the_end();
    skips_quoted_braces_in_origins();
    leaves_answers_without_spans();
  } catch (const std::exception &error) {
    std::cerr << "uncaught exception: " << error.what() << '\n';
    return EXIT_FAILURE;
  }
  if (failures > 0) {
    std::cerr << failures << " checks failed\n";
    return EXIT_FAILURE;
  }
  std::cout << "all checks passed\n";
  return EXIT_SUCCESS;
}
