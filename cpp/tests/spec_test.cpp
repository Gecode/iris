// Tests of the public API for preparing reader specs and reading with them.
// The conformance suite tests the language itself.

#include <iris/iris.hpp>

#include <array>
#include <cstddef>
#include <cstdlib>
#include <exception>
#include <expected>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <source_location>
#include <span>
#include <string>
#include <string_view>
#include <system_error>

namespace {

static_assert(iris::Spec::language_version() == "1.0");
static_assert(noexcept(iris::Spec::language_version()));

int failures = 0;

void check(bool condition, std::string_view what,
           std::source_location where = std::source_location::current()) {
  if (condition)
    return;
  failures++;
  std::cerr << where.file_name() << ':' << where.line()
            << ": check failed: " << what << '\n';
}

/// Return the error that preparing `text` from spec.iris with `libraries`
/// gives
iris::Error prepare_error(std::string_view text,
                          std::span<const iris::Library> libraries = {}) {
  const auto spec = iris::Spec::try_parse(text, "spec.iris", libraries);
  if (!spec)
    return spec.error();
  failures++;
  std::cerr << "preparing succeeded unexpectedly: " << text << '\n';
  return {iris::ErrorCode::SourceSyntax, "no error"};
}

/// Whether `error` has `code` and a reader-spec span from `start` to `end`
/// in spec.iris, and no input span
bool source_error_at(const iris::Error &error, iris::ErrorCode code,
                     std::size_t start, std::size_t end) {
  return (error.code() == code) && error.spec_span() &&
         (error.spec_span()->origin == "spec.iris") &&
         (error.spec_span()->start == start) &&
         (error.spec_span()->end == end) && !error.input_span();
}

/// The opening job shop reader of spec/1.0/README.md
constexpr std::string_view opening = R"(n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
)";

void prepares_format_name() {
  const iris::Spec spec =
      iris::Spec::parse("format \"dimacs-cnf.v2\"\nx: int\n");
  check(spec.name() == "dimacs-cnf.v2", "format name");
  check(iris::Spec::parse("x: int").name().empty(), "no format name");
}

void reports_source_errors_before_reading() {
  // `[2` lacks its bracket, so the error is at the next token
  const iris::Error syntax = prepare_error("n: int\na: [2 int\n");
  check(source_error_at(syntax, iris::ErrorCode::SourceSyntax, 13, 16),
        "syntax error at the next token");
  check(syntax.spec_span() && syntax.spec_span()->line == 2 &&
            syntax.spec_span()->column == 7,
        "line and column");
  check(syntax.error_class() == iris::ErrorClass::Source, "source class");
  check(std::string_view(syntax.what()).starts_with("spec.iris:2:7: "),
        "diagnostic location");
  check(!syntax.path() && !syntax.instance() && syntax.context().empty(),
        "no path, instance or context");

  // A bound names a field that is declared after it
  const iris::Error unbound = prepare_error("x: 0..m\nm: int\n");
  check(source_error_at(unbound, iris::ErrorCode::SourceName, 6, 7),
        "unbound bound");

  const iris::Error duplicate = prepare_error("n: int\nn: int\n");
  check(source_error_at(duplicate, iris::ErrorCode::SourceDuplicate, 7, 8),
        "duplicate field at the second name");

  const iris::Error check_type = prepare_error("n: int\ncheck n \"n\"\n");
  check(source_error_at(check_type, iris::ErrorCode::SourceType, 13, 14),
        "nonboolean check at its expression");

  const iris::Error nested_line =
      prepare_error("rows: [2] line { xs: [2] line int }\n");
  check(nested_line.code() == iris::ErrorCode::SourceContext,
        "a line inside a line");

  const iris::Error utf8 = prepare_error("n: int\n\xff");
  check(source_error_at(utf8, iris::ErrorCode::SpecUtf8, 7, 8),
        "invalid UTF-8 at its sequence");
}

void names_the_task_of_later_forms() {
  const iris::Error real = prepare_error("x: float\n");
  check(real.code() == iris::ErrorCode::SourceSyntax, "a later reader");
  check(real.message().contains("v1-032"), "names the task that brings it");
  const iris::Error instances = prepare_error("instances {}\n");
  check(instances.code() == iris::ErrorCode::SourceSyntax &&
            instances.message().contains("v1-034"),
        "a later statement");
}

