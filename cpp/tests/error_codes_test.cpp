// Tests that ErrorCode follows the registry of the Specification: the
// table under "## Draft registry" of spec/1.0/errors.md, whose path is the
// first argument, lists every code in the enum's order with its class, and
// no other.

#include <iris/error.hpp>

#include <cstddef>
#include <cstdlib>
#include <exception>
#include <fstream>
#include <iostream>
#include <string>
#include <string_view>
#include <vector>

namespace {

/// A row of the registry: a code and its class
struct Registered {
  std::string code;
  std::string error_class;
};

/// Return the cells of the table row `line`, trimmed, without the outer
/// bars
std::vector<std::string_view> cells(std::string_view line) {
  std::vector<std::string_view> found;
  line.remove_prefix(1);
  while (!line.empty()) {
    const std::size_t bar = line.find('|');
    std::string_view cell = line.substr(0, bar);
    while (cell.starts_with(' '))
      cell.remove_prefix(1);
    while (cell.ends_with(' '))
      cell.remove_suffix(1);
    found.push_back(cell);
    if (bar == std::string_view::npos)
      break;
    line.remove_prefix(bar + 1);
  }
  return found;
}

/// How the switch of `listing` names a value of ErrorCode
enum class Listing {
  Absent, ///< No code has the value
  Code,   ///< A code other than the last
  Last,   ///< The last code
};

/// Return how the switch names `code`. The switch names every code, so
/// -Wswitch (and MSVC's C4062) fails the build until a code added to the
/// enum is named here, and `code_count` holds only while `Last` marks the
/// code of the highest value.
constexpr Listing listing(iris::ErrorCode code) {
  switch (code) {
  case iris::ErrorCode::ExportValue:
    return Listing::Last;
  case iris::ErrorCode::ExportName:
  case iris::ErrorCode::SpecUtf8:
  case iris::ErrorCode::SourceCharacter:
  case iris::ErrorCode::SourceString:
  case iris::ErrorCode::SourceNumber:
  case iris::ErrorCode::SourceSyntax:
  case iris::ErrorCode::SourcePattern:
  case iris::ErrorCode::SourceName:
  case iris::ErrorCode::SourceDuplicate:
  case iris::ErrorCode::SourceType:
  case iris::ErrorCode::SourceContext:
  case iris::ErrorCode::SourceLibrary:
  case iris::ErrorCode::LibrarySyntax:
  case iris::ErrorCode::LibraryConstant:
  case iris::ErrorCode::CallVersion:
  case iris::ErrorCode::CallParameter:
  case iris::ErrorCode::CallSelector:
  case iris::ErrorCode::CallSelection:
  case iris::ErrorCode::InputUtf8:
  case iris::ErrorCode::InputMissing:
  case iris::ErrorCode::InputToken:
  case iris::ErrorCode::InputOverflow:
  case iris::ErrorCode::InputBounds:
  case iris::ErrorCode::InputSymbol:
  case iris::ErrorCode::InputLiteral:
  case iris::ErrorCode::InputLineExtra:
  case iris::ErrorCode::InputSentinel:
  case iris::ErrorCode::TrailingInput:
  case iris::ErrorCode::StructureTerminator:
  case iris::ErrorCode::StructureUnknown:
  case iris::ErrorCode::StructureMissing:
  case iris::ErrorCode::StructureRepeated:
  case iris::ErrorCode::StructureOrder:
  case iris::ErrorCode::StructureKey:
  case iris::ErrorCode::NoProgress:
  case iris::ErrorCode::EvalCount:
  case iris::ErrorCode::EvalIndex:
  case iris::ErrorCode::EvalAbsent:
  case iris::ErrorCode::EvalDivision:
  case iris::ErrorCode::EvalOverflow:
  case iris::ErrorCode::EvalNonfinite:
  case iris::ErrorCode::EvalEmpty:
  case iris::ErrorCode::EvalLayout:
  case iris::ErrorCode::CheckFailed:
  case iris::ErrorCode::ExportSchema:
    return Listing::Code;
  }
  return Listing::Absent;
}

/// The number of codes of ErrorCode, whose values run from 0 to the last
/// code's
constexpr std::size_t code_count = [] {
  std::size_t i = 0;
  while (listing(static_cast<iris::ErrorCode>(i)) == Listing::Code)
    i++;
  return i + 1;
}();
static_assert(listing(static_cast<iris::ErrorCode>(code_count - 1)) ==
                  Listing::Last,
              "the codes of ErrorCode run without a gap to the last one");
static_assert(listing(static_cast<iris::ErrorCode>(code_count)) ==
                  Listing::Absent,
              "the code marked last is the code of the highest value");

/// Return the rows of the registry table in `path`
std::vector<Registered> registry(const char *path) {
  std::ifstream file(path);
  std::vector<Registered> rows;
  bool in_section = false;
  for (std::string line; std::getline(file, line);) {
    if (line.starts_with("## "))
      in_section = (line == "## Draft registry");
    if (!in_section || !line.starts_with("| `E-"))
      continue;
    const std::vector<std::string_view> row = cells(line);
    std::string_view code = row.at(0);
    code.remove_prefix(1);
    code.remove_suffix(1);
    rows.push_back(
        {.code = std::string(code), .error_class = std::string(row.at(1))});
  }
  return rows;
}

int compare(int argc, char **argv) {
  if (argc != 2) {
    std::cerr << "usage: iris-error-codes-test ERRORS.md\n";
    return EXIT_FAILURE;
  }
  const std::vector<Registered> rows = registry(argv[1]);
  int failures = 0;
  if (rows.size() != code_count) {
    std::cerr << "the registry has " << rows.size() << " codes, ErrorCode "
              << code_count << '\n';
    failures++;
  }
  for (std::size_t i = 0; (i < rows.size()) && (i < code_count); i++) {
    const auto code = static_cast<iris::ErrorCode>(i);
    const std::string_view name = iris::code_name(code);
    const std::string_view error_class = iris::class_name(iris::class_of(code));
    if ((name != rows[i].code) || (error_class != rows[i].error_class)) {
      std::cerr << "row " << (i + 1) << " registers " << rows[i].code << " ("
                << rows[i].error_class << "), ErrorCode has " << name << " ("
                << error_class << ")\n";
      failures++;
    }
  }
  if (failures > 0)
    return EXIT_FAILURE;
  std::cout << "all " << rows.size() << " codes match the registry\n";
  return EXIT_SUCCESS;
}

} // namespace

int main(int argc, char **argv) {
  try {
    return compare(argc, argv);
  } catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
  }
}
