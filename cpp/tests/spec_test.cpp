// Tests of the public API for preparing reader specs and reading with them.
// The conformance suite tests the language itself.

#include <iris/iris.hpp>

#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <expected>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <limits>
#include <optional>
#include <source_location>
#include <span>
#include <string>
#include <string_view>
#include <system_error>
#include <utility>
#include <vector>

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
  for (const std::string_view text : {"", "# caf\u00e9\r\nn: int  # last"})
    check(iris::Spec::parse(text).source() == text, "the text as given");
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

void reads_parameters() {
  // A parameter binds a value before the input: its default, or the
  // caller's value converted by its reader
  const iris::Spec spec = iris::Spec::parse(
      "param k: 1..5 = 2\nparam z: float = 1.5\nparam b: bigint\n"
      "xs: [k] int\nf = z\n",
      "spec.iris");
  const iris::Params big{{"b", "99999999999999999999"}};
  const iris::Data data = spec.read_text("1 2", "<input>", big);
  check(data["xs"].size() == 2 && data["f"].number() == 1.5, "defaults");
  check(data.schema().size() == 2, "parameters add no fields");
  const iris::Params three{{"k", "3"}, {"z", "2"}, {"b", "0"}};
  const iris::Data given = spec.read_text("1 2 3", "<input>", three);
  check(given["xs"].size() == 3 && given["f"].number() == 2.0,
        "values that the caller gives");

  // A value that its reader rejects, or a parameter without a default
  // and a value, is a caller error at the parameter's name
  const iris::Params seven{{"k", "7"}, {"b", "0"}};
  const auto beyond = spec.try_read_text("", "<input>", seven);
  check(!beyond && beyond.error().code() == iris::ErrorCode::CallParameter &&
            beyond.error().error_class() == iris::ErrorClass::Caller &&
            beyond.error().spec_span() &&
            beyond.error().spec_span()->start == 6 &&
            beyond.error().spec_span()->end == 7,
        "a value beyond the bounds, at the name");
  const auto unset = spec.try_read_text("1 2");
  check(!unset && unset.error().code() == iris::ErrorCode::CallParameter &&
            unset.error().spec_span() && unset.error().spec_span()->start == 45,
        "a parameter without a default or a value");
  const iris::Params unknown{{"q", "1"}};
  const auto undeclared = spec.try_read_text("1 2", "<input>", unknown);
  check(!undeclared &&
            undeclared.error().code() == iris::ErrorCode::CallParameter &&
            !undeclared.error().spec_span(),
        "an undeclared name");

  // A default is evaluated when it is needed, and fails at its expression
  const iris::Spec division = iris::Spec::parse("param k: int = 1 / 0\n");
  const auto divided = division.try_read_text("");
  check(!divided && divided.error().code() == iris::ErrorCode::EvalDivision &&
            divided.error().path() == iris::Path{"k"},
        "a default that fails");
  check(division.read_text("", "<input>", iris::Params{{"k", "4"}})
                .schema()
                .size() == 0,
        "a given value leaves the default unevaluated");

  // Parameters come first and read one token scalar, without an
  // adjustment, exact decimal or index mapping
  check(source_error_at(prepare_error("x: int\nparam k: int\n"),
                        iris::ErrorCode::SourceContext, 7, 12),
        "a parameter after a field");
  check(source_error_at(prepare_error("param k: [2] int\n"),
                        iris::ErrorCode::SourceSyntax, 9, 10),
        "a parameter of an array, at its bracket");
  check(source_error_at(prepare_error("param k: 1.. subtract 1\n"),
                        iris::ErrorCode::SourceContext, 13, 21),
        "an adjustment, at `subtract`");
  check(source_error_at(prepare_error("param k: int = 1.5\n"),
                        iris::ErrorCode::SourceType, 15, 18),
        "a default of another type");

  // `library` is no statement of a reader spec, and an ordinary name
  check(prepare_error("library Gecode\n").code() ==
            iris::ErrorCode::SourceSyntax,
        "a library declaration in a reader spec");
  check(
      iris::Spec::parse("library: int\n").read_text("5")["library"].integer() ==
          5,
      "a field named library");
}