void checks_sections_before_reading() {
  const iris::Error many = prepare_error(
      "sections until eof { many a: \"a\" int\n b: \"b\" [size(a)] int }\n");
  check(source_error_at(many, iris::ErrorCode::SourceContext, 51, 52),
        "a payload that uses an arm of many values, at the use");
  const iris::Error modifier =
      prepare_error("sections until eof { optional n: \"n\" int default 2 }");
  check(source_error_at(modifier, iris::ErrorCode::SourceContext, 49, 50),
        "an optional arm with a default, at the default");
  const iris::Error keyed =
      prepare_error("sections until eof { many w: \"w\" keyed 1..2 of int }");
  check(source_error_at(keyed, iris::ErrorCode::SourceContext, 21, 25),
        "a keyed arm with a modifier, at the modifier");
  // A default is a bare literal: a signed one is no atom, and parentheses
  // make one no literal
  const iris::Error negative =
      prepare_error("sections until eof { n: \"N\" int default -1 }");
  check(source_error_at(negative, iris::ErrorCode::SourceSyntax, 40, 41),
        "a negative default, at the sign");
  const iris::Error grouped =
      prepare_error("sections until eof { n: \"N\" int default (1) }");
  check(source_error_at(grouped, iris::ErrorCode::SourceType, 40, 43),
        "a parenthesised default, at the parentheses");
}

/// Whether `read` failed with `code` at input bytes `start` to `end`, the
/// spec's bytes `spec_start` to `spec_end`, with `path`
bool read_error_at(const std::expected<iris::Data, iris::Error> &read,
                   iris::ErrorCode code, std::size_t start, std::size_t end,
                   std::size_t spec_start, std::size_t spec_end,
                   const iris::Path &path) {
  if (read)
    return false;
  const iris::Error &error = read.error();
  return (error.code() == code) && error.input_span() &&
         (error.input_span()->start == start) &&
         (error.input_span()->end == end) && error.spec_span() &&
         (error.spec_span()->start == spec_start) &&
         (error.spec_span()->end == spec_end) && (error.path() == path);
}

void locates_keyed_payloads() {
  // The path of a payload continues from its key's slot
  const iris::Spec single =
      iris::Spec::parse("sections until eof { w: \"n\" keyed 1..3 of int }");
  check(read_error_at(single.try_read_text("n 2\n"),
                      iris::ErrorCode::InputMissing, 3, 3, 42, 45,
                      iris::Path{"w", std::size_t{1}}),
        "a missing payload under a fresh key");
  const iris::Spec pair = iris::Spec::parse(
      "sections until eof { w: \"n\" keyed 1..3 of { a: int, b: int } }");
  check(read_error_at(pair.try_read_text("n 2 1 x\n"),
                      iris::ErrorCode::InputToken, 6, 7, 55, 58,
                      iris::Path{"w", std::size_t{1}, "b"}),
        "a malformed payload under a fresh key");
}

void settles_defaults_and_keys() {
  const auto outside =
      iris::Spec::parse("sections until eof { n: \"n\" 1..3 default 7 }")
          .try_read_text("");
  check(!outside && (outside.error().code() == iris::ErrorCode::InputBounds) &&
            outside.error().spec_span() &&
            (outside.error().spec_span()->start == 41) &&
            !outside.error().input_span() &&
            (outside.error().path() == iris::Path{"n"}),
        "a default outside its range, at the default");
  const auto overflow =
      iris::Spec::parse(
          "sections until eof { n: \"n\" int subtract iris.min_int default 1 }")
          .try_read_text("");
  check(!overflow &&
            (overflow.error().code() == iris::ErrorCode::EvalOverflow) &&
            overflow.error().spec_span() &&
            (overflow.error().spec_span()->start == 32) &&
            (overflow.error().spec_span()->end == 40),
        "a default that its adjustment overflows, at the adjustment");
  // A reversed range has no keys
  const iris::Spec reversed = iris::Spec::parse(
      "sections until eof { w: \"w\" keyed 3..1 of int default 1, many v: "
      "\"v\" int }");
  check(reversed.read_text("v 1\n")["w"].size() == 0, "no keys");
  const auto key = reversed.try_read_text("w 2 5\n");
  check(!key && (key.error().code() == iris::ErrorCode::StructureKey) &&
            key.error().input_span() &&
            (key.error().input_span()->start == 2) &&
            (key.error().input_span()->end == 3) &&
            (key.error().path() == iris::Path{"w"}),
        "a key outside a reversed range");
}

