// Tests of checked narrowing: the boundaries of the target types, values
// that do not fit and where the error places them, copies of spans and rows
// into a memory resource, the read that stays intact after a failure, and
// narrowing through handles with the path of the misfit in the result.

#include <iris/iris.hpp>

#include <array>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <limits>
#include <memory_resource>
#include <optional>
#include <source_location>
#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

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

/// Return the NarrowingError that `call` throws, or nothing if it throws
/// none
template <class Call> std::optional<iris::NarrowingError> misfit(Call call) {
  try {
    static_cast<void>(call());
  } catch (const iris::NarrowingError &error) {
    return error;
  }
  return std::nullopt;
}

/// Whether `error` names `value` at `indices` and the range of T
template <class T>
bool names(const std::optional<iris::NarrowingError> &error, std::int64_t value,
           const std::vector<std::size_t> &indices) {
  return error && (error->value() == value) &&
         std::cmp_equal(error->min(), std::numeric_limits<T>::min()) &&
         std::cmp_equal(error->max(), std::numeric_limits<T>::max()) &&
         (std::vector<std::size_t>(error->indices().begin(),
                                   error->indices().end()) == indices);
}

void narrows_one_integer() {
  check(iris::narrow<std::int8_t>(std::int64_t{-128}) == -128, "int8 min");
  check(iris::narrow<std::int8_t>(std::int64_t{127}) == 127, "int8 max");
  check(names<std::int8_t>(
            misfit([] { return iris::narrow<std::int8_t>(std::int64_t{128}); }),
            128, {}),
        "int8 above");
  check(
      names<std::int8_t>(
          misfit([] { return iris::narrow<std::int8_t>(std::int64_t{-129}); }),
          -129, {}),
      "int8 below");
  check(iris::narrow<std::uint8_t>(std::int64_t{255}) == 255, "uint8 max");
  check(
      names<std::uint8_t>(
          misfit([] { return iris::narrow<std::uint8_t>(std::int64_t{256}); }),
          256, {}),
      "uint8 above");
  check(names<std::uint8_t>(
            misfit([] { return iris::narrow<std::uint8_t>(std::int64_t{-1}); }),
            -1, {}),
        "negative to uint8");
  const std::int64_t int_max = std::numeric_limits<int>::max();
  check(iris::narrow<int>(int_max) == std::numeric_limits<int>::max(),
        "int max");
  check(names<int>(misfit([&] { return iris::narrow<int>(int_max + 1); }),
                   int_max + 1, {}),
        "int above");
  const std::int64_t int64_max = std::numeric_limits<std::int64_t>::max();
  check(iris::narrow<std::uint64_t>(int64_max) ==
            static_cast<std::uint64_t>(int64_max),
        "uint64 takes every non-negative value");
  check(
      names<std::uint64_t>(
          misfit([] { return iris::narrow<std::uint64_t>(std::int64_t{-1}); }),
          -1, {}),
      "negative to uint64");
}

void narrows_spans() {
  const std::array<std::int64_t, 3> values{1, -2, 3};
  check(iris::narrow<int>(values) == std::vector<int>{1, -2, 3}, "span");
  check(iris::narrow<int>(std::span<const std::int64_t>()).empty(),
        "empty span");
  check(
      names<std::uint16_t>(
          misfit([&] { return iris::narrow<std::uint16_t>(values); }), -2, {1}),
      "first misfit in a span");

  std::array<std::byte, 64> buffer{};
  std::pmr::monotonic_buffer_resource memory(buffer.data(), buffer.size(),
                                             std::pmr::null_memory_resource());
  const std::pmr::vector<int> copied =
      iris::narrow<int>(values, std::pmr::polymorphic_allocator<int>(&memory));
  check(copied.get_allocator().resource() == &memory &&
            copied == std::pmr::vector<int>({1, -2, 3}),
        "span copied into a memory resource");
}

void narrows_rows() {
  // Rows [[1, 2], [], [3, 4000]], whose second row is empty
  const std::array<std::int64_t, 4> cells{1, 2, 3, 4000};
  const std::array<std::size_t, 4> offsets{0, 2, 2, 4};
  const iris::IntRows rows(cells.data(), offsets);
  check(iris::narrow<int>(rows) == std::vector<int>{1, 2, 3, 4000}, "rows");
  check(iris::narrow<int>(iris::IntRows()).empty(), "no rows");
  check(names<std::int8_t>(
            misfit([&] { return iris::narrow<std::int8_t>(rows); }), 4000,
            {2, 1}),
        "first misfit after an empty row");
}