void checks_sections_before_reading() {
  const iris::Error many =
      prepare_error("sections until eof { many a: \"a\" int\n b: after \"b\" "
                    "[size(a)] int }\n");
  check(source_error_at(many, iris::ErrorCode::SourceContext, 57, 58),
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
  // An error found at the end of a statement can lie before those in it
  check(source_error_at(prepare_error("instances { separators \",\", a: int }\n"
                                      "b: int\n"),
                        iris::ErrorCode::SourceContext, 0, 9),
        "instances before the last statement, ahead of a setting in it");
  // A field called format, whose name is reserved, is a statement too
  check(source_error_at(prepare_error("instances { a: int }\nformat: int\n"),
                        iris::ErrorCode::SourceContext, 0, 9),
        "a field after instances");
  check(source_error_at(prepare_error("a: int\nparam n: 1e999..\n"),
                        iris::ErrorCode::SourceContext, 7, 12),
        "a late parameter, ahead of a number in it");
  check(source_error_at(
            prepare_error("xs: [until blank] line raw\nignore blank lines\n"),
            iris::ErrorCode::SourceContext, 27, 33),
        "a late setting, which does not reach the statements before it");
  // A number in a capture is no pattern error and keeps its place
  check(source_error_at(prepare_error("line \"{x:word} {x:0..1e999}\"\n"),
                        iris::ErrorCode::SourceDuplicate, 16, 17),
        "a repeated capture, ahead of a number after it");
  check(source_error_at(
            prepare_error("sections until \"{n:9223372036854775808..}\" "
                          "{ optional a: \"a\" word }\n"),
            iris::ErrorCode::SourceNumber, 19, 38),
        "a number in the capture of a terminator");
  // A key path is resolved after the body, whose errors come first
  check(
      source_error_at(prepare_error("instances key k { x: int, stop \"a\" }\n"),
                      iris::ErrorCode::SourceContext, 26, 30),
      "a setting in the body, ahead of the key");
  check(source_error_at(prepare_error("instances key f(1) { x: int }\n"),
                        iris::ErrorCode::SourceSyntax, 15, 16),
        "a call in a key path, at the bracket");
  check(source_error_at(prepare_error("instances key true { x: int }\n"),
                        iris::ErrorCode::SourceName, 14, 18),
        "a literal as a key path");
  check(source_error_at(prepare_error("x = true.a\n"),
                        iris::ErrorCode::SourceSyntax, 8, 9),
        "a field of a boolean literal");
  check(source_error_at(prepare_error("xs: [] { param k: int }\n"),
                        iris::ErrorCode::SourceContext, 9, 14),
        "a parameter in a block, ahead of the repetition that contains it");
  check(source_error_at(prepare_error("x: matrix[2, 2] int layout true\n"),
                        iris::ErrorCode::SourceName, 27, 31),
        "a literal as a layout path");
  check(source_error_at(prepare_error("x: 0..iris\n"),
                        iris::ErrorCode::SourceType, 6, 10),
        "a library as a value");
  check(source_error_at(
            prepare_error("a: [2] int\ncheck all(x in a: no(x)) \"\"\n"),
            iris::ErrorCode::SourceName, 29, 31),
        "an unknown function, ahead of the type of the body it is in");
  check(source_error_at(
            prepare_error("a: [2] int\ncheck all(x in a: size(a, 1)) \"\"\n"),
            iris::ErrorCode::SourceType, 29, 33),
        "a second argument, ahead of the type of the body it is in");
}

void checks_choices_before_reading() {
  check(source_error_at(prepare_error("x: choice {}\n"),
                        iris::ErrorCode::SourceSyntax, 3, 9),
        "a choice without branches, at its keyword");
  check(source_error_at(
            prepare_error("x: choice { otherwise => a {}, \"b\" => b {} }\n"),
            iris::ErrorCode::SourceContext, 12, 21),
        "a fallback before the last branch");
  check(source_error_at(
            prepare_error("x: choice { \"a\" => t {}, \"b\" => t {} }\n"),
            iris::ErrorCode::SourceDuplicate, 32, 33),
        "a repeated tag");
  check(source_error_at(
            prepare_error("x: choice { \"a\" => a {}, line \"b\" => b {} }\n"),
            iris::ErrorCode::SourceContext, 30, 33),
        "token and line patterns in one choice");
  check(source_error_at(prepare_error("x: choice { \"a b\" => a {} }\n"),
                        iris::ErrorCode::SourcePattern, 12, 17),
        "a blank in a token pattern");
  check(source_error_at(prepare_error("x: choice { \"{w:rest}\" => a {} }\n"),
                        iris::ErrorCode::SourceContext, 16, 20),
        "the rest of the line in a token pattern");
  check(source_error_at(
            prepare_error("x: line { y: choice { line \"a\" => a {} } }\n"),
            iris::ErrorCode::SourceContext, 22, 26),
        "a line choice inside a line");
  check(source_error_at(
            prepare_error(
                "x: choice { \"{n:int}\" => a {}, \"{m:0..9}\" => b {} }\n"),
            iris::ErrorCode::SourceDuplicate, 31, 41),
        "a pattern that an earlier one spells the same");
  // Captures spell their own syntax, so broader overlaps are legal
  struct Overlap {
    const char *spec;
    const char *first;
    const char *second;
    const char *what;
  };
  const std::array overlaps{
      Overlap{"x: choice { \"{f:float}\" => a {}, \"{w:word}\" => b {} }\n",
              "1.5", "abc", "a float before a word"},
      Overlap{
          "x: choice { \"{f:decimal places 1}\" => a {}, \"{w:float}\" => b {} "
          "}\n",
          "1.5", "1e5", "a decimal before a float"},
      Overlap{
          "type P = layouts { \"A\" => full }\nx: choice { \"{p:P}\" => a {}, "
          "\"{w:word}\" => b {} }\n",
          "A", "B", "a layouts word before a word"},
  };
  for (const Overlap &overlap : overlaps) {
    const iris::Spec spec = iris::Spec::parse(overlap.spec);
    check(spec.read_text(std::string(overlap.first) + "\n")["x"].tag() == "a",
          std::string(overlap.what) + ", read by the first branch");
    check(spec.read_text(std::string(overlap.second) + "\n")["x"].tag() == "b",
          std::string(overlap.what) + ", read by the second branch");
  }
}

void checks_bigints_before_reading() {
  check(source_error_at(prepare_error("x = 1n * 2n\n"),
                        iris::ErrorCode::SourceType, 7, 8),
        "a product of bigints");
  check(source_error_at(prepare_error("x = 1n + 1\n"),
                        iris::ErrorCode::SourceType, 7, 8),
        "a bigint and an int");
  check(source_error_at(prepare_error("x: 1n..2\n"),
                        iris::ErrorCode::SourceType, 3, 8),
        "a range of a bigint and an int");
  check(source_error_at(prepare_error("xs: [2] int\ny = xs[1n]\n"),
                        iris::ErrorCode::SourceType, 18, 22),
        "a bigint subscript, at the brackets");
  check(source_error_at(prepare_error("x: 1n.. subtract 1n\n"),
                        iris::ErrorCode::SourceType, 8, 16),
        "a bigint reader that subtracts, at subtract");
}

void checks_tags_and_members_before_reading() {
  check(source_error_at(prepare_error("x: int\ny = x is a\n"),
                        iris::ErrorCode::SourceType, 11, 12),
        "a tag test of an int, at the operand");
  check(source_error_at(
            prepare_error("x: choice { \"a\" => a {} }\ny = x is b\n"),
            iris::ErrorCode::SourceName, 35, 36),
        "an unknown tag, at the tag");
  check(source_error_at(prepare_error("x: choice { \"a\" => a { n: int }, "
                                      "\"b\" => b { m: int } }\ny = x.w\n"),
                        iris::ErrorCode::SourceName, 61, 62),
        "a member that no arm has");
  check(source_error_at(prepare_error("x: choice { \"a\" => a { n: int }, "
                                      "\"b\" => b { n: word } }\ny = x.n\n"),
                        iris::ErrorCode::SourceType, 62, 63),
        "a member of two types");
}

void commits_the_first_matching_branch() {
  // The int capture spells the token, so its overflow is final
  const iris::Spec spec = iris::Spec::parse(
      "x: choice { \"{n:int}\" => number {}, otherwise => name { w: word } "
      "}\n");
  const auto overflow = spec.try_read_text("99999999999999999999\n");
  check(!overflow &&
            (overflow.error().code() == iris::ErrorCode::InputOverflow),
        "an overflow never tries the fallback");
  const iris::Data name = spec.read_text("x9\n");
  check((name["x"].tag() == "name") && (name["x"]["w"].text() == "x9"),
        "the fallback reads the untouched token");
}

void computes_booleans_and_sums() {
  const iris::Spec spec =
      iris::Spec::parse("x: int\n"
                        "xs: [3] line int\n"
                        "sections until eof { optional a: \"a\" int }\n"
                        "c = present(a)\n"
                        "y = x == 15\n"
                        "total = sum(v in xs where v > 1: v * 2)\n");
  const iris::Data data = spec.read_text("15\n1\n2\n3\n");
  check(!data["c"].boolean() && data["y"].boolean(), "computed booleans");
  check(data["total"].integer() == 10, "a sum over a binder with a filter");
  check(spec.schema().field("c").kind() == iris::Kind::Bool,
        "a computed boolean field");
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
  const iris::Error layout =
      prepare_error("n: int\nx: matrix[n,n] int layout n\n");
  check(source_error_at(layout, iris::ErrorCode::SourceType, 33, 34),
        "a layout that is no layouts word, at its path");
  // A layout through fields names the word of a layouts reader
  const iris::Data nested =
      iris::Spec::parse("type P = layouts { \"A\" => full }\nh: { p: P }\n"
                        "x: matrix[1,1] int layout h.p\n")
          .read_text("A 7");
  check(nested["x"].int_matrix().cells()[0] == 7, "a layout through fields");
  check(
      prepare_error("h: { p: word }\nx: matrix[1,1] int layout h.p\n").code() ==
          iris::ErrorCode::SourceType,
      "a layout through fields that no layouts reader reads");

  // A matrix is indexed by row and cell, and its rows are its elements
  const iris::Data rows =
      iris::Spec::parse("m: matrix[2,3] int\nr = m[1]\nc = m[1][2]\n"
                        "n = size(m)\nf = flatten(m)\nt = sum(f)\n"
                        "q = all(row in m: size(row) == 3)\n")
          .read_text("1 2 3\n4 5 6");
  check(rows["r"].size() == 3 && rows["r"][0].integer() == 4, "a row");
  check(rows["c"].integer() == 6, "a cell");
  check(rows["n"].integer() == 2, "the size is the number of rows");
  check(rows["f"].size() == 6 && rows["t"].integer() == 21, "flattened");
  check(rows["q"].boolean(), "a quantifier over the rows");
  check(source_error_at(prepare_error("m: matrix[1,1] int\ny = sum(m)\n"),
                        iris::ErrorCode::SourceType, 23, 26),
        "a sum of a matrix, at the function");
}

void checks_routing_readers_before_reading() {
  check(source_error_at(prepare_error("x: decimal places 19\n"),
                        iris::ErrorCode::SourceNumber, 18, 20),
        "more than 18 places, at the places");
  check(source_error_at(prepare_error("x: 0..1.0\n"),
                        iris::ErrorCode::SourceType, 3, 9),
        "a range of an int and a float, at the range");
  check(source_error_at(prepare_error("type P = layouts { \"A\" => full\n"
                                      " \"A\" => lower by rows }\n"),
                        iris::ErrorCode::SourceDuplicate, 32, 35),
        "a word that names two layouts, at the second");
  check(source_error_at(
            prepare_error("f: 0..1\nx: if f == 1 then int else word\n"),
            iris::ErrorCode::SourceType, 11, 13),
        "conditional arms of two schemas, at `if`");
  check(
      source_error_at(
          prepare_error("xs: keyed 2 by id from 1 line { v: int, id: int }\n"),
          iris::ErrorCode::SourceType, 15, 17),
      "a keyed row that does not read its key first, at the key name");
  // Float and decimal defaults convert with the arm's reader
  const iris::Data defaults =
      iris::Spec::parse("sections until eof {\n  x: \"X\" float default 1.5\n"
                        "  d: \"D\" decimal places 2 default 0.25\n}\n")
          .read_text("");
  check(defaults["x"].number() == 1.5 && defaults["d"].integer() == 25,
        "float and decimal defaults");
  check(source_error_at(prepare_error("sections until eof {\n"
                                      "  d: \"D\" decimal places 1 default "
                                      "0.25\n}\n"),
                        iris::ErrorCode::SourceType, 55, 59),
        "a default the arm's reader rejects, at the default");
  check(source_error_at(prepare_error("sections until eof {\n"
                                      "  f: \"F\" float default (1.5)\n}\n"),
                        iris::ErrorCode::SourceType, 44, 49),
        "a parenthesised float default, at its parentheses");
  const iris::Data limits =
      iris::Spec::parse("y = iris.max_float\nz = iris.min_float\n")
          .read_text("");
  check(limits["y"].number() == std::numeric_limits<double>::max() &&
            limits["z"].number() == std::numeric_limits<double>::lowest(),
        "the float limits of the iris namespace");
}

void reads_routing_readers() {
  // A keyed row keeps the input location it was read at
  const iris::Spec keyed =
      iris::Spec::parse("xs: keyed 2 by id from 1 line { id: int, v: 0..9 }\n");
  const iris::Data ordered = keyed.read_text("2 4\n1 5\n");
  check(ordered["xs"][0]["v"].integer() == 5 &&
            ordered["xs"][1]["v"].integer() == 4,
        "rows in key order");
  check(read_error_at(keyed.try_read_text("2 4\n1 50\n"),
                      iris::ErrorCode::InputBounds, 6, 8, 44, 48,
                      iris::Path{"xs", std::size_t{0}, "v"}),
        "a bad value at its line, under its key's slot");
  check(read_error_at(keyed.try_read_text("2 4\n2 5\n"),
                      iris::ErrorCode::StructureKey, 4, 5, 4, 9,
                      iris::Path{"xs"}),
        "a repeated key at its token");
  // A failing condition in a keyed row names the row it was read from
  const auto failed =
      iris::Spec::parse("xs: keyed 3 by id from 1 line { id: int, v: float }\n"
                        "check all(x in xs: x.v < 2.0) \"v\"\n")
          .try_read_text("2 1\n3 5\n1 0\n");
  check(!failed && failed.error().code() == iris::ErrorCode::CheckFailed &&
            failed.error().path() == iris::Path{"xs", std::size_t{2}, "v"} &&
            failed.error().context().size() == 1 &&
            failed.error().context()[0].path ==
                iris::Path{"xs", std::size_t{2}},
        "a failed check with the binder's element as context");
  // A packed layout needs a square matrix, which only the read shows
  const auto layout = iris::Spec::parse("type P = layouts { \"L\" => lower by "
                                        "rows }\np: P\nx: matrix[2,3] int "
                                        "layout p\n")
                          .try_read_text("L 1 2 3");
  check(!layout && layout.error().code() == iris::ErrorCode::EvalLayout &&
            layout.error().spec_span() &&
            layout.error().spec_span()->start == 66 &&
            layout.error().spec_span()->end == 72 &&
            !layout.error().input_span(),
        "a packed layout of a matrix that is not square, at `layout`");
  // A section that a condition requires
  const iris::Spec required =
      iris::Spec::parse("sections until eof { m: \"M\" word\n"
                        " required when m == \"A\" a: \"X\" int }\n");
  check(!required.read_text("M B\n")["a"].present(),
        "a section that its condition does not require");
  check(read_error_at(required.try_read_text("M A\n"),
                      iris::ErrorCode::StructureMissing, 4, 4, 60, 63,
                      iris::Path{"a"}),
        "a section that its condition requires, at the end of the input");
  // The arm that a conditional selects reads the value
  const iris::Spec conditional =
      iris::Spec::parse("f: 0..1\nx: if f == 1 then [2] int else [1] int\n");
  check(conditional.read_text("0 7")["x"].size() == 1 &&
            conditional.read_text("1 7 8")["x"].size() == 2,
        "each arm of a conditional");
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

void checks_instances_before_reading() {
  check(source_error_at(prepare_error("instances { a: int }\nb: int\n"),
                        iris::ErrorCode::SourceContext, 0, 9),
        "a statement after the instances, at instances");
  check(source_error_at(prepare_error("a: { instances { b: int } }\n"),
                        iris::ErrorCode::SourceContext, 5, 14),
        "instances inside a block, at the keyword");
  check(source_error_at(prepare_error("instances 3\n"),
                        iris::ErrorCode::SourceSyntax, 11, 11),
        "instances without a block");
  check(source_error_at(prepare_error("instances 1.5 { a: int }\n"),
                        iris::ErrorCode::SourceType, 10, 13),
        "a count that is no integer, at the count");
  check(source_error_at(prepare_error("instances { n = 1 }\n"),
                        iris::ErrorCode::SourceContext, 0, 9),
        "an uncounted body that reads nothing, at the keyword");
  check(iris::Spec::parse("instances 0 { n = 1 }\n").read_all_text("").size() ==
            0,
        "a counted body may read nothing");
  check(source_error_at(prepare_error("instances key f { f: float }\n"),
                        iris::ErrorCode::SourceType, 14, 15),
        "a float key, at the key");
  check(source_error_at(prepare_error("instances key g { f: int }\n"),
                        iris::ErrorCode::SourceName, 14, 15),
        "an unknown key, at the key");
  check(source_error_at(prepare_error("a: int\ninstances { a: int }\n"),
                        iris::ErrorCode::SourceDuplicate, 19, 20),
        "a field of the body that the prefix has");
  check(!iris::Spec::parse("x: int\n").key_kind(), "no key");
  check(iris::Spec::parse("instances key k { k: int }\n").key_kind() ==
            iris::Kind::Int,
        "an int key");
  check(iris::Spec::parse("instances key k { k: word }\n").key_kind() ==
            iris::Kind::String,
        "a string key");
}

void checks_alphabets_before_reading() {
  check(prepare_error("x: chars\n").code() == iris::ErrorCode::SourceContext,
        "chars outside a line");
  check(prepare_error("x: line [] chars\n").code() ==
            iris::ErrorCode::SourceContext,
        "chars in an element of a line");
  check(source_error_at(prepare_error("x: line chars \"aba\"\n"),
                        iris::ErrorCode::SourceDuplicate, 17, 18),
        "a repeated character, at its second spelling");
  check(source_error_at(prepare_error("x: line chars \"a\\u{62}\\u{62}\"\n"),
                        iris::ErrorCode::SourceDuplicate, 22, 28),
        "a repeated escape, at its spelling");
  check(prepare_error("x: line chars \"\"\n").code() ==
            iris::ErrorCode::SourceType,
        "an empty alphabet");
  check(prepare_error("x: line chars as indices from 1\n").code() ==
            iris::ErrorCode::SourceSyntax,
        "indices without an alphabet");
  check(source_error_at(
            prepare_error(
                "x: line chars \"ab\" as indices from 9223372036854775807\n"),
            iris::ErrorCode::SourceNumber, 35, 54),
        "a last index outside the 64-bit range, at the base");
  check(prepare_error("x: one of \"a\" | \"b\" as indices from "
                      "99999999999999999999\n")
                .code() == iris::ErrorCode::SourceNumber,
        "a base outside the 64-bit range");
}

void reads_alphabets_and_indices() {
  const iris::Spec spec = iris::Spec::parse(
      "x: line chars \"ab\" as indices from 1\ny: line chars\n"
      "z: line chars \"\\u{e9}b\"\nw: one of \"lo\" | \"hi\" as indices from "
      "7\n");
  const iris::Data data = spec.read_text("abba\n\xc3\xa9"
                                         "x y\n\xc3\xa9"
                                         "b\nhi\n");
  check(data["x"].size() == 4 && data["x"][0].integer() == 1 &&
            data["x"][1].integer() == 2,
        "characters as indices");
  check(data["y"].size() == 4 && data["y"][0].text() == "\xc3\xa9" &&
            data["y"][2].text() == " ",
        "every character, a space too");
  check(data["z"][0].text() == "\xc3\xa9", "an escaped character");
  check(data["w"].integer() == 8, "a word as its index");
  check(spec.read_text("\n\n\nlo\n")["x"].size() == 0, "an empty line");
  check(read_error_at(spec.try_read_text("abba\nx\n\xc3\xa9"
                                         "c\nhi\n"),
                      iris::ErrorCode::InputSymbol, 9, 10, 59, 74,
                      iris::Path{"z", std::size_t{1}}),
        "a character outside the alphabet, at the character");
}

void binds_matrix_rows() {
  const iris::Spec spec =
      iris::Spec::parse("m: matrix[2, 3] int\n"
                        "check all(r in m: distinct(r)) \"dup\"\n"
                        "t = sum(r in m: sum(r))\n");
  check(spec.read_text("1 2 3\n4 5 6\n")["t"].integer() == 21,
        "a sum over the rows");
  const auto failed = spec.try_read_text("1 2 3\n4 5 5\n");
  check(read_error_at(failed, iris::ErrorCode::CheckFailed, 10, 11, 20, 25,
                      iris::Path{"m", std::size_t{1}, std::size_t{2}}),
        "the repeated cell of a row");
  const bool row_context = [&] {
    if (failed || (failed.error().context().size() != 1))
      return false;
    const iris::Witness &row = failed.error().context()[0];
    const std::optional<iris::Span> &span = row.input_span;
    return (row.path == iris::Path{"m", std::size_t{1}}) && span &&
           (span->start == 6) && (span->end == 6);
  }();
  check(row_context, "the row as context, at the start of its first cell");
  check(prepare_error("m: matrix[1, 1] int\ncheck all(r in m: r > 0) \"x\"\n")
                .code() == iris::ErrorCode::SourceType,
        "a row is no scalar");
}

/// The instances of a file of named lines of values, each with at least
/// three
constexpr std::string_view named = R"(instances key name {
  line "{name:word}"
  values: line [] int
  check size(values) > 2 "short"
}
)";