void checks_matrices_before_reading() {
  const iris::Error word = prepare_error("x: matrix[1,1] word\n");
  check(source_error_at(word, iris::ErrorCode::SourceType, 15, 19),
        "a matrix of words at its cell reader");
  const iris::Error strict = prepare_error("x: line matrix[1,1] int strict\n");
  check(source_error_at(strict, iris::ErrorCode::SourceContext, 24, 30),
        "a strict matrix inside a line at `strict`");
  check(iris::Spec::parse("x: line matrix[1,2] int\n")
                .read_text("1 2\n")["x"]
                .int_matrix()
                .columns() == 2,
        "a free matrix inside a line");
  check(iris::Spec::try_parse("xs: [until blank] matrix[1,1] int strict\n")
            .has_value(),
        "a strict matrix starts at a line");
  check(prepare_error("xs: [until blank] matrix[1,1] int\n").code() ==
            iris::ErrorCode::SourceContext,
        "a free matrix starts at a token");
  check(prepare_error("n: int\nx: matrix[n,n] int layout n\n")
            .message()
            .contains("v1-032"),
        "a packed layout names its task");
  check(prepare_error("x: matrix[1,1] int\ny = x[0]\n")
            .message()
            .contains("v1-034"),
        "indexing a matrix names its task");
  check(prepare_error("x: matrix[1,1] int\ny = size(x)\n")
            .message()
            .contains("v1-034"),
        "a function of a matrix names its task");
}

void locates_matrix_failures() {
  const auto negative = iris::Spec::parse("n: int\nx: matrix[2, n] int\n")
                            .try_read_text("-1", "input.txt");
  check(!negative && negative.error().code() == iris::ErrorCode::EvalCount &&
            negative.error().spec_span() &&
            negative.error().spec_span()->start == 20 &&
            negative.error().spec_span()->end == 21 &&
            !negative.error().input_span() &&
            negative.error().path() == iris::Path{"x"},
        "a negative dimension at its expression");
  // The row starts after the line that the count used part of
  const auto extra = iris::Spec::parse("n: int\nx: matrix[1,1] int wrapped\n")
                         .try_read_text("1 2\n3\n", "input.txt");
  check(
      !extra && extra.error().code() == iris::ErrorCode::InputLineExtra &&
          extra.error().spec_span() && extra.error().spec_span()->start == 26 &&
          extra.error().spec_span()->end == 33 && extra.error().input_span() &&
          extra.error().input_span()->start == 2 &&
          extra.error().path() == iris::Path{"x", std::size_t{0}},
      "an extra token before a wrapped row at `wrapped`");
}

void evaluates_check_locations_on_failure() {
  const iris::Spec spec = iris::Spec::parse(
      "xs: [2] int\ncheck xs[0] < xs[1] at xs[5] \"order\"\n");
  check(spec.read_text("1 2")["xs"].size() == 2,
        "a passing check leaves its location alone");
  const auto failed = spec.try_read_text("2 1", "input.txt");
  check(!failed && failed.error().code() == iris::ErrorCode::EvalIndex &&
            failed.error().spec_span() &&
            failed.error().spec_span()->start == 37 &&
            failed.error().spec_span()->end == 40,
        "a failing check evaluates its location");
  check(prepare_error("xs: [2] int\ncheck xs[0] < 1 at xs \"m\"\n")
            .message()
            .contains("v1-035"),
        "a location at an array names its task");
  check(prepare_error("x: int\ncheck x < 1 at iris.max_int \"m\"\n").code() ==
            iris::ErrorCode::SourceType,
        "a location names a value");
}

void locates_captures_inside_patterns() {
  // The capture reader's span is its bytes inside the quoted string, after
  // an escape that is longer than the character it stands for
  const iris::Spec spec =
      iris::Spec::parse("line \"\\u{41} {x:1..3}\"\n", "spec.iris");
  check(spec.read_text("A 2\n")["x"].integer() == 2, "a capture");
  const auto bounds = spec.try_read_text("A 5\n", "input.txt");
  check(!bounds && bounds.error().code() == iris::ErrorCode::InputBounds,
        "a capture outside its bounds");
  if (!bounds) {
    const iris::Error &error = bounds.error();
    check(error.spec_span() && error.spec_span()->start == 16 &&
              error.spec_span()->end == 20,
          "the capture reader inside the string");
    check(error.input_span() && error.input_span()->start == 2 &&
              error.input_span()->end == 3,
          "the captured token");
    check(error.path() == iris::Path{"x"}, "the path of the capture");
  }
  const auto literal = spec.try_read_text("B 2\n", "input.txt");
  check(!literal && literal.error().code() == iris::ErrorCode::InputLiteral &&
            literal.error().spec_span() &&
            literal.error().spec_span()->start == 5 &&
            literal.error().spec_span()->end == 22,
        "a line that does not match, at the whole pattern");
}

