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
#include <optional>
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
  const iris::Error param = prepare_error("param n: int\n");
  check(param.code() == iris::ErrorCode::SourceSyntax, "a later statement");
  check(param.message().contains("v1-035"), "names the task that brings it");
  const iris::Error library = prepare_error("library Gecode\n");
  check(library.code() == iris::ErrorCode::SourceSyntax &&
            library.message().contains("v1-035"),
        "another later statement");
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
                        iris::ErrorCode::SourceType, 19, 21),
        "a bigint subscript");
  check(source_error_at(prepare_error("x: 1n.. subtract 1n\n"),
                        iris::ErrorCode::SourceType, 8, 19),
        "a bigint reader that subtracts");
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
  const iris::Error nested =
      prepare_error("type P = layouts { \"A\" => full }\nh: { p: P }\n"
                    "x: matrix[1,1] int layout h.p\n");
  check(source_error_at(nested, iris::ErrorCode::SourceSyntax, 71, 74) &&
            nested.message().contains("v1-035"),
        "a layout through fields names its task");
  check(prepare_error("x: matrix[1,1] int\ny = x[0]\n")
            .message()
            .contains("v1-035"),
        "indexing a matrix names its task");
  check(prepare_error("x: matrix[1,1] int\ny = size(x)\n")
            .message()
            .contains("v1-035"),
        "a function of a matrix names its task");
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
  const iris::Error real_default =
      prepare_error("sections until eof { x: \"X\" float default 1.0 }\n");
  check(real_default.code() == iris::ErrorCode::SourceSyntax &&
            real_default.message().contains("v1-035"),
        "a float default names its task");
  check(prepare_error("y = iris.max_float\n").message().contains("v1-035"),
        "a float constant names its task");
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
                        iris::ErrorCode::SourceContext, 21, 22),
        "a statement after the instances, at the statement");
  check(source_error_at(prepare_error("a: { instances { b: int } }\n"),
                        iris::ErrorCode::SourceContext, 15, 16),
        "instances inside a block, after the keyword");
  check(source_error_at(prepare_error("instances 3\n"),
                        iris::ErrorCode::SourceSyntax, 12, 12),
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
            iris::ErrorCode::SourceType, 35, 54),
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
    entries += (entry.index() == entries) ? 1 : 0;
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

} // namespace

int main() {
  try {
    prepares_format_name();
    reports_source_errors_before_reading();
    names_the_task_of_later_forms();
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