/// Return the error of `read`, or an error that no check expects
iris::Error error_of(const auto &read) {
  if (!read)
    return read.error();
  return {iris::ErrorCode::SourceSyntax, "no error"};
}

/// Whether `error` is the caller error `code` with `message`
bool caller_error(const iris::Error &error, iris::ErrorCode code,
                  std::string_view message) {
  return (error.code() == code) && (error.message() == message) &&
         !error.spec_span() && !error.input_span() && !error.instance();
}

void selects_instances() {
  const iris::Spec spec = iris::Spec::parse(named, "named.iris");
  constexpr std::string_view input = "a\n1 2 3\nb\n1\nc\n4 5 6\na\n7 8 9\n";
  check(caller_error(error_of(spec.try_read_text(input)),
                     iris::ErrorCode::CallSelection,
                     "the file has 4 instances, so a read needs a selector"),
        "several instances need a selector");
  const iris::Data c = spec.read_text(input, iris::Selector::key("c"));
  check(c["name"].text() == "c" && c["values"][2].integer() == 6,
        "the instance with a key");
  check(
      spec.read_text(input, iris::Selector::index(3))["values"][0].integer() ==
          7,
      "the instance at an index");
  check(caller_error(
            error_of(spec.try_read_text(input, iris::Selector::key("a"))),
            iris::ErrorCode::CallSelection,
            "2 instances have the key \"a\"; select one by index"),
        "a key that two instances have");
  check(caller_error(
            error_of(spec.try_read_text(input, iris::Selector::index(9))),
            iris::ErrorCode::CallSelection,
            "the file has no instance at index 9"),
        "an index past the instances");
  check(caller_error(
            error_of(spec.try_read_text(input, iris::Selector::key("z"))),
            iris::ErrorCode::CallSelection, "no instance has the key \"z\""),
        "a key that no instance has");
  const iris::Error rejected =
      error_of(spec.try_read_text(input, iris::Selector::key("b")));
  check(rejected.code() == iris::ErrorCode::CheckFailed &&
            rejected.instance() == 1 &&
            rejected.path() == iris::Path{"values"} && rejected.input_span() &&
            rejected.input_span()->start == 10,
        "a selected instance that a check rejects");
  // A key of the other kind fails before any input is read
  check(
      caller_error(error_of(spec.try_read_text("\xff", iris::Selector::key(1))),
                   iris::ErrorCode::CallSelector,
                   "the instance key is a string, not an int"),
      "an int selector for a string key");
  check(
      caller_error(error_of(iris::Spec::parse("instances key k { k: int }")
                                .try_read_text("1", iris::Selector::key("1"))),
                   iris::ErrorCode::CallSelector,
                   "the instance key is an int, not a string"),
      "a string selector for an int key");
  check(caller_error(error_of(iris::Spec::parse("x: int").try_read_text(
                         "1", iris::Selector::key(1))),
                     iris::ErrorCode::CallSelector,
                     "the reader spec declares no instance key to select by"),
        "a key selector without a key");
}