void reads_through_settings() {
  // Comment lines and listed separators fall between the tokens of a
  // repetition that wraps lines
  const iris::Spec spec = iris::Spec::parse(
      "comment \"c\"\nseparators \",\"\nxs: [3] int\n", "spec.iris");
  const iris::Data data = spec.read_text("1,\nc 9 9\n  c\n 2 ,3\n");
  check(data["xs"].size() == 3 && data["xs"][1].integer() == 2 &&
            data["xs"][2].integer() == 3,
        "tokens across comments and separators");
  const auto trailing = spec.try_read_text("1,2,3\n4\n", "input.txt");
  check(!trailing &&
            trailing.error().code() == iris::ErrorCode::TrailingInput &&
            trailing.error().input_span() &&
            trailing.error().input_span()->start == 6,
        "input after the repetition");
}

void reads_library_constants() {
  constexpr std::string_view spec = "n: 1..Gecode.max_int\nvalues: [n] int\n";
  const std::array libraries{iris::Library("Gecode").constant("max_int", 2)};
  const iris::Spec bounded = iris::Spec::parse(spec, "spec.iris", libraries);
  const iris::Data data = bounded.read_text("2 5 7");
  check(data["n"].integer() == 2, "bounded count");
  check(data["values"][1].integer() == 7, "values after the count");
  const auto over = bounded.try_read_text("3 5 7 9", "input.txt");
  check(!over && over.error().code() == iris::ErrorCode::InputBounds &&
            over.error().spec_span() && over.error().spec_span()->start == 3 &&
            over.error().spec_span()->end == 20 && over.error().input_span() &&
            over.error().input_span()->origin == "input.txt" &&
            over.error().input_span()->start == 0,
        "a count beyond the library constant");

  // A library that is not bound, or lacks the member, stops preparation
  const iris::Error missing = prepare_error(spec);
  check(source_error_at(missing, iris::ErrorCode::SourceLibrary, 6, 12),
        "a missing library at its name");
  const std::array other{iris::Library("Gecode").constant("min_int", -2)};
  const iris::Error member = prepare_error(spec, other);
  check(source_error_at(member, iris::ErrorCode::SourceLibrary, 13, 20),
        "an unknown member at its name");

  // The intrinsic iris namespace is reserved
  check(
      iris::Spec::parse("n: 0..iris.max_int\n").read_text("5")["n"].integer() ==
          5,
      "iris.max_int");
  const std::array reserved{iris::Library("iris").constant("max_int", 1)};
  check(prepare_error("n: int\n", reserved).code() ==
            iris::ErrorCode::SourceLibrary,
        "the iris namespace is reserved");
  const std::array twice{iris::Library("Gecode").constant("max_int", 1),
                         iris::Library("Gecode").constant("min_int", 0)};
  const iris::Error duplicate = prepare_error("n: int\n", twice);
  check(duplicate.code() == iris::ErrorCode::SourceLibrary &&
            !duplicate.spec_span(),
        "a namespace bound twice");
  const std::array constants{
      iris::Library("Gecode").constant("max_int", 1).constant("max_int", 2)};
  check(prepare_error("n: int\n", constants).code() ==
            iris::ErrorCode::LibraryConstant,
        "a constant defined twice");
}

void keeps_earlier_results() {
  const iris::Spec spec = iris::Spec::parse(opening, "opening.iris");
  const iris::Data first = spec.read_text("1\n1 0 4\n");
  const iris::Data second = spec.read_text("2\n2 0 4 1 3\n0\n");
  check(first["n"].integer() == 1, "first result unchanged");
  check(first["jobs"][0]["steps"][0]["duration"].integer() == 4,
        "first nested value unchanged");
  check(second["jobs"].size() == 2 && second["jobs"][1]["steps"].size() == 0,
        "second result");
  // Copies share the prepared spec, and the copy is what is tested
  // NOLINTNEXTLINE(performance-unnecessary-copy-initialization)
  const iris::Spec copy = spec;
  check(copy.read_text("1\n0\n")["jobs"][0]["m"].integer() == 0,
        "a copy reads");
}