void names_the_call_site() {
  const std::source_location here = std::source_location::current();
  const auto error =
      misfit([] { return iris::narrow<std::int8_t>(std::int64_t{300}); });
  check(error && error->call_site() &&
            (error->call_site()->line() == here.line() + 2) &&
            (std::string_view(error->call_site()->file_name()) ==
             here.file_name()),
        "call site of the caller");
  const std::string what = error ? error->what() : "";
  check(what.starts_with("300 does not fit in the target range -128..127\n"
                         "call site: "),
        "message of one integer");
  const std::array<std::int64_t, 1> values{-1};
  const auto in_span = misfit([&] { return iris::narrow<unsigned>(values); });
  check(in_span && std::string_view(in_span->what())
                       .starts_with("element 0 is -1, which does not fit in "
                                    "the target range 0..4294967295\n"),
        "message of an element");
}

// Existing handlers of misuse catch it too
static_assert(std::derived_from<iris::NarrowingError, iris::AccessError>);

void keeps_the_read() {
  const iris::Spec spec = iris::Spec::parse(R"(n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
}
)",
                                            "opening.iris");
  const iris::Data data =
      spec.read_text("2\n1 0 4\n2 0 2147483648 1 3\n", "jobs.txt");
  const iris::IntRows durations =
      data.project("jobs.steps.duration").int_rows();
  check(names<int>(misfit([&] { return iris::narrow<int>(durations); }),
                   2147483648, {1, 0}),
        "duration beyond int");
  check(data["jobs"][1]["steps"][0]["duration"].integer() == 2147483648 &&
            iris::narrow<std::int64_t>(durations[1]) ==
                std::vector<std::int64_t>{2147483648, 3},
        "the data after a failed conversion");
}

/// Whether `error` places its value at `path` and says so in its message
bool places(const std::optional<iris::NarrowingError> &error,
            const iris::Path &path, std::string_view message) {
  return error && error->path() && (*error->path() == path) &&
         std::string_view(error->what()).starts_with(message);
}

void narrows_through_handles() {
  const iris::Spec spec = iris::Spec::parse(R"(n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
}
)",
                                            "opening.iris");
  constexpr iris::Field<std::int64_t> n("n");
  constexpr iris::Field<std::int64_t, 1> m("jobs.m");
  constexpr iris::Field<std::int64_t, 2> duration("jobs.steps.duration");
  // The first job has no steps, so the misfit is the first value of the
  // second row
  const iris::Data data =
      spec.read_text("3\n0\n2 0 2147483648 1 3\n1 0 7\n", "jobs.txt");
  check(iris::narrow<int>(data, n) == 3, "a handle of depth 0");
  check(iris::narrow<std::uint8_t>(data, m) ==
            std::vector<std::uint8_t>{0, 2, 1},
        "a handle of depth 1");
  const auto beyond = misfit([&] { return iris::narrow<int>(data, duration); });
  check(
      names<int>(beyond, 2147483648, {1, 0}) &&
          places(beyond,
                 {"jobs", std::size_t{1}, "steps", std::size_t{0}, "duration"},
                 "jobs[1].steps[0].duration is 2147483648, which does not "
                 "fit in the target range -2147483648..2147483647"),
      "the path of a misfit after an empty row");
  std::pmr::monotonic_buffer_resource memory;
  const auto durations = iris::narrow<std::int64_t>(
      data, duration, std::pmr::polymorphic_allocator<std::int64_t>(&memory));
  check((durations.get_allocator().resource() == &memory) &&
            (std::vector<std::int64_t>(durations.begin(), durations.end()) ==
             std::vector<std::int64_t>{2147483648, 3, 7}),
        "the read after a failed conversion, into a memory resource");
  const iris::Data flat =
      iris::Spec::parse("y: int\nxs: [2] int\n", "flat.iris")
          .read_text("300\n1 300\n", "flat.txt");
  check(places(misfit([&] {
                 return iris::narrow<std::int8_t>(
                     flat, iris::Field<std::int64_t>("y"));
               }),
               {"y"},
               "y is 300, which does not fit in the target range "
               "-128..127"),
        "the path of a misfit of depth 0");
  check(places(misfit([&] {
                 return iris::narrow<std::int8_t>(
                     flat, iris::Field<std::int64_t, 1>("xs"));
               }),
               {"xs", std::size_t{1}}, "xs[1] is 300"),
        "the path of a misfit of depth 1");
  const std::array<std::int64_t, 1> loose{300};
  const auto unplaced =
      misfit([&] { return iris::narrow<std::int8_t>(std::span(loose)); });
  check(unplaced && !unplaced->path(), "no path without a handle");
}

} // namespace

int main() {
  try {
    narrows_one_integer();
    narrows_spans();
    narrows_rows();
    names_the_call_site();
    keeps_the_read();
    narrows_through_handles();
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