void reads_and_catalogs_all_instances() {
  const iris::Spec spec = iris::Spec::parse(named, "named.iris");
  const iris::Catalog catalog = spec.catalog_text("a\n1 2 3\nb\n1\nc\n4 5 6\n");
  check(catalog.size() == 3, "an entry for each instance");
  check(catalog[0].index() == 0 &&
            catalog[0].key() == std::optional{iris::InstanceKey("a")} &&
            !catalog[0].rejection(),
        "a valid instance");
  const std::optional<iris::Error> &rejection = catalog[1].rejection();
  check(rejection && (rejection->instance() == 1), "a rejected instance");
  std::size_t entries = 0;
  for (const iris::CatalogEntry &entry : catalog)
    entries += (entry.index() == entries) ? 1U : 0U;
  check(entries == 3, "entries in file order");
  const auto all = spec.try_read_all_text("a\n1 2 3\nb\n1\nc\n4 5 6\n");
  check(!all && all.error().instance() == 1, "read_all fails at a rejection");
  const iris::Instances instances =
      spec.read_all_text("a\n1 2 3\nc\n4 5 6 7\n");
  check(instances.size() == 2 && instances[1]["values"].size() == 4 &&
            instances.schema().kind() == iris::Kind::Record,
        "the record of each instance");
  // The records stay intact while the spec reads on
  const iris::Instances later = spec.read_all_text("d\n9 9 9\n");
  std::size_t names = 0;
  for (const iris::Data &record : instances)
    names += record["name"].text().size();
  check(names == 2 && instances[0]["values"][0].integer() == 1 &&
            later[0]["name"].text() == "d",
        "records of two reads");
  bool out_of_range = false;
  try {
    static_cast<void>(instances[2]);
  } catch (const iris::AccessError &) {
    out_of_range = true;
  }
  check(out_of_range, "an instance past the end");
  bool wrong_kind = false;
  try {
    if (const std::optional<iris::InstanceKey> &key = catalog[0].key())
      static_cast<void>(key->integer());
  } catch (const iris::AccessError &) {
    wrong_kind = true;
  }
  check(wrong_kind, "a string key is no int");
}

void orders_failures_of_whole_files() {
  const iris::Spec spec =
      iris::Spec::parse("n: int\ninstances n key id {\n  id: int\n  v: int\n"
                        "  check v > 0 \"positive\"\n}\n");
  // An input error after a rejection is the error of every operation
  constexpr std::string_view broken = "3\n1 -1\n2 2\n3 x\n";
  for (const iris::Error &error :
       {error_of(spec.try_read_text(broken, iris::Selector::index(0))),
        error_of(spec.try_read_all_text(broken)),
        error_of(spec.try_catalog_text(broken))})
    check(error.code() == iris::ErrorCode::InputToken &&
              error.instance() == 2 && error.path() == iris::Path{"v"},
          "a fatal error in an instance");
  // Input after the counted instances belongs to none
  const iris::Error trailing =
      error_of(spec.try_read_text("1\n1 1\n2 2\n", iris::Selector::index(0)));
  check(trailing.code() == iris::ErrorCode::TrailingInput &&
            !trailing.instance(),
        "trailing input before the selection");
  check(error_of(spec.try_read_text("2\n1 1\n1 2\n", iris::Selector::key(1)))
                .code() == iris::ErrorCode::CallSelection,
        "a selection before the rejection");
  const iris::Error negative = error_of(spec.try_catalog_text("-1\n"));
  check(negative.code() == iris::ErrorCode::EvalCount && !negative.instance(),
        "a negative count of instances");
  check(caller_error(error_of(spec.try_read_text("0\n")),
                     iris::ErrorCode::CallSelection,
                     "the file has 0 instances, so a read needs a selector"),
        "no instance to read");
  check(spec.read_all_text("0\n").size() == 0 &&
            spec.catalog_text("0\n").size() == 0,
        "no instances to list");
}

void reads_a_file_as_one_instance() {
  const iris::Spec spec = iris::Spec::parse("x: int\ncheck x > 0 \"neg\"\n");
  check(spec.read_text("5", iris::Selector::index(0))["x"].integer() == 5,
        "the instance at index 0");
  check(
      caller_error(error_of(spec.try_read_text("5", iris::Selector::index(1))),
                   iris::ErrorCode::CallSelection,
                   "the file has no instance at index 1"),
      "no instance at index 1");
  check(spec.read_all_text("5").size() == 1, "one record");
  const iris::Catalog catalog = spec.catalog_text("5");
  check(catalog.size() == 1 && catalog[0].index() == 0 && !catalog[0].key() &&
            !catalog[0].rejection(),
        "one entry");
  // Without instances, a failed check fails every operation
  check(error_of(spec.try_catalog_text("-5")).code() ==
                iris::ErrorCode::CheckFailed &&
            !error_of(spec.try_catalog_text("-5")).instance(),
        "a failed check outside instances");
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
  const auto array = iris::Spec::parse("xs: [2] int\ncheck xs[0] < 1 at xs "
                                       "\"m\"\n")
                         .try_read_text("3 4");
  check(!array && array.error().code() == iris::ErrorCode::CheckFailed &&
            array.error().path() == iris::Path{"xs"} &&
            array.error().input_span() &&
            array.error().input_span()->start == 0 &&
            array.error().input_span()->end == 0,
        "a location at an array, at the start of its record");
  check(prepare_error("x: int\ncheck x < 1 at iris.max_int \"m\"\n").code() ==
            iris::ErrorCode::SourceType,
        "a location names a value");
}

/// The origin of a long token, whose length does not pack with its start, is
/// kept whole, and so is that of a copy
void locates_long_tokens() {
  constexpr std::size_t length = 100000;
  const std::string input = "1 " + std::string(length, 'a') + "\n";
  for (const std::string_view source :
       {"n: int\nw: word\ncheck w == \"b\" \"other\"\n",
        "n: int\nw: word\nv = w\ncheck v == \"b\" \"other\"\n"}) {
    const auto read = iris::Spec::parse(source).try_read_text(input);
    check(!read && read.error().code() == iris::ErrorCode::CheckFailed &&
              read.error().input_span() &&
              (read.error().input_span()->start == 2) &&
              (read.error().input_span()->end == 2 + length),
          "the span of a long token");
  }
}

void locates_witnesses() {
  // The size of a string selects the string
  const auto size = iris::Spec::parse("s: word\ncheck size(s) > 1 \"short\"\n")
                        .try_read_text("x");
  check(!size && size.error().path() == iris::Path{"s"} &&
            size.error().input_span() &&
            size.error().input_span()->start == 0 &&
            size.error().input_span()->end == 1,
        "the size of a string, at the string");
  // A check of literals selects its record, at the record's start
  const auto literal =
      iris::Spec::parse("x: int\ncheck 1 > 2 \"never\"\n").try_read_text("5");
  check(!literal && literal.error().path() == iris::Path{} &&
            literal.error().input_span() &&
            literal.error().input_span()->start == 0 &&
            literal.error().input_span()->end == 0,
        "a check of literals, at its record");
  // Dynamic subscripts are the context of the witness
  const auto cell = iris::Spec::parse("k: int\nj: int\nm: matrix[2,2] int\n"
                                      "check m[k][j] > 0 \"positive\"\n")
                        .try_read_text("1 0\n1 2\n0 4");
  const std::vector<iris::Witness> subscripts{
      {.path = {"k"},
       .input_span = iris::Span{.origin = "<input>",
                                .start = 0,
                                .end = 1,
                                .line = 1,
                                .column = 1}},
      {.path = {"j"},
       .input_span = iris::Span{
           .origin = "<input>", .start = 2, .end = 3, .line = 1, .column = 3}}};
  check(!cell &&
            cell.error().path() ==
                iris::Path{"m", std::size_t{1}, std::size_t{0}} &&
            cell.error().context() == subscripts,
        "a cell with its subscripts as context");
}

/// The place of a failed check that `input` gives `spec`: its path and
/// input bytes
struct CheckPlace {
  iris::Path path;
  std::size_t start = 0;
  std::size_t end = 0;

  bool operator==(const CheckPlace &) const = default;
};

std::optional<CheckPlace> check_place(std::string_view spec,
                                      std::string_view input) {
  const auto read = iris::Spec::parse(spec).try_read_text(input);
  if (read || (read.error().code() != iris::ErrorCode::CheckFailed) ||
      !read.error().input_span())
    return std::nullopt;
  return CheckPlace{.path = read.error().path().value_or(iris::Path{}),
                    .start = read.error().input_span()->start,
                    .end = read.error().input_span()->end};
}

void locates_witnesses_without_descent() {
  // A compound operand of `!` or `==` gives no witness, so the record does
  check(check_place("a: [2] int\ncheck !(a[0] == 1) \"m\"\n", "1 2") ==
            CheckPlace{.path = {}, .start = 0, .end = 0},
        "a negated comparison, at its record");
  check(check_place("a: [2] int\ncheck all(x in a: x > 1) == true \"m\"\n",
                    "1 2") == CheckPlace{.path = {}, .start = 0, .end = 0},
        "a compared quantifier, at its record");
  // A negated path keeps its location
  check(check_place("a: [2] int\nok = a[1] > 5\ncheck !ok \"m\"\n", "7 9") ==
            CheckPlace{.path = {"a", std::size_t{1}}, .start = 2, .end = 3},
        "a negated path, at its input");
  // A failing `all` descends into a nested `all` over another array
  check(check_place("lim: [2] int\nxs: [2] int\n"
                    "check all(l in lim: all(x in xs: x > 1)) \"m\"\n",
                    "1 2 3 1") ==
            CheckPlace{.path = {"xs", std::size_t{1}}, .start = 6, .end = 7},
        "a nested quantifier, at its failing element");
}

