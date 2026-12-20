// The call sites that errors of built specs carry: the statement of the
// builder whose text a language error points at, when build() rejects the
// text and when a read of the built spec fails, in nested blocks, through
// read_all(), and for a qualified name that no library declares. A spec
// parsed from text has none, and the driver's JSON never shows one.

#include <iris/build.hpp>
#include <iris/iris.hpp>

#include <cstdint>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <optional>
#include <source_location>
#include <string>
#include <string_view>

namespace {

using namespace iris::build;

int failures = 0;

void check(bool condition, std::string_view what,
           std::source_location where = std::source_location::current()) {
  if (condition)
    return;
  failures++;
  std::cerr << where.file_name() << ':' << where.line()
            << ": check failed: " << what << '\n';
}

/// Whether `site` is the line after `before`, in this file
bool next_line(const std::optional<std::source_location> &site,
               const std::source_location &before) {
  return site && (site->line() == before.line() + 1) &&
         (std::string_view(site->file_name()) == before.file_name());
}

void a_rejected_statement_in_a_nested_block() {
  SpecBuilder b;
  auto n = b.field("n").read(int_());
  std::source_location before;
  static_cast<void>(b.field("rows").each(n).block([&](auto &s1) {
    return s1.field("cells").each(2).block([&](auto &s2) {
      auto v = s2.field("v").read(int_());
      before = std::source_location::current();
      s2.field("v").read(int_());
      return v;
    });
  }));
  try {
    static_cast<void>(b.build());
    check(false, "a duplicate field");
  } catch (const BuildError &error) {
    check(error.kind() == BuildErrorKind::Language, "a language error");
    check(next_line(error.call_site(), before), "the duplicate's call site");
    check(std::string_view(error.what()).contains("call site"),
          "what() names the call site");
  }
}

void a_failed_check_in_every_read() {
  SpecBuilder b;
  std::source_location before;
  static_cast<void>(b.field("xs").each(2).block([&](auto &s1) {
    auto value = s1.field("v").read(int_());
    before = std::source_location::current();
    s1.check(value != 0, "nonzero");
    return value;
  }));
  const iris::Spec spec = b.build();
  try {
    static_cast<void>(spec.read_text("1 0"));
    check(false, "the second value fails");
  } catch (const iris::Error &error) {
    check(next_line(error.call_site(), before), "read names the check");
  }
  const auto tried = spec.try_read_text("1 0");
  check(!tried && next_line(tried.error().call_site(), before),
        "try_read names the check");
}

void read_all_names_the_statement() {
  SpecBuilder b;
  std::source_location before;
  static_cast<void>(b.instances([&](auto &i1) {
    auto x = i1.field("x").read(int_());
    before = std::source_location::current();
    i1.check(x > 0, "positive");
    return x;
  }));
  const iris::Spec spec = b.build();
  try {
    static_cast<void>(spec.read_all_text("1 0 2"));
    check(false, "the second instance fails");
  } catch (const iris::Error &error) {
    check(next_line(error.call_site(), before), "the check's call site");
  }
  const auto tried = spec.try_read_all_text("1 0 2");
  check(!tried && next_line(tried.error().call_site(), before),
        "try_read_all names the check");
}

void an_unknown_library_name() {
  SpecBuilder b;
  const std::source_location before = std::source_location::current();
  static_cast<void>(b.compute("x", library<std::int64_t>("Lib", "max")));
  try {
    static_cast<void>(b.build());
    check(false, "no library declares Lib.max");
  } catch (const BuildError &error) {
    check(error.kind() == BuildErrorKind::Language, "a language error");
    check(next_line(error.call_site(), before), "the compute's call site");
  }
}

void text_has_no_call_sites() {
  const iris::Spec spec = iris::Spec::parse("x: int\ncheck x > 0 \"positive\"");
  try {
    static_cast<void>(spec.read_text("0"));
    check(false, "the check fails");
  } catch (const iris::Error &error) {
    check(!error.call_site(), "no call site");
    check(!std::string_view(error.what()).contains("call site"),
          "what() names none");
  }
}

} // namespace

int main() {
  try {
    a_rejected_statement_in_a_nested_block();
    a_failed_check_in_every_read();
    read_all_names_the_statement();
    an_unknown_library_name();
    text_has_no_call_sites();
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