void locates_read_errors() {
  const iris::Spec spec = iris::Spec::parse(opening, "opening.iris");
  const auto duplicate = spec.try_read_text("1\n2 0 4 0 3\n", "jobs.txt");
  check(!duplicate && duplicate.error().code() == iris::ErrorCode::CheckFailed,
        "failed check");
  if (!duplicate) {
    const iris::Error &error = duplicate.error();
    check(error.spec_span() && error.spec_span()->start == 91 &&
              error.spec_span()->end == 96,
          "check keyword");
    check(error.input_span() && error.input_span()->start == 8 &&
              error.input_span()->end == 9,
          "witness token");
    const iris::Path path{"jobs", std::size_t{0}, "steps", std::size_t{1},
                          "machine"};
    check(error.path() == path, "witness path");
    check(std::string_view(error.what()).starts_with("jobs.txt:2:7: "),
          "diagnostic at the input");
  }
  const auto missing = spec.try_read_text("2\n1 0\n0\n");
  check(!missing && missing.error().code() == iris::ErrorCode::InputMissing &&
            missing.error().input_span() &&
            missing.error().input_span()->start == 5 &&
            missing.error().input_span()->end == 5,
        "missing duration at the end of its line");
  bool thrown = false;
  try {
    static_cast<void>(spec.read_text("1\n0\n7\n"));
  } catch (const iris::Error &error) {
    thrown = error.code() == iris::ErrorCode::TrailingInput;
  }
  check(thrown, "read_text throws");
}

void rejects_parameters() {
  const iris::Spec spec = iris::Spec::parse("n: int\n");
  const iris::Params params{{"n", "1"}};
  const auto read = spec.try_read_text("1", "<input>", params);
  check(!read && read.error().code() == iris::ErrorCode::CallParameter,
        "a parameter with no declaration");
}

void stops_at_the_work_limit() {
  const iris::Spec spec = iris::Spec::parse("n: 0..\nrows: [n] {}\n");
  bool stopped = false;
  try {
    [[maybe_unused]] const auto result = spec.try_read_text("1000000000000000");
  } catch (const iris::ResourceStop &) {
    stopped = true;
  }
  check(stopped, "a resource stop, not a language error");
  // A matrix with no columns reads nothing but still works on each row
  const iris::Spec rows = iris::Spec::parse("x: matrix[iris.max_int, 0] int\n");
  bool rows_stopped = false;
  try {
    [[maybe_unused]] const auto result = rows.try_read_text("");
  } catch (const iris::ResourceStop &) {
    rows_stopped = true;
  }
  check(rows_stopped, "a resource stop for many empty rows");
}

/// Whether `call` throws std::system_error
template <class Call> bool throws_system_error(Call call) {
  try {
    call();
  } catch (const std::system_error &) {
    return true;
  }
  return false;
}

void loads_and_reads_files() {
  const std::filesystem::path directory =
      std::filesystem::temp_directory_path() / "iris-spec-test";
  std::filesystem::create_directories(directory);
  const std::filesystem::path spec_path = directory / "opening.iris";
  const std::filesystem::path input_path = directory / "jobs.txt";
  std::ofstream(spec_path, std::ios::binary) << opening;
  std::ofstream(input_path, std::ios::binary) << "1\n2 0 4 0 3\n";
  const iris::Spec spec = iris::Spec::load(spec_path);
  const auto read = spec.try_read(input_path);
  check(!read && read.error().input_span() &&
            read.error().input_span()->origin == input_path.string(),
        "the origin of a file is its path");
  check(throws_system_error([&] {
          [[maybe_unused]] const auto result =
              spec.try_read(directory / "missing.txt");
        }),
        "a missing input throws");
  check(throws_system_error([&] {
          [[maybe_unused]] const auto result =
              iris::Spec::try_load(directory / "missing.iris");
        }),
        "a missing reader spec throws");
  std::filesystem::remove_all(directory);
}

} // namespace

int main() {
  try {
    prepares_format_name();
    reports_source_errors_before_reading();
    names_the_task_of_later_forms();
    checks_matrices_before_reading();
    checks_sections_before_reading();
    locates_keyed_payloads();
    settles_defaults_and_keys();
    locates_matrix_failures();
    evaluates_check_locations_on_failure();
    locates_captures_inside_patterns();
    reads_through_settings();
    reads_library_constants();
    keeps_earlier_results();
    locates_read_errors();
    rejects_parameters();
    stops_at_the_work_limit();
    loads_and_reads_files();
  } catch (const std::exception &error) {
    std::cerr << "unexpected exception: " << error.what() << '\n';
    return EXIT_FAILURE;
  }
  if (failures > 0) {
    std::cerr << failures << " checks failed\n";
    return EXIT_FAILURE;
  }
  std::cout << "all checks passed\n";
  return EXIT_SUCCESS;
}