void locates_source_errors_at_their_construct() {
  check(source_error_at(prepare_error("x: int\ny: [2] { param n: int }\n"),
                        iris::ErrorCode::SourceContext, 16, 21),
        "a parameter in a block, at its keyword");
  check(source_error_at(
            prepare_error("instances { a: int }\ninstances { b: int }\n"),
            iris::ErrorCode::SourceContext, 0, 9),
        "a statement after instances, at instances");
  check(source_error_at(prepare_error("stop \"\"\nx: int\n"),
                        iris::ErrorCode::SourcePattern, 5, 7),
        "an empty prefix, at its string");
  check(source_error_at(prepare_error("x: int subtract 1.5\n"),
                        iris::ErrorCode::SourceType, 7, 15),
        "an adjustment by a float, at subtract");
  check(
      source_error_at(prepare_error("a: [2] int\ncheck all(x in a: x) \"m\"\n"),
                      iris::ErrorCode::SourceType, 17, 20),
      "a quantifier of ints, at its name");
  check(source_error_at(prepare_error("a: int\nlet b = a.x\n"),
                        iris::ErrorCode::SourceType, 17, 18),
        "a field of a scalar, at the field name");
  check(source_error_at(prepare_error("a: [2] int\nlet b = a[\"x\"]\n"),
                        iris::ErrorCode::SourceType, 20, 25),
        "a string subscript, at the brackets");
  check(source_error_at(prepare_error("line \"{x:[2] int}\"\n"),
                        iris::ErrorCode::SourcePattern, 5, 18),
        "a capture of an array, at the whole pattern");
  check(source_error_at(prepare_error("line \"{x:int,}\"\n"),
                        iris::ErrorCode::SourcePattern, 5, 15),
        "a malformed capture reader, at the whole pattern");
  check(source_error_at(prepare_error("x: line { instances { a: int } }\n"),
                        iris::ErrorCode::SourceContext, 10, 19),
        "instances in a block, at its keyword");
  check(iris::Spec::try_parse("let n = 3\ninstances { let n = 4, a: int }\n")
            .has_value(),
        "an instance body shadows a prefix binding");
  check(source_error_at(prepare_error("n: int\ninstances { n: int }\n"),
                        iris::ErrorCode::SourceDuplicate, 19, 20),
        "an instance field that repeats a prefix field");
}

void copies_and_narrows() {
  // A computed field copies a record, and a later path reads through it
  const iris::Data copied =
      iris::Spec::parse("p: { a: int, b: [2] word }\nc = p\nd = c.b[1]\n")
          .read_text("1 x y");
  check(copied["c"]["a"].integer() == 1 && copied["d"].text() == "y",
        "a copied record");
  // A failure through a copy reports the value copied, at its token
  const auto at_token = [](const std::expected<iris::Data, iris::Error> &read,
                           const iris::Path &path, std::size_t start) {
    return !read && (read.error().code() == iris::ErrorCode::CheckFailed) &&
           (read.error().path() == path) && read.error().input_span() &&
           (read.error().input_span()->start == start) &&
           (read.error().input_span()->end == start + 1);
  };
  check(at_token(iris::Spec::parse("r: line { a: int, b: word }\nc = r\n"
                                   "check c.a > 5 \"x\"\n")
                     .try_read_text("1 x"),
                 {"r", "a"}, 0),
        "a copied record");
  constexpr std::string_view rows = "rs: [2] line { a: int, b: word }\n";
  check(at_token(iris::Spec::parse(std::string(rows) +
                                   "c = rs[1]\ncheck c.a > 5 \"x\"\n")
                     .try_read_text("7 x\n1 y"),
                 {"rs", std::size_t{1}, "a"}, 4),
        "a copied element");
  check(at_token(iris::Spec::parse(std::string(rows) +
                                   "c = rs\ncheck all(r in c: r.a > 5) "
                                   "\"x\"\n")
                     .try_read_text("7 x\n1 y"),
                 {"rs", std::size_t{1}, "a"}, 4),
        "a binder over a copied array");
  check(at_token(iris::Spec::parse("r: line { a: int, b: word }\nc = r\n"
                                   "d = c.a\ne = d\ncheck e > 5 \"x\"\n")
                     .try_read_text("1 x"),
                 {"r", "a"}, 0),
        "chained copies");
  check(at_token(iris::Spec::parse("items: [1] choice {\n"
                                   "  \"n\" => number { x: int }\n"
                                   "  \"s\" => text { name: word }\n}\n"
                                   "c = items\n"
                                   "check c[0] is number && c[0].x > 5 "
                                   "\"x\"\n")
                     .try_read_text("n 3"),
                 {"items", std::size_t{0}, "x"}, 2),
        "a copied variant");
  // Flattening skips absent values
  const iris::Data flat =
      iris::Spec::parse("xs: [2] { sections until \"END\" { optional v: \"V\" "
                        "int } }\nf = flatten(xs.v)\n")
          .read_text("V 1\nEND\nEND");
  check(flat["f"].size() == 1 && flat["f"][0].integer() == 1,
        "flatten through absent values");
  // A check that holds decides the condition of a required arm, which is
  // then required in the schema
  constexpr std::string_view required = "metric: word\n"
                                        "sections until eof {\n"
                                        "  required when metric == \"E\" w: "
                                        "after \"W\" [2] int\n}\n";
  check(iris::Spec::parse(required).schema().field("w").optional(),
        "an undecided condition leaves the arm optional");
  check(!iris::Spec::parse(std::string(required) +
                           "check metric == \"E\" \"explicit\"\n")
             .schema()
             .field("w")
             .optional(),
        "a check that decides the condition");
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
            duplicate.spec_span() &&
            duplicate.spec_span()->origin == twice[1].origin(),
        "a namespace bound twice, in the second declaration");
  const std::array constants{
      iris::Library("Gecode").constant("max_int", 1).constant("max_int", 2)};
  check(prepare_error("n: int\n", constants).code() ==
            iris::ErrorCode::LibraryConstant,
        "a constant defined twice");

  // Constants of every scalar type, and their portable declaration, which
  // reads back as the same library
  const iris::Library typed =
      iris::Library("G")
          .constant("a", 3)
          .constant("b", -2.5)
          .constant("s", "x\ty")
          .bigint_constant("big", "-1234567890123456789012")
          .constant("t", true);
  const iris::Library copy = iris::Library::parse(typed.declaration(), "g.lib");
  check(copy.name() == "G" && copy.origin() == "g.lib" &&
            copy.constants().size() == typed.constants().size(),
        "a declaration that reads back");
  for (std::size_t i = 0; i < copy.constants().size(); i++)
    check(copy.constants()[i].name == typed.constants()[i].name &&
              copy.constants()[i].value == typed.constants()[i].value,
          "a constant that reads back");
  const std::array both{copy};
  const iris::Data values =
      iris::Spec::parse("param k: int = G.a\nx = k + 1\ny = G.b\nz = G.s\n"
                        "w = G.big\nv = G.t\n",
                        "spec.iris", both)
          .read_text("");
  check(values["x"].integer() == 4 && values["y"].number() == -2.5 &&
            values["z"].text() == "x\ty" &&
            values["w"].bigint() == "-1234567890123456789012" &&
            values["v"].boolean(),
        "typed constants");

  // A malformed declaration fails in it: `1e` is the integer 1 and the
  // name `e`, which is the unexpected token
  const auto syntax =
      iris::Library::try_parse("library H\nlet a = 1e\n", "h.lib");
  check(!syntax && syntax.error().code() == iris::ErrorCode::LibrarySyntax &&
            syntax.error().spec_span() &&
            syntax.error().spec_span()->origin == "h.lib" &&
            syntax.error().spec_span()->start == 19 &&
            syntax.error().spec_span()->end == 20,
        "a malformed literal, at its unexpected token");
  // A syntax error comes before a constant that is defined twice or that its
  // type cannot represent
  const auto later_syntax = iris::Library::try_parse(
      "library H\nlet a = 1\nlet a = 1e999\nlet b = =\n", "h.lib");
  check(!later_syntax &&
            later_syntax.error().code() == iris::ErrorCode::LibrarySyntax &&
            later_syntax.error().spec_span() &&
            later_syntax.error().spec_span()->start == 42,
        "a syntax error before constant errors");
  const auto twice_defined =
      iris::Library::try_parse("library H\nlet a = 1e999\nlet a = 1\n");
  check(!twice_defined &&
            twice_defined.error().code() == iris::ErrorCode::LibraryConstant &&
            twice_defined.error().spec_span() &&
            twice_defined.error().spec_span()->start == 18,
        "the first constant error");
  // Subnormal floats and underflow are values; overflow is not
  const iris::Library tiny = iris::Library::parse(
      "library T\nlet a = 5e-324\nlet b = -1e-400\nlet c = 2.5e-310\n");
  const std::array tiny_libraries{tiny};
  const iris::Data tiny_values =
      iris::Spec::parse("a = T.a\nb = T.b\nc = T.c\n", "spec.iris",
                        tiny_libraries)
          .read_text("");
  check(tiny_values["a"].number() == std::numeric_limits<double>::denorm_min(),
        "a subnormal constant");
  check(tiny_values["b"].number() == 0.0 &&
            std::signbit(tiny_values["b"].number()),
        "a constant that underflows to negative zero");
  check(tiny_values["c"].number() == 2.5e-310, "a subnormal constant");
  check(
      iris::Library("T").constant("a", 5e-324).declaration().contains("5e-324"),
      "a subnormal constant of the typed builder");
  const std::array built{iris::Library("T").constant("a", 5e-324)};
  check(iris::Spec::parse("a = T.a\n", "spec.iris", built)
                .read_text("")["a"]
                .number() == 5e-324,
        "a subnormal constant of the typed builder reads");

  // A record shadows a library, whose members are then out of reach
  check(
      source_error_at(prepare_error("G: { a: int }\nx = G.a\ny = G.b\n", both),
                      iris::ErrorCode::SourceName, 28, 29),
      "a member that the shadowing record lacks");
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
  // Bigint arithmetic is charged by its digits, so a long value stops
  // promptly without storing more
  const iris::Spec big =
      iris::Spec::parse("x: bigint\nn: 0..\nrows: [n] { check x + x > 0n "
                        "\"p\" }\n");
  bool big_stopped = false;
  try {
    [[maybe_unused]] const auto result =
        big.try_read_text(std::string(20000, '7') + " 1000000000000000\n");
  } catch (const iris::ResourceStop &) {
    big_stopped = true;
  }
  check(big_stopped, "a resource stop for long bigint arithmetic");
  // An instance that no selection keeps still reads, and still stops
  const iris::Spec instances =
      iris::Spec::parse("n: int\ninstances n {\n  m: 0..\n  rows: [m] {}\n}\n");
  constexpr std::string_view many = "2\n1000000000000000\n1\n";
  const auto stops = [](auto read) {
    try {
      static_cast<void>(read());
    } catch (const iris::ResourceStop &) {
      return true;
    }
    return false;
  };
  check(stops([&] {
          return instances.try_read_text(many, iris::Selector::index(1));
        }),
        "a resource stop in an instance before the selected one");
  check(stops([&] { return instances.try_read_all_text(many); }),
        "a resource stop in read_all");
  check(stops([&] { return instances.try_catalog_text(many); }),
        "a resource stop in a catalog");
  // A caller's limit is no larger maximum
  const iris::ReadOptions unlimited{
      .max_work = std::numeric_limits<std::uint64_t>::max()};
  check(stops([&] {
          return instances.try_read_text(many, iris::Selector::index(1),
                                         "<input>", {}, unlimited);
        }),
        "the implementation's maximum below the caller's limit");
}

