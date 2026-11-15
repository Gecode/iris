// The excerpt and quoting policy of src/excerpt.hpp, with the cases of the
// unit tests in rust/iris-syntax/src/excerpt.rs. Errors from a read fall on
// the start of a token, so offsets inside a character or past the end of a
// line are checked here, through the library's internal header.

#include "excerpt.hpp"
#include "wide.hpp"

#include <cstddef>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <source_location>
#include <string>
#include <string_view>

namespace {

int failures = 0;

void check(bool condition, std::string_view what,
           std::source_location where = std::source_location::current()) {
  if (condition)
    return;
  failures++;
  std::cerr << where.file_name() << ':' << where.line()
            << ": check failed: " << what << '\n';
}

/// Check that the line at the start of `line` with the caret at `offset`
/// shows as `text` with `caret` cells before the caret
void check_excerpt(
    const std::string &line, std::size_t offset, const std::string &text,
    std::size_t caret,
    std::source_location where = std::source_location::current()) {
  const iris::detail::Excerpt excerpt = iris::detail::Excerpt::of(line, offset);
  if (excerpt.text != text)
    std::cerr << "  shown: " << excerpt.text << '\n';
  if (excerpt.caret != caret)
    std::cerr << "  caret: " << excerpt.caret << '\n';
  check(excerpt.text == text && excerpt.caret == caret, "excerpt", where);
}

void shows_lines_and_carets() {
  check_excerpt(std::string("ab cd\nnext"), 3, std::string("ab cd"), 3);
  check_excerpt(std::string("ab"), 2, std::string("ab"), 2);
  check_excerpt(std::string(), 0, std::string(), 0);
  check_excerpt(std::string("\t\tbad"), 2, std::string("                bad"),
                16);
  check_excerpt(std::string("ab\tc"), 3, std::string("ab      c"), 8);
  check_excerpt(std::string("\xe8\xaa\x9e\xc3\xa9 bad"), 6,
                std::string("\xe8\xaa\x9e\xc3\xa9 bad"), 4);
  check_excerpt(std::string("\xf0\x9f\x98\x80x"), 4,
                std::string("\xf0\x9f\x98\x80x"), 2);
  check_excerpt(std::string("\xf0\x9f\x9a\x80 bad"), 5,
                std::string("\xf0\x9f\x9a\x80 bad"), 3);
  check_excerpt(std::string("\xe2\x8c\x9a bad"), 4,
                std::string("\xe2\x8c\x9a bad"), 3);
  check_excerpt(std::string("\xef\xbc\xa1 bad"), 4,
                std::string("\xef\xbc\xa1 bad"), 3);
  check_excerpt(std::string("\xc3\xa9\xc2\xbd bad"), 5,
                std::string("\xc3\xa9\xc2\xbd bad"), 3);
  check_excerpt(std::string("\xe8\xaa\x9ex"), 0, std::string("\xe8\xaa\x9ex"),
                0);
  check_excerpt(std::string("\xe8\xaa\x9ex"), 1, std::string("\xe8\xaa\x9ex"),
                0);
  check_excerpt(std::string("\xe8\xaa\x9ex"), 2, std::string("\xe8\xaa\x9ex"),
                0);
  check_excerpt(std::string("\xe8\xaa\x9ex"), 3, std::string("\xe8\xaa\x9ex"),
                2);
  check_excerpt(std::string("a\xf0\x9f\x98\x80"), 4,
                std::string("a\xf0\x9f\x98\x80"), 1);
  check_excerpt(std::string("abc"), 0, std::string("abc"), 0);
  check_excerpt(std::string("abc"), 1, std::string("abc"), 1);
  check_excerpt(std::string("abc\nnext"), 3, std::string("abc"), 3);
  check_excerpt(std::string("abc\nnext"), 7, std::string("abc"), 3);
  check_excerpt(std::string("ab\r\nnext"), 2, std::string("ab\\r"), 2);
  check_excerpt(std::string("ab\r\nnext"), 3, std::string("ab\\r"), 4);
  check_excerpt(std::string("a\r\0b", 4), 3, std::string("a\\r\\u{0}b"), 8);
  check_excerpt(std::string("a\xff"
                            "b"),
                2,
                std::string("a\xef\xbf\xbd"
                            "b"),
                2);
  check_excerpt(std::string(120, 'y'), 99, std::string(100, 'y') + "...", 99);
  check_excerpt(std::string(120, 'y'), 100, std::string(100, 'y') + "...", 100);
  check_excerpt(std::string(120, 'y'), 119, std::string(100, 'y') + "...", 100);
  check_excerpt(std::string(100, 'y'), 100, std::string(100, 'y'), 100);
  check_excerpt(std::string(98, 'y') + "\xe8\xaa\x9ezzzzzzzzzz", 98,
                std::string(98, 'y') + "...", 98);
  check_excerpt(std::string(98, 'y') + "\xe8\xaa\x9ezzzzzzzzzz", 99,
                std::string(98, 'y') + "...", 98);
  check_excerpt(std::string(98, 'y') + "\xe8\xaa\x9ezzzzzzzzzz", 100,
                std::string(98, 'y') + "...", 98);
  check_excerpt(std::string(97, 'y') + "\xe8\xaa\x9ezzzzzzzzzz", 99,
                std::string(97, 'y') + "\xe8\xaa\x9e...", 97);
  check_excerpt(std::string(97, 'y') + "\xe8\xaa\x9ezzzzzzzzzz", 100,
                std::string(97, 'y') + "\xe8\xaa\x9e...", 99);
  check_excerpt(std::string(99, 'y') + "\xc3\xa9 tail", 101,
                std::string(99, 'y') + "...", 99);
  check_excerpt(std::string(1'000'000, ' '), 999'999,
                std::string(100, ' ') + "...", 100);
}

void quotes_text_in_part() {
  const auto shown_text = [](std::string_view text) {
    return std::string(std::string_view(iris::detail::shown_text(text)));
  };
  check(shown_text("short") == "short", "short text whole");
  check(shown_text(std::string(100, 'y')) == std::string(100, 'y'),
        "100 bytes whole");
  check(shown_text(std::string(101, 'y')) == std::string(100, 'y') + "...",
        "101 bytes cut");
  check(shown_text(std::string(99, 'y') + "\xc3\xa9 tail") ==
            std::string(99, 'y') + "...",
        "cut at a character boundary");
  check(shown_text(std::string(std::size_t{1} << 20, 'q')).size() == 103,
        "1 MiB text cut");
}

void has_sorted_wide_ranges() {
  bool sorted = true;
  for (std::size_t k = 0; k < iris::detail::wide_ranges.size(); k++) {
    const auto &range = iris::detail::wide_ranges[k];
    sorted =
        sorted && range.first <= range.last &&
        (k == 0 || iris::detail::wide_ranges[k - 1].last + 1 < range.first);
  }
  check(sorted, "wide ranges sorted, disjoint and merged");
}

} // namespace

int main() {
  try {
    shows_lines_and_carets();
    quotes_text_in_part();
    has_sorted_wide_ranges();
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
