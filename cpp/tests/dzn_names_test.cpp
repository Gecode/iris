// Tests of entry names in dzn that no read can give (Specification §B.2):
// a name that is not an identifier is quoted when MiniZinc can quote it,
// and is rejected otherwise. Data has no public constructor, so the test
// calls the renderer's name function through the library's headers.

#include "dzn.hpp"

#include <cstdlib>
#include <exception>
#include <iostream>
#include <memory_resource>
#include <source_location>
#include <stdexcept>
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

std::string dzn_name(std::string_view name) {
  std::pmr::string out;
  iris::detail::append_dzn_name(out, name);
  return std::string(out);
}

void spells_iris_names_as_appendix_b_says() {
  check(dzn_name("x") == "x", "x");
  check(dzn_name("Var") == "Var", "Var");
  check(dzn_name("annotation_2") == "annotation_2", "annotation_2");
  check(dzn_name("var") == "'var'", "var");
  check(dzn_name("_") == "'_'", "_");
  check(dzn_name("_name") == "'_name'", "_name");
  check(dzn_name("1a") == "'1a'", "1a");
  check(dzn_name("é") == "'é'", "é");
}

void quotes_a_name_that_is_not_an_identifier() {
  check(dzn_name("a b") == "'a b'", "a b");
  check(dzn_name("a-b") == "'a-b'", "a-b");
  check(dzn_name("a.b") == "'a.b'", "a.b");
  check(dzn_name("aé") == "'aé'", "aé");
  check(dzn_name("a\\b\t\"c%") == "'a\\b\t\"c%'", "escapes in quotes");
}

void rejects_a_name_dzn_cannot_quote() {
  struct Case {
    std::string_view name;
    std::string_view shown;
  };
  using namespace std::string_view_literals;
  for (const Case &c :
       {Case{""sv, R"("")"sv}, Case{"a'b"sv, R"("a'b")"sv},
        Case{"a\nb"sv, R"("a\nb")"sv}, Case{"a\rb"sv, R"("a\x0db")"sv},
        Case{"a\0b"sv, R"("a\x00b")"sv}}) {
    try {
      dzn_name(c.name);
      check(false, c.shown);
    } catch (const std::invalid_argument &error) {
      const std::string expected =
          "entry name " + std::string(c.shown) +
          " has no dzn form: a quoted name must be nonempty and contain no "
          "apostrophe, line feed, carriage return, or NUL";
      check(error.what() == expected, c.shown);
    }
  }
}

} // namespace

int main() {
  try {
    spells_iris_names_as_appendix_b_says();
    quotes_a_name_that_is_not_an_identifier();
    rejects_a_name_dzn_cannot_quote();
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