/// The least caller's maximum of work with which `spec` reads `input`
std::uint64_t least_work(const iris::Spec &spec, std::string_view input) {
  const auto reads = [&](std::uint64_t limit) {
    try {
      static_cast<void>(spec.read_text(input, "<input>", {},
                                       iris::ReadOptions{.max_work = limit}));
    } catch (const iris::ResourceStop &) {
      return false;
    }
    return true;
  };
  std::uint64_t low = 0;
  std::uint64_t high = 1;
  while (!reads(high)) {
    low = high;
    high *= 2;
  }
  while (low + 1 < high) {
    const std::uint64_t middle = low + ((high - low) / 2);
    (reads(middle) ? high : low) = middle;
  }
  return high;
}

void charges_long_comparisons() {
  // Each row compares two long strings or bigints that differ at most in
  // their last byte, which scans their bytes, so its work grows with their
  // length
  constexpr std::size_t length = 16000;
  constexpr std::size_t rows = 200;
  const std::string sevens(length, '7');
  const std::string other = std::string(length - 1, '7') + '8';
  const auto extra_work = [&](std::string_view spec_text,
                              const std::string &second) {
    const iris::Spec spec = iris::Spec::parse(spec_text);
    const std::string pair = sevens + ' ' + second + ' ';
    const std::uint64_t compared =
        least_work(spec, pair + std::to_string(rows));
    const std::uint64_t read = least_work(spec, pair + "0");
    const std::uint64_t short_rows =
        least_work(spec, "7 8 " + std::to_string(rows));
    return compared - read - short_rows;
  };
  // A unit stands for at most eight bytes; ask for half of that
  const std::uint64_t expected = rows * (length / 8) / 2;
  check(extra_work("s: word\nt: word\nn: 0..\n"
                   "rows: [n] { check s != t \"ne\" }\n",
                   other) > expected,
        "string comparisons are charged by their bytes");
  check(extra_work("s: bigint\nt: bigint\nn: 0..\n"
                   "rows: [n] { check s < t \"lt\" }\n",
                   other) > expected,
        "bigint comparisons are charged by their digits");
  check(extra_work("ws: [2] word\nn: 0..\n"
                   "rows: [n] { check max(ws) == ws[1] \"max\" }\n",
                   other) > expected,
        "string maxima are charged by their bytes");
  check(extra_work("ws: [2] word\nn: 0..\n"
                   "rows: [n] { check distinct(ws) \"d\" }\n",
                   other) > expected,
        "distinct strings are charged by their bytes");
}

/// Whether `call` throws a ResourceStop whose message names the caller's
/// limit
template <class Call> bool stops_at_callers_limit(Call call) {
  try {
    static_cast<void>(call());
  } catch (const iris::ResourceStop &stop) {
    return std::string_view(stop.what()).contains("caller's maximum");
  }
  return false;
}

void stops_at_the_callers_limit() {
  // Only the discarded first instance is long
  const iris::Spec spec =
      iris::Spec::parse("n: int\ninstances n {\n  m: 0..\n  rows: [m] {}\n}\n");
  constexpr std::string_view input = "2\n200\n1\n";
  const iris::ReadOptions small{.max_work = 100};
  check(spec.read_text(input, iris::Selector::index(1))["m"].integer() == 1 &&
            spec.read_all_text(input).size() == 2 &&
            spec.catalog_text(input).size() == 2,
        "no limit unless the caller sets one");
  check(stops_at_callers_limit([&] {
          return spec.read_text(input, iris::Selector::index(1), "<input>", {},
                                small);
        }),
        "a limit over a discarded instance");
  check(stops_at_callers_limit([&] {
          return spec.try_read_text(input, iris::Selector::index(1), "<input>",
                                    {}, small);
        }),
        "try_ forms throw the stop too");
  check(stops_at_callers_limit([&] {
          return spec.try_read_all_text(input, "<input>", {}, small);
        }),
        "a limit in read_all");
  check(stops_at_callers_limit(
            [&] { return spec.try_catalog_text(input, "<input>", {}, small); }),
        "a limit in a catalog");
  // dzn continues what the read left: with the smallest limit that reads
  // the file, nothing is left to render it
  const iris::Spec one = iris::Spec::parse("xs: [3] int\n");
  std::optional<iris::Data> tight;
  for (std::uint64_t limit = 1; !tight && (limit < 10000); limit++) {
    try {
      tight = one.read_text("1 2 3", "<input>", {},
                            iris::ReadOptions{.max_work = limit});
    } catch (const iris::ResourceStop &) {
      continue;
    }
  }
  check(tight && stops_at_callers_limit([&] { return tight->dzn(); }) &&
            one.read_text("1 2 3").dzn() == "xs = [1, 2, 3];\n",
        "dzn after a read at its limit");
}

/// Whether preparing `text` fails with E-SOURCE-SYNTAX at its last token,
/// a name of one byte before the final newline
bool syntax_error_at_the_end(std::string_view text) {
  const std::size_t at = text.size() - 2;
  return source_error_at(prepare_error(text), iris::ErrorCode::SourceSyntax, at,
                         at + 1);
}

void reports_syntax_errors_first() {
  // Each spec has an error of another kind before a syntax error at its
  // last token, the second `z` of `z: int z`; the syntax error wins
  const std::array<std::pair<std::string_view, iris::ErrorCode>, 10> earlier{{
      {"x = all(1)\n", iris::ErrorCode::SourceType},
      {"x = 99999999999999999999\n", iris::ErrorCode::SourceNumber},
      {"x = 1e999\n", iris::ErrorCode::SourceNumber},
      {"x = foo(1)\n", iris::ErrorCode::SourceName},
      {"param p: int\nformat \"a\"\n", iris::ErrorCode::SourceContext},
      {"format \"a\"\nformat \"b\"\n", iris::ErrorCode::SourceDuplicate},
      {"b: { param p: int }\n", iris::ErrorCode::SourceContext},
      {"b: { format \"a\" }\n", iris::ErrorCode::SourceContext},
      {"instances { a: int }\nb: int\n", iris::ErrorCode::SourceContext},
      {"line \"{a:int\"\n", iris::ErrorCode::SourcePattern},
  }};
  for (const auto &[text, code] : earlier) {
    const std::string spec(text);
    check(prepare_error(spec).code() == code, spec);
    check(syntax_error_at_the_end(spec + "z: int z\n"), spec);
  }
  // A comma after the term of a sum is a syntax error at the comma
  constexpr std::string_view sum =
      "xs: [2] int\nx = sum(v in xs where v > 0: v, 1)\n";
  const std::size_t comma = sum.find(',');
  check(source_error_at(prepare_error(sum), iris::ErrorCode::SourceSyntax,
                        comma, comma + 1),
        "a second argument of a sum");
  // Only a read may discard its result
  check(source_error_at(prepare_error("type _ = int\n"),
                        iris::ErrorCode::SourceName, 5, 6),
        "a type named `_`");
  check(source_error_at(prepare_error("let _ = 1\n"),
                        iris::ErrorCode::SourceName, 4, 5),
        "a let named `_`");
}

void reads_subnormal_literals() {
  const iris::Data data =
      iris::Spec::parse("a = 5e-324\nb = -1e-400\nc = 2.5e-310\n")
          .read_text("");
  check(data["a"].number() == std::numeric_limits<double>::denorm_min(),
        "the smallest subnormal");
  check(data["b"].number() == 0.0 && std::signbit(data["b"].number()),
        "underflow to negative zero");
  check(data["c"].number() == 2.5e-310, "a subnormal");
  check(source_error_at(prepare_error("a = 1e400\n"),
                        iris::ErrorCode::SourceNumber, 4, 9),
        "overflow");
}

void ends_captures_at_a_padded_colon() {
  // A capture before blanks and a `:` ends at the token's first `:`
  const iris::Spec spec = iris::Spec::parse("p: line \"{k:word} : {v:int}\"\n");
  for (const std::string_view input : {"x:5", "x : 5", "x: 5", "x :5"}) {
    const iris::Data data = spec.read_text(input);
    check(data["p"]["k"].text() == "x" && data["p"]["v"].integer() == 5, input);
  }
}

/// The expression of `text` that starts at the last `part` in it, as its span
std::pair<std::size_t, std::size_t> last(std::string_view text,
                                         std::string_view part) {
  const std::size_t at = text.rfind(part);
  return {at, at + part.size()};
}

void reads_any_line_reader_in_section_arms() {
  // An arm without `after` reads the rest of its label's line
  const iris::Spec arms = iris::Spec::parse(R"(sections until eof {
  ints: "I" [] int
  pair: "P" { a: int, b: int }
  grid: "G" matrix[2, 2] int
  either: "E" if true then [2] int else [2] int
  pick: "C" choice { "x" => x { v: int } }
  letters: "L" chars " abc"
  text: "R" raw
  d: "D" int default 7
}
)");
  const iris::Data data = arms.read_text(
      "I 1 2 3\nP 4 5\nG 1 2 3 4\nE 6 7\nC x 8\nL abc\nR any text\n");
  check(data["ints"].size() == 3 && data["pair"]["b"].integer() == 5 &&
            data["grid"].schema().kind() == iris::Kind::Matrix &&
            data["either"][1].integer() == 7 &&
            data["pick"].arm()["v"].integer() == 8 &&
            data["letters"].size() == 4 && data["text"].text() == " any text" &&
            data["d"].integer() == 7,
        "the readers of section arms");
  const iris::Spec keyed = iris::Spec::parse(
      "sections until eof { xs: \"X\" keyed 1..2 of [2] int }\n");
  check(keyed.read_text("X 2 3 4\nX 1 5 6\n")["xs"][1][1].integer() == 4,
        "an array as the payload of a keyed arm");

  // The label's line is one already, and only a scalar has a default
  for (const std::string_view reader :
       {"line int", "keyed 2 by i from 1 line { i: int }"}) {
    const std::string spec = "type t = " + std::string(reader) +
                             "\nsections until eof { x: \"X\" t }";
    check(prepare_error(spec).code() == iris::ErrorCode::SourceContext, spec);
  }
  constexpr std::string_view array =
      "sections until eof { x: \"X\" [2] int default 1 }";
  const auto [start, end] = last(array, "default");
  check(source_error_at(prepare_error(array), iris::ErrorCode::SourceSyntax,
                        start, end),
        "a default of an array");
}

void rejects_the_name_without_a_value() {
  // `_` names nothing that a result or an expression can use
  constexpr std::string_view tag = "v: choice { \"a\" => _ { x: int } }";
  const auto [start, end] = last(tag, "_");
  check(source_error_at(prepare_error(tag), iris::ErrorCode::SourceName, start,
                        end),
        "a tag `_`");
  check(iris::Library::try_parse("library m\nlet _ = 1\n")
                .error_or(iris::Error(iris::ErrorCode::SourceSyntax, ""))
                .code() == iris::ErrorCode::LibraryConstant,
        "a constant `_`");
}

void requires_the_blanks_of_a_pattern() {
  const iris::Spec tight = iris::Spec::parse("p: line \"a:{x:int}\"\n");
  check(tight.read_text("a:5")["p"]["x"].integer() == 5, "no blanks");
  for (const std::string_view input : {"a : 5", "a: 5", "a :5"})
    check(!tight.try_read_text(input), input);
  const iris::Spec spaced = iris::Spec::parse("p: line \"a : {x:int}\"\n");
  for (const std::string_view input : {"a : 5", "a: 5", "a :5", "a:5"})
    check(spaced.read_text(input)["p"]["x"].integer() == 5, input);
  // A label takes them whether it has them or not
  for (const std::string_view label : {"A:", "A :"}) {
    const iris::Spec labelled = iris::Spec::parse(
        "sections until eof { x: \"" + std::string(label) + "\" int }\n");
    for (const std::string_view input : {"A:5", "A : 5", "A :5"})
      check(labelled.read_text(input)["x"].integer() == 5, input);
  }
}

void types_the_place_of_a_check_alone() {
  // The place is typed as though the condition had not been tested
  constexpr std::string_view place = R"(v: choice {
  "a" => a { w: int }
  "b" => b { w: word }
}
check v is a at v.w "m"
)";
  check(prepare_error(place).code() == iris::ErrorCode::SourceType,
        "a place that the arms give two types");
}

void names_the_reader_that_is_no_scalar() {
  for (const std::string_view text :
       {"type pair = { a: int }\nm: matrix[2, 2] pair\n",
        "type pair = { a: int }\nparam p: pair\n"}) {
    const auto [start, end] = last(text, "pair");
    check(source_error_at(prepare_error(text), iris::ErrorCode::SourceType,
                          start, end),
          text);
  }
}

/// Whether the failed read of `input` with `text` points at `start` with a
/// failed check
bool check_fails_at(std::string_view text, std::string_view input,
                    std::size_t start) {
  const auto read = iris::Spec::parse(text).try_read_text(input);
  return !read && (read.error().code() == iris::ErrorCode::CheckFailed) &&
         read.error().input_span() &&
         (read.error().input_span()->start == start);
}

void starts_values_at_their_first_token() {
  // A token counts also when no field keeps it, literal text does not
  check(check_fails_at("r: { _: int, x: int }\ncheck false at r \"m\"\n",
                       "  1 2", 2),
        "a discarded token starts a record");
  check(check_fails_at("r: line \"at {x:int}\"\ncheck false at r \"m\"\n",
                       "at 5", 3),
        "the literal text of a pattern does not start a record");
  check(check_fails_at("n: int\nr: { c = n, x: int }\n"
                       "check false at r \"m\"\n",
                       "1 2", 2),
        "a computed field does not start a record");
  check(check_fails_at("n: int\nxs: [2] { ys: [n] int, c = n }\n"
                       "z: int\ncheck false at xs \"m\"\n",
                       "0 7", 1),
        "an array without input starts where it was entered");
}

void selects_the_layout_of_a_capture() {
  const iris::Spec spec = iris::Spec::parse(R"(type shape = layouts {
  "FULL" => full
  "UPPER" => upper by rows
}
line "form {f:shape}"
m: matrix[2, 2] int layout f
)");
  check(spec.read_text("form UPPER\n1\n")["m"].schema().kind() ==
            iris::Kind::Matrix,
        "a captured layout");
}

/// Whether the values of the field `name` of the schema may be absent, which
/// the data of a read of `input` must show too
bool may_be_absent(std::string_view text, std::string_view name,
                   std::string_view input) {
  const iris::Spec spec = iris::Spec::parse(text);
  const bool optional = spec.schema().field(name).optional();
  const auto data = spec.try_read_text(input);
  check(data && (data->schema().field(name).optional() == optional), text);
  return optional;
}

void narrows_what_a_path_computes() {
  // A computed path has the type that the checks of its record leave, in
  // whichever order they stand
  constexpr std::string_view block =
      R"(sections until "." { optional x: "x" int })";
  const std::string arm = "v: { " + std::string(block) + " }\n";
  constexpr std::string_view input = "x 1\n.\n";
  check(may_be_absent(arm + "y = v.x\n", "y", input), "no check");
  check(!may_be_absent(arm + "y = v.x\ncheck present(v.x) \"m\"\n", "y", input),
        "a check of the path after it");
  check(!may_be_absent(arm + "check present(v.x) \"m\"\ny = v.x\n", "y", input),
        "a check before it");
  check(!may_be_absent(arm + "y = v.x\ncheck present(y) \"m\"\n", "y", input),
        "a check of the computed field");
  check(!may_be_absent(arm + "y = v.x\nz = y\ncheck present(v.x) \"m\"\n", "z",
                       input),
        "an alias of an alias");
  check(!may_be_absent("sections until eof { optional xs: \"x\" [] int }\n"
                       "ys = xs\ncheck size(xs) >= 0 \"m\"\n",
                       "ys", "x 1 2\n"),
        "a comparison of a size");

  // What every element has, one element has
  const std::string rows = "rows: [2] { " + std::string(block) + " }\n";
  constexpr std::string_view two = "x 1\n.\nx 2\n.\n";
  const std::string every = rows + "check all(r in rows: present(r.x)) \"m\"\n";
  check(!may_be_absent(every + "y = rows[0].x\n", "y", two),
        "an element under a check of all");
  check(!may_be_absent(every + "y = rows.x[1]\n", "y", two),
        "an element of a projection");
  const std::string first = rows + "check present(rows.x[0]) \"m\"\n";
  check(!may_be_absent(first + "y = rows[0].x\n", "y", two),
        "one element by its other path");
  check(may_be_absent(first + "y = rows[1].x\n", "y", two), "another element");
  const iris::Spec projection = iris::Spec::parse(every + "ys = rows.x\n");
  check(!projection.schema().field("ys").element().optional(),
        "a projection under a check of all");

  // An index needs the array, so what it selects has a value
  constexpr std::string_view arms =
      R"(v: choice { "a" => a {}, "b" => b { m: [1] int, g: matrix[1, 1] int } }
)";
  for (const std::string_view path : {"v.m[0]", "v.g[0]", "v.g[0][0]"})
    check(!may_be_absent(std::string(arms) + "y = " + std::string(path) + '\n',
                         "y", "b 1 2"),
          path);

  // A nested record keeps the checks of its own end alone
  const iris::Spec nested = iris::Spec::parse(
      "r: { " + std::string(block) + ", check present(x) \"m\", y = x }\n");
  check(!nested.schema().field("r").field("y").optional(),
        "a computed field of a nested record");

  // A tag decides which arms a computed field shows
  constexpr std::string_view variant = R"(v: choice {
  "a" => a { x: int }
  "b" => b { x: int, sections until "." { optional l: "l" int } }
}
w = v
check v is a "m"
)";
  const iris::Spec copies = iris::Spec::parse(variant);
  const iris::Schema copied = copies.schema().field("w");
  check(copied.arms() == 1 && copied.tag(0) == "a", "the arm of a copy");
}

void keeps_fields_that_the_known_arm_lacks() {
  // The established arm lacks the field that a computed path names
  constexpr std::string_view arms =
      "v: choice { \"a\" => a { x: int }, \"b\" => b { w: int } }\n"
      "y = v.w\ncheck v is a \"m\"\n";
  const iris::Data data = iris::Spec::parse(arms).read_text("a 1");
  check(data.schema().field("y").optional() && !data["y"].present(),
        "a field of the other arm");
  constexpr std::string_view members = R"(x: {
  v: choice {
    "a" => a { m: { f: int } }
    "b" => b { m: { g: word, h: int } }
  }
  check v is a "one"
}
check x.v is b "two"
y = x.v.m.h
z = x.v.m
)";
  const auto read = iris::Spec::parse(members).try_read_text("a 1");
  check(!read && read.error().code() == iris::ErrorCode::CheckFailed,
        "checks that contradict each other");
}

void orders_library_errors() {
  // An invalid library comes after the syntax errors of the reader spec and
  // before its other errors
  const std::array libraries{iris::Library("int").constant("a", 1)};
  check(prepare_error("x: int int\n", libraries).code() ==
            iris::ErrorCode::SourceSyntax,
        "a syntax error first");
  check(prepare_error("x: missing\n", libraries).code() ==
            iris::ErrorCode::SourceLibrary,
        "an invalid library before an unknown name");
}

void finds_labels_among_many() {
  std::string labels;
  for (int k = 0; k < 2000; k++)
    labels +=
        std::string(k == 0 ? "" : " | ") + "\"w" + std::to_string(k) + '"';
  const iris::Spec spec =
      iris::Spec::parse("k: [3] one of " + labels + " as indices from 1\n");
  const iris::Data data = spec.read_text("w1500 w0 w1999");
  check(data["k"][0].integer() == 1501 && data["k"][1].integer() == 1 &&
            data["k"][2].integer() == 2000,
        "the indices of labels");
  check(spec.try_read_text("w2000").error().code() ==
            iris::ErrorCode::InputSymbol,
        "a word that is no label");
  // The first label that repeats an earlier one is the error
  constexpr std::string_view repeated =
      "k: one of \"a\" | \"b\" | \"b\" | \"a\"\n";
  const std::size_t second_b =
      repeated.find("\"b\"", repeated.find("\"b\"") + 1);
  check(source_error_at(prepare_error(repeated),
                        iris::ErrorCode::SourceDuplicate, second_b,
                        second_b + 3),
        "the first repeated label");
}

/// `count` copies of `text`
std::string repeated(std::string_view text, std::size_t count) {
  std::string out;
  for (std::size_t k = 0; k < count; k++)
    out += text;
  return out;
}

/// Whether preparing `spec` stops for its nesting rather than succeeding
bool stops(const std::string &spec) {
  try {
    static_cast<void>(iris::Spec::parse(spec));
  } catch (const iris::ResourceStop &) {
    return true;
  }
  return false;
}

// nesting_test.cpp has every form of nesting at the maximum
void stops_deep_nesting() {
  check(!stops("x = 1" + repeated(" + 1", 256) + '\n'), "a sum at the maximum");
  check(stops("x = 1" + repeated(" + 1", 200000) + '\n'),
        "a flat sum of 200,000 terms");
  // The levels around a pattern count in its captures
  const auto captured = [](std::size_t blocks) {
    return "x: " + repeated("{ y: ", blocks) + "{ line \"{v:0.." +
           repeated("(", 100) + "9" + repeated(")", 100) + "}\" }" +
           repeated(" }", blocks) + '\n';
  };
  check(!stops(captured(150)), "a capture inside nested blocks");
  check(stops(captured(200)), "a capture inside more nested blocks");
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
  const std::filesystem::path named_path = directory / "named.iris";
  const std::filesystem::path lines_path = directory / "lines.txt";
  std::ofstream(named_path, std::ios::binary) << named;
  std::ofstream(lines_path, std::ios::binary) << "a\n1 2 3\nb\n4 5 6\n";
  const iris::Spec lines = iris::Spec::load(named_path);
  check(
      lines.read(lines_path, iris::Selector::key("b"))["values"][0].integer() ==
              4 &&
          lines.try_read(lines_path, iris::Selector::index(0)) &&
          lines.read_all(lines_path).size() == 2 &&
          lines.try_read_all(lines_path) &&
          lines.catalog(lines_path).size() == 2 &&
          lines.try_catalog(lines_path),
      "the instances of a file");
  std::filesystem::remove_all(directory);
}

/// The JSON of what `source` reads from `input`, or the code and place of its
/// error
std::string outcome(const std::string &source, const std::string &input) {
  const auto data = iris::Spec::parse(source, "spec.iris").try_read_text(input);
  if (data)
    return std::string(data->canonical_json());
  const std::optional<iris::Span> &at = data.error().input_span();
  return std::string(iris::code_name(data.error().code())) + " " +
         (at ? std::to_string(at->start) + ".." + std::to_string(at->end)
             : "nowhere");
}

/// The aggregates of stored ints agree with those of the same ints gathered
/// from their arrays, on values and on where failures are
void aggregates_stored_ints() {
  std::string many;
  for (int i = 0; i < 20; i++)
    many += std::to_string(i) + " ";
  const std::string max = "9223372036854775807";
  for (const std::string &input :
       {std::string("4 1 3 -2"), std::string("7"), std::string(),
        std::string("5 6 5 6"), std::string("1 1"), max + " 1 -1",
        max + " -1 1", many + "20", many + "3"})
    for (const std::string_view statement :
         {"r = sum(", "r = min(", "r = max(", "check distinct("}) {
      const auto result = [&](std::string_view array) {
        return outcome(
            "xss: [1] line [] int\n" + std::string(statement) +
                std::string(array) + ")" +
                (statement.starts_with("check") ? " \"again\"\n" : "\n"),
            input);
      };
      check(result("xss[0]") == result("flatten(xss)"),
            std::string(statement) + ": " + input);
    }
  check(outcome("m: matrix[2, 3] int\nr = sum(m[1])\n", "1 2 3 4 5 6")
            .contains("\"r\":15"),
        "the sum of a row");
  check(outcome("m: matrix[2, 3] int\ncheck distinct(m[1]) \"again\"\n",
                "1 1 3 4 5 4") == "E-CHECK-FAILED 10..11",
        "the repeated cell of a row");
}

/// Bounds at the ends of the range, and those that name an index
void reads_within_bounds() {
  const std::string least = "-9223372036854775808";
  const std::string greatest = "9223372036854775807";
  const auto fails = [](const std::string &source, const std::string &input) {
    return outcome(source, input).starts_with("E-INPUT-BOUNDS");
  };
  check(fails("n: int\nx: 0..<n\n", least + " 0"), "nothing below the least");
  check(fails("n: int\nx: 0..<n\n", "0 0"), "an empty range");
  check(!fails("n: int\nx: int\ny: ..<n\n", greatest + " 0 1"),
        "below the greatest");
  check(fails("n: int\ny: ..<n\n", greatest + " " + greatest),
        "the greatest itself");
  check(!fails("xs: [3 as i] 0..i\n", "0 1 2"), "bounds that name the index");
  check(fails("xs: [3 as i] 0..i\n", "0 2 2"), "an index that bounds");
  check(fails("n: int\nxs: [] 0..n\n", "3 1 2 3 4"), "a later element");
}

/// What a condition finds is the token that the next reader takes, whatever
/// the bytes of the line
void reads_the_token_that_ended_a_list() {
  check(outcome("xs: [until 0] int\ny: word\n", "1 2 0 åä€\n")
            .contains("\"y\":\"åä€\""),
        "after a sentinel");
  check(outcome("ls: [until blank] line { a: int, r: rest }\nx: int\n",
                "1 en rätt lång rad\n2 a longer line of ASCII\n\n7\n")
            .contains("\"x\":7"),
        "after a blank line");
  check(outcome("xs: [] word\n", "abcdefg \xff\n")
            .starts_with("E-INPUT-UTF8 8..9"),
        "invalid UTF-8 after ASCII");
  check(outcome("xs: [] word\n", "abcdefghijklmnop\nabcdefg\n\xff")
            .starts_with("E-INPUT-UTF8 25..26"),
        "invalid UTF-8 on a later line");
}

} // namespace

int main() {
  try {
    prepares_format_name();
    reports_source_errors_before_reading();
    reads_parameters();
    checks_instances_before_reading();
    checks_alphabets_before_reading();
    reads_alphabets_and_indices();
    binds_matrix_rows();
    selects_instances();
    reads_and_catalogs_all_instances();
    orders_failures_of_whole_files();
    reads_a_file_as_one_instance();
    checks_choices_before_reading();
    checks_bigints_before_reading();
    checks_tags_and_members_before_reading();
    commits_the_first_matching_branch();
    computes_booleans_and_sums();
    checks_matrices_before_reading();
    checks_sections_before_reading();
    locates_keyed_payloads();
    settles_defaults_and_keys();
    locates_matrix_failures();
    checks_routing_readers_before_reading();
    reads_routing_readers();
    evaluates_check_locations_on_failure();
    locates_witnesses();
    locates_witnesses_without_descent();
    locates_source_errors_at_their_construct();
    copies_and_narrows();
    locates_captures_inside_patterns();
    reads_through_settings();
    reads_library_constants();
    keeps_earlier_results();
    locates_read_errors();
    locates_long_tokens();
    rejects_parameters();
    stops_at_the_work_limit();
    stops_at_the_callers_limit();
    charges_long_comparisons();
    reports_syntax_errors_first();
    reads_subnormal_literals();
    ends_captures_at_a_padded_colon();
    reads_any_line_reader_in_section_arms();
    rejects_the_name_without_a_value();
    requires_the_blanks_of_a_pattern();
    types_the_place_of_a_check_alone();
    names_the_reader_that_is_no_scalar();
    starts_values_at_their_first_token();
    selects_the_layout_of_a_capture();
    narrows_what_a_path_computes();
    keeps_fields_that_the_known_arm_lacks();
    orders_library_errors();
    finds_labels_among_many();
    stops_deep_nesting();
    loads_and_reads_files();
    aggregates_stored_ints();
    reads_within_bounds();
    reads_the_token_that_ended_a_list();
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
