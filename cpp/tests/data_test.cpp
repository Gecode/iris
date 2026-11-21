#include <iris/iris.hpp>

#include "json.hpp"

#include <algorithm>
#include <array>
#include <bit>
#include <cfenv>
#include <charconv>
#include <cmath>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <filesystem>
#include <iostream>
#include <iterator>
#include <limits>
#include <memory_resource>
#include <optional>
#include <ranges>
#include <source_location>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <system_error>
#include <thread>
#include <utility>
#include <variant>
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

/// Check that `f` throws AccessError
template <class F>
void misuse(F f, std::string_view what,
            std::source_location where = std::source_location::current()) {
  try {
    (void)f();
  } catch (const iris::AccessError &) {
    return;
  }
  check(false, what, where);
}

/// Test whether `values` are `expected`
bool same(std::span<const std::int64_t> values,
          const std::vector<std::int64_t> &expected) {
  return std::vector<std::int64_t>(values.begin(), values.end()) == expected;
}

void reads_entries() {
  const iris::Spec spec =
      iris::Spec::parse("n: int\nrepeat n {list c: int until 0}\n"
                        "w: word f: float x[0]: int",
                        "spec.iris");
  const iris::Data data =
      spec.read_text("3\n1 2 0\n0\n5 0\nhello 2.5\n", "input.txt");
  check(data.size() == 5, "entries");
  check((data.name(0) == "n") && (data.name(1) == "c") &&
            (data.name(2) == "w") && (data.name(3) == "f") &&
            (data.name(4) == "x"),
        "definition order");
  check(data.integer("n") == 3, "integer");
  check(data.number("n") == 3.0, "integer as number");
  check(data.text("w") == "hello", "word");
  check(data.value(1).type() == iris::ValueType::Int, "type");
  check(iris::type_name(data.value(1).type()) == "int", "type name");
  check(data.value(1).depth() == 2, "depth");
  // A ragged array with an empty row
  check(data.size("c") == 3, "rows");
  check(same(data.ints("c", {0}), {1, 2}), "first row");
  check(data.size("c", {1}) == 0, "empty row");
  check(data.ints("c", {1}).empty(), "empty row values");
  check(data.integer("c", {2, 0}) == 5, "path");
  const iris::ValueRef c = data.at("c");
  check((c[0][1].integer() == 2) && (c.at({2, 0}).integer() == 5), "traversal");
  check((c[2].depth() == 1) && (c[2].size() == 1), "row view");
  check(data.size("x") == 0, "empty array");
  check(data.ints("x").empty(), "empty array values");
  const std::optional<iris::ValueRef> f = data.find("f");
  check(f && (f->number() == 2.5), "find");
  check(!data.find("missing"), "no entry");
  check(iris::Data().size() == 0, "empty data");
}

void reads_floats() {
  const iris::Spec spec = iris::Spec::parse("f: float g[2]: num");
  const iris::Data data = spec.read_text("2.5 1 0.5");
  check(data.number("f") == 2.5, "float");
  check(data.value(1).type() == iris::ValueType::Float, "promoted");
  const std::span<const double> g = data.floats("g");
  check((g.size() == 2) && (g[0] == 1.0) && (g[1] == 0.5), "floats");
}

void rejects_misuse() {
  const iris::Spec spec =
      iris::Spec::parse("w: word repeat 2 {list c: int until 0}");
  const iris::Data data = spec.read_text("a 1 0 0");
  misuse([&] { return data.integer("w"); }, "integer of a string");
  misuse([&] { return data.integer("missing"); }, "unknown name");
  misuse([&] { return data.at("c", {2}); }, "index out of range");
  misuse([&] { return data.ints("c"); }, "ints of depth 2");
  misuse([&] { return data.floats("c", {0}); }, "floats of ints");
  misuse([&] { return data.at("c")[1][0]; }, "element of an empty row");
  misuse([&] { return data.value(2); }, "entry out of range");
  misuse([&] { return data.name(2); }, "name out of range");
  misuse([&] { return data.at("w").size(); }, "size of a single value");
}

/// Test whether `values` are `expected`
bool same(std::span<const double> values, const std::vector<double> &expected) {
  return std::vector<double>(values.begin(), values.end()) == expected;
}

void flattens_arrays() {
  const iris::Spec spec = iris::Spec::parse(
      "r[3]: int m[2][3]: int t[2][2][2]: float b[2][2][2]: int\n"
      "s[2][1]: word p[2][2]: num");
  const iris::Data data = spec.read_text("1 2 3\n"
                                         "1 2 3 4 5 6\n"
                                         "1 2 3 4 5 6 7 8.5\n"
                                         "1 2 3 4 5 6 7 8\n"
                                         "a b\n"
                                         "1 2 3 4.5\n");
  // Depth 1: the row and its length
  const iris::FlatArray<std::int64_t, 1> r = data.flat_ints<1>("r");
  check(same(r.elements(), {1, 2, 3}) && (r.extents()[0] == 3), "depth 1");
  // Depth 2: the leaves row by row, the very memory the rows view
  const iris::FlatArray<std::int64_t, 2> m = data.flat_ints<2>("m");
  check(same(m.elements(), {1, 2, 3, 4, 5, 6}), "depth 2 leaves");
  check((m.extents() == std::array<std::size_t, 2>{2, 3}), "depth 2 extents");
  check((m.elements().data() == data.ints("m", {0}).data()) &&
            (m.elements().data() + 3 == data.ints("m", {1}).data()),
        "depth 2 without a copy");
  check((m.at(0, 0) == 1) && (m.at(1, 2) == 6) && (m.at(1, 0) == 4),
        "element in row-major order");
  // Depth 3, floats, and a part that a path selects
  const iris::FlatArray<double, 3> t = data.flat_floats<3>("t");
  check(same(t.elements(), {1, 2, 3, 4, 5, 6, 7, 8.5}), "depth 3 leaves");
  check((t.extents() == std::array<std::size_t, 3>{2, 2, 2}),
        "depth 3 extents");
  check(t.at(1, 1, 1) == 8.5, "depth 3 element");
  const iris::FlatArray<std::int64_t, 2> block = data.flat_ints<2>("b", {1});
  check(same(block.elements(), {5, 6, 7, 8}) &&
            (block.extents() == std::array<std::size_t, 2>{2, 2}),
        "part of depth 3");
  check(same(data.at("b").flat_ints<3>().elements(), {1, 2, 3, 4, 5, 6, 7, 8}),
        "through a ValueRef");
  check(same(data.flat_floats<2>("p").elements(), {1, 2, 3, 4.5}),
        "num promoted to floats");

  misuse([&] { return m.at(2, 0); }, "row out of range");
  misuse([&] { return m.at(0, 3); }, "column out of range");
  misuse([&] { return data.flat_ints<1>("m"); }, "too shallow");
  misuse([&] { return data.flat_ints<3>("m"); }, "too deep");
  misuse([&] { return data.flat_ints<1>("m", {0, 0}); }, "single value");
  misuse([&] { return data.flat_floats<2>("m"); }, "floats of ints");
  misuse([&] { return data.flat_ints<3>("t"); }, "ints of floats");
  misuse([&] { return data.flat_ints<2>("s"); }, "ints of strings");
  misuse([&] { return data.flat_ints<2>("missing"); }, "unknown name");
}

void flattens_only_rectangular_arrays() {
  const iris::Spec spec =
      iris::Spec::parse("n: int repeat n {list c: int until 0}\n"
                        "repeat 2 {repeat 2 {list d: int until 0}}");
  const iris::Data data = spec.read_text("3\n1 2 0\n3 4 0\n5 0\n"
                                         "1 0 2 0\n3 0 4 5 0\n");
  misuse([&] { return data.flat_ints<2>("c"); }, "ragged rows");
  check(same(data.flat_ints<1>("c", {0}).elements(), {1, 2}),
        "row of a ragged array");
  // Equal rows of ragged rows
  misuse([&] { return data.flat_ints<3>("d"); }, "ragged at depth 3");
  check(same(data.flat_ints<2>("d", {0}).elements(), {1, 2}),
        "rectangular part of a ragged array");
}

void flattens_empty_arrays() {
  const iris::Spec spec = iris::Spec::parse(
      "e[0]: int z[0][3]: int w[2][0]: int u[2][0][4]: float f[0]: float\n"
      "n: int repeat n {list c: int until 0}");
  const iris::Data data = spec.read_text("0");
  const auto e = data.flat_ints<1>("e");
  check(e.elements().empty() && (e.extents()[0] == 0), "empty row");
  // An empty array keeps no length below its first empty level
  check((data.flat_ints<2>("z").extents() == std::array<std::size_t, 2>{0, 0}),
        "no rows");
  check((data.flat_ints<2>("w").extents() == std::array<std::size_t, 2>{2, 0}),
        "empty rows");
  check((data.flat_floats<3>("u").extents() ==
         std::array<std::size_t, 3>{2, 0, 0}),
        "empty at depth 2");
  check((data.flat_ints<2>("c").extents() == std::array<std::size_t, 2>{0, 0}),
        "no repetitions");
  // Without leaves, no leaf has the wrong type
  check(data.flat_ints<1>("f").elements().empty() &&
            data.flat_floats<1>("e").elements().empty(),
        "either type when empty");
  misuse([&] { return data.flat_ints<2>("e"); }, "depth still holds");
}

void flattens_through_handles() {
  const iris::Spec spec =
      iris::Spec::parse("m[2][2]: int t[2][1][2]: float p[2][2]: num\n"
                        "q[1][2]: num n: int repeat n {list c: int until 0}");
  const iris::Data data = spec.read_text("1 2 3 4 1 2 3 4.5 1 2.5 3 4 1 2\n"
                                         "2 1 0 2 3 0");
  constexpr iris::Field<std::int64_t, 2> m("m");
  constexpr iris::Field<double, 3, iris::Presence::Maybe> t("t");
  constexpr iris::Field<iris::Number, 2> p("p");
  constexpr iris::Field<iris::Number, 2> q("q");
  constexpr iris::Field<std::int64_t, 2> c("c");
  static_assert(std::same_as<decltype(data.get(m).flat()),
                             iris::FlatArray<std::int64_t, 2>>);
  static_assert(
      std::same_as<decltype(data.get(t)->flat()), iris::FlatArray<double, 3>>);
  static_assert(
      std::same_as<decltype(data.get(p).flat()), iris::FlatNumbers<2>>);
  check(same(data.get(m).flat().elements(), {1, 2, 3, 4}), "integers");
  const auto cube = data.get(t);
  check(cube && (cube->flat().extents() == std::array<std::size_t, 3>{2, 1, 2}),
        "floats");
  const iris::FlatNumbers<2> floats = data.get(p).flat();
  check(std::holds_alternative<iris::FlatArray<double, 2>>(floats) &&
            same(std::get<iris::FlatArray<double, 2>>(floats).elements(),
                 {1, 2.5, 3, 4}),
        "num as floats");
  const iris::FlatNumbers<2> ints = data.get(q).flat();
  check(std::holds_alternative<iris::FlatArray<std::int64_t, 2>>(ints) &&
            same(std::get<iris::FlatArray<std::int64_t, 2>>(ints).elements(),
                 {1, 2}),
        "num as integers");
  misuse([&] { return data.get(c).flat(); }, "ragged through a handle");
}

/// Return the AccessError that `f` throws, or nothing if it throws none
template <class F> std::optional<iris::AccessError> access_error(F f) {
  try {
    (void)f();
  } catch (const iris::AccessError &error) {
    return error;
  }
  return std::nullopt;
}

/// Whether `error` says `text`, and names a call in this file as its call
/// site: `site` if given
bool names_call_site(const std::optional<iris::AccessError> &error,
                     std::string_view text,
                     std::optional<std::source_location> site = std::nullopt) {
  if (!error || !error->call_site())
    return false;
  const std::string_view what = error->what();
  const std::source_location &call_site = *error->call_site();
  const std::string_view file = std::source_location::current().file_name();
  const std::string line = ":" + std::to_string(call_site.line()) + ":";
  return what.contains(text) && what.contains("\ncall site: ") &&
         what.contains(file) && what.contains(line) &&
         (call_site.file_name() == file) &&
         (!site || ((call_site.line() == site->line()) &&
                    (call_site.column() == site->column())));
}

void narrows_single_values() {
  using Limits = std::numeric_limits<std::int32_t>;
  constexpr std::int64_t min = Limits::min();
  constexpr std::int64_t max = Limits::max();
  static_assert(std::same_as<decltype(iris::narrow<int>(min)), int>);
  check(iris::narrow<std::int32_t>(min) == Limits::min(), "int32 minimum");
  check(iris::narrow<std::int32_t>(max) == Limits::max(), "int32 maximum");
  misuse([&] { return iris::narrow<std::int32_t>(max + 1); }, "above int32");
  misuse([&] { return iris::narrow<std::int32_t>(min - 1); }, "below int32");
  check(iris::narrow<std::uint32_t>(max + 1) == 2147483648U, "uint32 above");
  misuse([&] { return iris::narrow<std::uint32_t>(std::int64_t{-1}); },
         "negative unsigned");
  check(iris::narrow<std::uint8_t>(std::int64_t{255}) == 255, "uint8 maximum");
  misuse([&] { return iris::narrow<std::uint8_t>(std::int64_t{256}); },
         "above uint8");
  misuse([&] { return iris::narrow<std::uint64_t>(std::int64_t{-1}); },
         "negative uint64");
  constexpr std::int64_t least = std::numeric_limits<std::int64_t>::min();
  check(iris::narrow<std::int64_t>(least) == least, "identity");
  check(iris::narrow<short>(std::int64_t{-32768}) == -32768, "short");

  // The error names the value, the target range and the call
  const auto above =
      access_error([&] { return iris::narrow<std::int32_t>(max + 1); });
  check(names_call_site(above, "2147483648 does not fit in the target range "
                               "-2147483648..2147483647"),
        "names the value and the caller");
  const std::source_location site = std::source_location::current();
  const auto at_site =
      access_error([&] { return iris::narrow<std::int32_t>(min - 1, site); });
  check(names_call_site(at_site, "-2147483649 does not fit", site),
        "names the given call site");
  const auto unsigned_misfit = access_error(
      [&] { return iris::narrow<std::uint64_t>(std::int64_t{-1}); });
  check(unsigned_misfit && std::string_view(unsigned_misfit->what())
                               .contains("-1 does not fit in the target range "
                                         "0..18446744073709551615"),
        "names an unsigned range");
}

void narrows_arrays() {
  const iris::Spec spec = iris::Spec::parse("r[4]: int m[2][3]: int\n"
                                            "big[3]: int e[0]: int");
  const iris::Data data = spec.read_text("-2147483648 2147483647 0 -1\n"
                                         "1 2 3 4 5 -2147483648\n"
                                         "1 2147483648 -2147483649\n");
  // A span: one copy, element by element
  const std::vector<std::int32_t> r =
      iris::narrow<std::int32_t>(data.ints("r"));
  check(
      (r == std::vector<std::int32_t>{std::numeric_limits<std::int32_t>::min(),
                                      std::numeric_limits<std::int32_t>::max(),
                                      0, -1}),
      "span at the limits");
  check(r.capacity() == r.size(), "span copy sized exactly");
  check(iris::narrow<int>(data.ints("e")).empty(), "empty span");
  const std::source_location span_site = std::source_location::current();
  const auto big = access_error([&] {
    return iris::narrow<std::int32_t>(
        data.ints("big"), std::allocator<std::int32_t>(), span_site);
  });
  check(names_call_site(big,
                        "element 1 is 2147483648, which does not fit in the "
                        "target range -2147483648..2147483647",
                        span_site),
        "span names the first misfit");
  misuse([&] { return iris::narrow<std::uint16_t>(data.ints("r")); },
         "span of negatives to unsigned");
  // A flat array: its elements row by row
  const iris::FlatArray<std::int64_t, 2> m = data.flat_ints<2>("m");
  check((iris::narrow<int>(m) ==
         std::vector<int>{1, 2, 3, 4, 5, -2147483647 - 1}),
        "flat array at the limits");
  const auto narrow_m =
      access_error([&] { return iris::narrow<std::int16_t>(m); });
  check(names_call_site(narrow_m,
                        "element (1, 2) is -2147483648, which does not fit in "
                        "the target range -32768..32767"),
        "flat array names the indices of the misfit");
  const auto in_row = access_error([&] { return iris::narrow<short>(m[1]); });
  check(names_call_site(in_row, "element 2 is -2147483648"),
        "a row counts its indices from its start");
  const auto row = access_error(
      [&] { return iris::narrow<std::int32_t>(data.flat_ints<1>("big")); });
  check(row && std::string_view(row->what()).contains("element 1 is"),
        "flat row names one index");
  // Through handles
  constexpr iris::Field<std::int64_t, 1> r_handle("r");
  constexpr iris::Field<std::int64_t, 2> m_handle("m");
  check(iris::narrow<int>(data.get(r_handle)) ==
            std::vector<int>(r.begin(), r.end()),
        "span handle");
  check(iris::narrow<int>(data.get(m_handle).flat()).size() == 6,
        "flat handle");
  // Into memory the host chooses
  std::pmr::monotonic_buffer_resource memory;
  const std::pmr::vector<int> in_memory = iris::narrow<int>(
      data.flat_ints<2>("m"), std::pmr::polymorphic_allocator<int>(&memory));
  check((in_memory.get_allocator().resource() == &memory) &&
            (in_memory.size() == 6),
        "allocator of the copy");
  // Other misuse has no call site
  const auto unknown = access_error([&] { return data.ints("missing"); });
  check(unknown && !unknown->call_site(), "no call site for other misuse");
}

/// Whether `error` is an AccessError whose message contains `text`
bool says(const std::optional<iris::AccessError> &error,
          std::string_view text) {
  return error && std::string_view(error->what()).contains(text);
}

// A flat array is a view: a random-access range of its rows that borrows
// the data, and at depth 1 a contiguous range of its elements
static_assert(std::ranges::random_access_range<iris::FlatArray<double, 2>>);
static_assert(std::ranges::sized_range<iris::FlatArray<std::int64_t, 3>>);
static_assert(std::ranges::borrowed_range<iris::FlatArray<std::int64_t, 2>>);
static_assert(std::ranges::view<iris::FlatArray<std::int64_t, 2>>);
static_assert(std::ranges::contiguous_range<iris::FlatArray<double, 1>>);
static_assert(std::ranges::view<iris::FlatArray<double, 1>>);
static_assert(
    std::same_as<std::ranges::range_value_t<iris::FlatArray<double, 3>>,
                 iris::FlatArray<double, 2>>);
static_assert(
    std::same_as<std::ranges::range_reference_t<iris::FlatArray<double, 1>>,
                 const double &>);

// An index is an integer of at most 64 bits, which an error names exactly
static_assert(iris::ArrayIndex<int> && iris::ArrayIndex<std::size_t> &&
              iris::ArrayIndex<std::int64_t> &&
              iris::ArrayIndex<std::uint64_t>);
static_assert(!iris::ArrayIndex<bool> && !iris::ArrayIndex<char>);
#ifdef __SIZEOF_INT128__
static_assert(!iris::ArrayIndex<__int128> &&
              !iris::ArrayIndex<unsigned __int128>);
#endif

void indexes_flat_arrays() {
  const iris::Spec spec =
      iris::Spec::parse("r[3]: int m[2][3]: int t[2][2][2]: float");
  const iris::Data data = spec.read_text("1 2 3\n"
                                         "1 2 3 4 5 6\n"
                                         "1 2 3 4 5 6 7 8.5\n");
  // Depth 1: the element
  const iris::FlatArray<std::int64_t, 1> r = data.flat_ints<1>("r");
  static_assert(std::same_as<decltype(r[0]), std::int64_t>);
  check((r[0] == 1) && (r[2] == 3) && (r.size() == 3), "depth 1");
  // Depth 2: the row, which borrows the same memory
  const iris::FlatArray<std::int64_t, 2> m = data.flat_ints<2>("m");
  static_assert(std::same_as<decltype(m[0]), iris::FlatArray<std::int64_t, 1>>);
  const iris::FlatArray<std::int64_t, 1> second = m[1];
  check(same(second.elements(), {4, 5, 6}) &&
            (second.extents() == std::array<std::size_t, 1>{3}),
        "row of a matrix");
  check(second.elements().data() == m.elements().data() + 3, "row borrows");
  check((m.size() == 2) && (m[1][2] == 6) && (m[0][1] == 2),
        "element of a row");
  // Depth 3: a matrix, a row and an element
  const iris::FlatArray<double, 3> t = data.flat_floats<3>("t");
  static_assert(std::same_as<decltype(t[0]), iris::FlatArray<double, 2>>);
  check(same(t[1].elements(), {5, 6, 7, 8.5}) &&
            (t[1].extents() == std::array<std::size_t, 2>{2, 2}),
        "matrix of a cube");
  check(same(t[1][0].elements(), {5, 6}), "row of a cube");
  bool all_agree = true;
  for (int i = 0; i < 2; i++)
    for (int j = 0; j < 2; j++)
      for (int k = 0; k < 2; k++)
        all_agree = all_agree && (t[i][j][k] == t.at(i, j, k));
  check(all_agree, "operator[] agrees with at");
  // A temporary flat array still borrows the data, not itself
  check(data.flat_ints<2>("m")[1][0] == 4, "index a temporary");
  // Through a handle, and narrowed by rows
  constexpr iris::Field<std::int64_t, 2> m_handle("m");
  check(data.get(m_handle).flat()[1][1] == 5, "through a handle");
  check((iris::narrow<int>(m[1]) == std::vector<int>{4, 5, 6}), "narrow a row");
}

void iterates_rows() {
  const iris::Spec spec = iris::Spec::parse("m[3][2]: int t[2][2][2]: int");
  const iris::Data data = spec.read_text("1 2 3 4 5 6\n1 2 3 4 5 6 7 8\n");
  const iris::FlatArray<std::int64_t, 2> m = data.flat_ints<2>("m");
  // A range-for over the rows and their elements
  std::vector<std::int64_t> sums;
  for (const iris::FlatArray<std::int64_t, 1> row : m) {
    std::int64_t sum = 0;
    for (const std::int64_t x : row)
      sum += x;
    sums.push_back(sum);
  }
  check((sums == std::vector<std::int64_t>{3, 7, 11}), "range-for");
  // Algorithms, and the iterator's arithmetic
  check(std::ranges::equal(m[2], std::vector<std::int64_t>{5, 6}),
        "a row is a range of its elements");
  check(std::ranges::distance(m) == 3, "distance");
  const auto first = m.begin();
  check((m.end() - first == 3) && ((*(first + 2)).size() == 2) &&
            ((*(first + 2))[0] == 5) && (first[1][1] == 4),
        "random access");
  auto it = m.end();
  --it;
  check((it > first) && ((*it)[1] == 6) && (it - 2 == first) &&
            (2 + first == it),
        "backward and ordered");
  const auto found =
      std::ranges::find_if(m, [](const iris::FlatArray<std::int64_t, 1> row) {
        return row[0] == 3;
      });
  check(found - m.begin() == 1, "find a row");
  const auto last = std::ranges::max(
      m | std::views::transform([](auto row) { return row[1]; }));
  check(last == 6, "transform the rows");
  // The iterators of a temporary stay valid: it borrows the data
  const auto rows = std::ranges::find_if(
      data.flat_ints<3>("t"), [](auto matrix) { return matrix[0][0] == 5; });
  check((*rows)[1][1] == 8, "borrowed iterator");
}

void indexes_empty_flat_arrays() {
  const iris::Spec spec = iris::Spec::parse(
      "e[0]: int z[0][3]: int w[2][0]: int u[2][0][4]: float");
  const iris::Data data = spec.read_text("");
  // No elements
  const iris::FlatArray<std::int64_t, 1> e = data.flat_ints<1>("e");
  check((e.size() == 0) && (e.begin() == e.end()), "empty row");
  misuse([&] { return e[0]; }, "element of an empty row");
  // An outer extent of 0: no rows
  const iris::FlatArray<std::int64_t, 2> z = data.flat_ints<2>("z");
  check((z.size() == 0) && (z.begin() == z.end()), "no rows");
  misuse([&] { return z[0]; }, "row of a matrix without rows");
  // An inner extent of 0: empty rows
  const iris::FlatArray<std::int64_t, 2> w = data.flat_ints<2>("w");
  std::size_t rows = 0;
  for (const iris::FlatArray<std::int64_t, 1> row : w)
    rows += row.elements().empty() && (row.size() == 0) ? 1 : 0;
  check(rows == 2, "empty rows");
  misuse([&] { return w[1][0]; }, "element of an empty row of a matrix");
  const iris::FlatArray<double, 3> u = data.flat_floats<3>("u");
  check((u[1].extents() == std::array<std::size_t, 2>{0, 0}) &&
            (u[1].begin() == u[1].end()),
        "empty matrix of a cube");
  misuse([&] { return u[1][0]; }, "row of an empty matrix");
  // A default flat array is empty
  const iris::FlatArray<double, 2> none;
  check((none.size() == 0) && none.elements().empty() &&
            (none.extents() == std::array<std::size_t, 2>{0, 0}),
        "default flat array");
}

void rejects_bad_flat_indices() {
  const iris::Spec spec = iris::Spec::parse("m[2][3]: int");
  const iris::Data data = spec.read_text("1 2 3 4 5 6");
  const iris::FlatArray<std::int64_t, 2> m = data.flat_ints<2>("m");
  // operator[] checks each index as at() does
  check(says(access_error([&] { return m[2]; }),
             "index 2 is out of range (extent 2)"),
        "row out of range");
  check(says(access_error([&] { return m[1][3]; }),
             "index 3 is out of range (extent 3)"),
        "column out of range");
  // A negative index is named as negative
  check(says(access_error([&] { return m[-1]; }), "index -1 is negative"),
        "negative row");
  check(says(access_error([&] { return m[0][-3]; }), "index -3 is negative"),
        "negative column");
  check(says(access_error([&] { return m.at(-1, 0); }), "index -1 is negative"),
        "negative index in at");
  check(says(access_error([&] { return m.at(0, 3); }),
             "index 3 is out of range (extent 3)"),
        "column out of range in at");
  check(says(access_error([&] { return m.at(0U, std::size_t{0} - 1); }),
             "index 18446744073709551615 is out of range (extent 3)"),
        "an unsigned index is as large as it is");
  check(says(access_error([&] { return m[std::int64_t{1} << 40]; }),
             "index 1099511627776 is out of range (extent 2)"),
        "a wide index");
}

void passes_params() {
  iris::Params params{{"a", "1"}, {"b", "2"}};
  params.set("a", "3");
  params.set("c", "x");
  check(params.size() == 3, "params size");
  check((params.name(0) == "a") && (params.name(1) == "b") &&
            (params.name(2) == "c"),
        "first-set order");
  check(params.get("a") == "3", "replaced value");
  check(!params.get("d"), "unset name");
  misuse([&] { return params.name(3); }, "param name out of range");
  iris::Params copy = params;
  copy.set("b", "changed");
  check((params.get("b") == "2") && (copy.get("b") == "changed"),
        "copies are independent");

  const iris::Spec spec = iris::Spec::parse("param a param b=1.0 param c");
  const iris::Data data = spec.read_text("", "<input>", params);
  check(data.integer("a") == 3, "inferred integer");
  check(data.number("b") == 2.0, "float default");
  check(data.text("c") == "x", "inferred string");
}

/// Return the message of the std::invalid_argument that `f` throws, or
/// nothing if it throws none
template <class F> std::optional<std::string> invalid_argument_message(F f) {
  try {
    f();
  } catch (const std::invalid_argument &error) {
    return error.what();
  }
  return std::nullopt;
}

void sets_assignments() {
  iris::Params params{{"a", "1"}};
  params.set_assignment("b=2");
  check((params.size() == 2) && (params.name(1) == "b") &&
            (params.get("b") == "2"),
        "an assignment sets a name");
  params.set_assignment("a=3");
  check((params.size() == 2) && (params.name(0) == "a") &&
            (params.get("a") == "3"),
        "an assignment replaces the earlier value in its place");

  // The name ends at the first '=', and the rest is the value
  params.set_assignment("c=x=1,y=2");
  check(params.get("c") == "x=1,y=2", "a value with '=' and ','");
  params.set_assignment("d=");
  check(params.get("d") == "", "an empty value");
  params.set_assignment(" e = 4 ");
  check(params.get(" e ") == " 4 ", "whitespace is kept");

  // A missing '=' and an empty name are rejected, leaving the values
  // unchanged
  const auto rejects = [&](std::string_view assignment,
                           std::string_view message) {
    const iris::Params before = params;
    const std::optional<std::string> error =
        invalid_argument_message([&] { params.set_assignment(assignment); });
    bool unchanged = params.size() == before.size();
    for (std::size_t i = 0; unchanged && (i < params.size()); i++)
      unchanged = (params.name(i) == before.name(i)) &&
                  (params.get(params.name(i)) == before.get(params.name(i)));
    return (error == message) && unchanged;
  };
  check(
      rejects("f", "parameter assignment 'f' has no '='; expected NAME=VALUE"),
      "a missing '='");
  check(rejects("", "parameter assignment '' has no '='; expected NAME=VALUE"),
        "an empty assignment");
  check(rejects("=3", "parameter assignment '=3' has an empty name; expected "
                      "NAME=VALUE"),
        "an empty name");
  check(rejects("=", "parameter assignment '=' has an empty name; expected "
                     "NAME=VALUE"),
        "an empty name and value");

  const iris::Spec spec = iris::Spec::parse(R"(param a param c="" param d="")");
  iris::Params assigned;
  for (const std::string_view assignment : {"a=3", "c=x=1,y=2", "d="})
    assigned.set_assignment(assignment);
  const iris::Data data = spec.read_text("", "<input>", assigned);
  check((data.integer("a") == 3) && (data.text("c") == "x=1,y=2") &&
            data.text("d").empty(),
        "assigned values read");
}

void selects_instances() {
  const iris::Spec spec =
      iris::Spec::parse("param a instances {name: word n: int}", "spec.iris");
  // Instance 1 is named 2, and instance 2 is named b
  const std::string_view input = "2 10\nb 20\n99999999999999999999 30\n";
  const auto n_of = [&](const iris::Params &params) {
    return spec.read_text(input, "input.txt", params).integer("n");
  };

  iris::Params params{{"a", "1"}};
  params.select_instance(2);
  check(params.get("instance") == "2", "a number is written in decimal");
  check(n_of(params) == 20, "selected by number");
  params.select_instance_named("b");
  check((params.size() == 2) && (params.name(1) == "instance") &&
            (params.get("instance") == "b"),
        "a selection replaces the earlier one in its place");
  check(n_of(params) == 20, "selected by name");
  params.select_instance(1);
  check(n_of(params) == 10, "selected by number again");
  params.select_instance(std::size_t{std::numeric_limits<std::int64_t>::max()});
  check(params.get("instance") == "9223372036854775807", "the largest number");

  // An integer too large for 64 bits is a name
  params.select_instance_named("99999999999999999999");
  check(n_of(params) == 30, "an overflowing integer selects by name");
  // So are spellings that the integer conversion rejects
  for (const std::string_view name : {"1.0", " 2", "3x", "+-3", ""}) {
    params.select_instance_named(name);
    check(params.get("instance") == name, "a name that is not an integer");
  }

  // Number 0 and numbers beyond 64 bits are rejected at the call, which
  // leaves the selection unchanged
  params.select_instance(1);
  const std::source_location zero_site = std::source_location::current();
  const auto zero = access_error([&] {
    params.select_instance(0, zero_site);
    return 0;
  });
  check(names_call_site(zero, "instance numbers start at 1", zero_site),
        "number 0");
  const auto beyond = access_error([&] {
    params.select_instance(
        std::size_t{std::numeric_limits<std::int64_t>::max()} + 1);
    return 0;
  });
  check(names_call_site(beyond, "instance number 9223372036854775808 is above "
                                "9223372036854775807, the largest"),
        "a number beyond 64 bits");
  check(params.get("instance") == "1", "a rejected number selects nothing");

  // A name that the reader would read as a number is rejected
  const auto as_number = [&](std::string_view name, std::string_view number) {
    const auto error = access_error([&] {
      params.select_instance_named(name);
      return 0;
    });
    return names_call_site(error, "instance name '" + std::string(name) +
                                      "' reads as the number " +
                                      std::string(number));
  };
  check(as_number("2", "2"), "an integer name");
  check(as_number("+02", "2"), "a sign and leading zeros");
  check(as_number("-3", "-3"), "a negative integer");
  check(as_number("0", "0"), "zero");
  check(params.get("instance") == "1", "a rejected name selects nothing");

  // The reader takes those names as numbers too
  check(n_of(iris::Params{{"a", "1"}, {"instance", "+02"}}) == 20,
        "the reader selects +02 by number");
  for (const std::string_view name : {"-3", "0"}) {
    const auto read = spec.try_read_text(
        input, "input.txt", iris::Params{{"a", "1"}, {"instance", name}});
    check(!read && (read.error().code() == iris::ErrorCode::InstanceNumber),
          "the reader rejects a number below 1");
  }
}

void returns_errors() {
  const iris::Spec spec = iris::Spec::parse("x: int", "spec.iris");
  const auto failed = spec.try_read_text("\nabc", "input.txt");
  check(!failed.has_value(), "try_read_text error");
  if (!failed) {
    const iris::Error &error = failed.error();
    check(error.code() == iris::ErrorCode::ExpectedValue, "code");
    check(error.input_location() && (error.input_location()->line == 2) &&
              (error.input_location()->column == 1),
          "input location");
    check(error.spec_location() && (error.spec_location()->line == 1) &&
              !error.spec_location()->column,
          "spec line");
    check(error.context() == "x", "context");
    check(!error.record_path(), "no record path");
  }
  const auto unknown =
      spec.try_read_text("1", "input.txt", iris::Params{{"k", "1"}});
  check(!unknown && (unknown.error().code() == iris::ErrorCode::ParamUnknown) &&
            !unknown.error().input_location(),
        "unknown parameter");
  const auto read = spec.try_read_text("7", "input.txt");
  check(read && (read->integer("x") == 7), "try_read_text data");
  try {
    (void)spec.read_text("x");
    check(false, "read_text throws");
  } catch (const iris::Error &error) {
    check(error.code() == iris::ErrorCode::ExpectedValue, "thrown code");
  }
  bool thrown = false;
  try {
    (void)spec.read(std::filesystem::path("no/such/input.txt"));
  } catch (const std::system_error &) {
    thrown = true;
  }
  check(thrown, "missing file");
}

/// Return the input column of `error`, if it has one
std::optional<std::size_t> input_column(const iris::Error &error) {
  const std::optional<iris::Location> &at = error.input_location();
  return at ? at->column : std::nullopt;
}

/// Return the excerpt and caret lines of the diagnostic of `error`
std::string excerpt_lines(const iris::Error &error) {
  const std::string_view text = error.what();
  const std::size_t first = text.find('\n') + 1;
  const std::size_t third = text.find('\n', text.find('\n', first) + 1);
  return std::string(text.substr(first, third - first));
}

/// Check the excerpt and caret of long tokens, far columns, tabs and wide
/// characters with `spec`, which reads one int
void shows_excerpts_and_carets(const iris::Spec &spec) {
  // The longest diagnostic these checks accept
  constexpr std::size_t bound = 1024;
  const std::string token(std::size_t{1} << 20, 'a');
  const auto long_token = spec.try_read_text(token, "input.txt");
  check(!long_token &&
            (long_token.error().message() ==
             "expected int, found '" + std::string(100, 'a') + "...'") &&
            (std::string_view(long_token.error().what()).size() < bound),
        "long token quoted in part");
  if (!long_token)
    check(excerpt_lines(long_token.error()) ==
              "     1 | " + std::string(100, 'a') + "...\n       | ^",
          "long token excerpt");
  const auto cut_token =
      spec.try_read_text(std::string(99, 'a') + "\xc3\xa9", "input.txt");
  check(!cut_token && (cut_token.error().message() ==
                       "expected int, found '" + std::string(99, 'a') + "...'"),
        "quoted token cut at a character boundary");

  const auto far =
      spec.try_read_text(std::string(999'999, ' ') + "bad", "input.txt");
  check(!far && (input_column(far.error()) == 1'000'000) &&
            (std::string_view(far.error().what()).size() < bound),
        "far column bounded");
  if (!far)
    check(excerpt_lines(far.error()) == "     1 | " + std::string(100, ' ') +
                                            "...\n       | " +
                                            std::string(100, ' ') + "^",
          "far column caret under the cut");

  const auto tabs = spec.try_read_text("\t\tbad", "input.txt");
  check(!tabs && (input_column(tabs.error()) == 3), "tab column");
  if (!tabs)
    check(excerpt_lines(tabs.error()) == "     1 | " + std::string(16, ' ') +
                                             "bad\n       | " +
                                             std::string(16, ' ') + "^",
          "tabs expanded under the caret");

  const iris::Spec word = iris::Spec::parse("a: word x: int", "spec.iris");
  const auto wide = word.try_read_text("\xe8\xaa\x9e\xc3\xa9 bad", "input.txt");
  check(!wide && (input_column(wide.error()) == 7), "wide column");
  if (!wide)
    check(excerpt_lines(wide.error()) ==
              "     1 | \xe8\xaa\x9e\xc3\xa9 bad\n       |     ^",
          "wide characters take two cells");
  const auto controls = word.try_read_text("a\x01\x7f bad", "input.txt");
  check(!controls && (input_column(controls.error()) == 5), "control column");
  if (!controls)
    check(excerpt_lines(controls.error()) ==
              "     1 | a\\u{1}\\u{7f} bad\n       | " + std::string(13, ' ') +
                  "^",
          "control characters escaped");
}

/// Check that messages quote long values, spec tokens and check texts in
/// part, and that their diagnostics and JSON stay short
void quotes_long_alphabet_in_part() {
  constexpr std::size_t bound = 2048;
  const std::string mib(std::size_t{1} << 20, 'a');
  const auto symbol = [](const std::string &alphabet,
                         const std::string &blank) {
    const iris::Spec spec = iris::Spec::parse(
        "g[1][1]: alphabet \"" + alphabet + "\" blank \"" + blank + "\"",
        "spec.iris");
    return spec.try_read_text("z", "input.txt");
  };
  const std::string prefix = "unexpected symbol 'z', expected one of '";
  const auto large = symbol(mib, "");
  check(!large && (large.error().message() ==
                   prefix + std::string(100, 'a') + "...'"),
        "long alphabet quoted in part");
  if (!large)
    check((std::string_view(large.error().what()).size() < bound) &&
              (iris::driver::encode_error(large.error()).size() < bound),
          "long alphabet diagnostic and JSON bounded");
  const auto blank = symbol("a", std::string(std::size_t{1} << 20, 'b'));
  check(!blank && (blank.error().message() ==
                   prefix + "a" + std::string(99, 'b') + "...'"),
        "long blank quoted in part");
  if (!blank)
    check(iris::driver::encode_error(blank.error()).size() < bound,
          "long blank JSON bounded");
  const std::string a98(98, 'a');
  const auto across = symbol(a98, "xyw");
  check(!across && (across.error().message() == prefix + a98 + "xy...'"),
        "blank cut across the boundary");
  const auto exact = symbol(a98, "xy");
  check(!exact && (exact.error().message() == prefix + a98 + "xy'"),
        "blank ending at the boundary");
  const auto wide = symbol(a98, "x\xc3\xa9");
  check(!wide && (wide.error().message() == prefix + a98 + "x...'"),
        "blank character cut at the boundary");
}

void quotes_long_text_in_part() {
  constexpr std::size_t bound = 2048;
  const std::string q(std::size_t{1} << 20, 'q');
  const iris::Spec layout =
      iris::Spec::parse("f: word  w[2][2]: int layout f", "spec.iris");
  const auto value = layout.try_read_text(q + " 1 2 3 4", "input.txt");
  check(!value && (value.error().message() ==
                   "unknown matrix layout '" + std::string(100, 'q') + "...'"),
        "long layout value quoted in part");
  if (!value)
    check((std::string_view(value.error().what()).size() < bound) &&
              (iris::driver::encode_error(value.error()).size() < bound),
          "long layout value diagnostic and JSON bounded");
  const iris::Spec rectangle =
      iris::Spec::parse("f: word  w[2][3]: int layout f", "spec.iris");
  const auto shape = rectangle.try_read_text(q + " 1 2 3 4 5 6", "input.txt");
  check(!shape &&
            (shape.error().message() ==
             "layout " + std::string(100, 'q') + "... needs a square matrix"),
        "long layout of a rectangular matrix quoted in part");
  if (!shape)
    check(iris::driver::encode_error(shape.error()).size() < bound,
          "long layout of a rectangular matrix JSON bounded");
  const iris::Spec named =
      iris::Spec::parse("type " + q + " = int\nx: " + q, "spec.iris");
  const auto typed = named.try_read_text("oops", "input.txt");
  check(!typed && (typed.error().message().size() < bound),
        "long type name quoted in part");
  if (!typed)
    check(iris::driver::encode_error(typed.error()).size() < bound,
          "long type name JSON bounded");
  const auto token = iris::Spec::try_parse(q + "\n", "spec.iris");
  check(!token && (token.error().message() ==
                   "unknown statement '" + std::string(100, 'q') + "...'"),
        "long spec token quoted in part");
  if (!token)
    check((std::string_view(token.error().what()).size() < bound) &&
              (iris::driver::encode_error(token.error()).size() < bound),
          "long spec token diagnostic and JSON bounded");
  const iris::Spec checked =
      iris::Spec::parse("check 0 \"" + q + "\"", "spec.iris");
  const auto failed = checked.try_read_text("", "input.txt");
  check(!failed && (failed.error().message() ==
                    "check failed: " + std::string(100, 'q') + "..."),
        "long check text quoted in part");
}

void shows_diagnostics() {
  const iris::Spec spec = iris::Spec::parse("x: int", "spec.iris");
  const auto failed = spec.try_read_text("\nabc \t\n", "input.txt");
  check(!failed && (failed.error().excerpt() == "abc     "),
        "excerpt with a tab expanded");
  if (!failed)
    check(std::string_view(failed.error().what()) ==
              "input.txt:2:1: " + failed.error().message() +
                  "\n     2 | abc     "
                  "\n       | ^"
                  "\n  while reading: x"
                  "\n  spec: spec.iris:1",
          "diagnostic");
  const std::string long_line(120, 'y');
  const auto cut = spec.try_read_text(long_line, "input.txt");
  check(!cut && (cut.error().excerpt() == std::string(100, 'y') + "..."),
        "excerpt cut after 100 bytes");
  shows_excerpts_and_carets(spec);
  quotes_long_text_in_part();
  quotes_long_alphabet_in_part();

  // An earlier rejection in the instance may explain the error
  const iris::Spec instances = iris::Spec::parse(
      "instances {name: word n: int check n > 0 \"positive\" m: int}",
      "spec.iris");
  const auto noted = instances.try_read_text("a 0 x\n", "input.txt",
                                             iris::Params{{"instance", "b"}});
  check(!noted && (noted.error().code() == iris::ErrorCode::ExpectedValue) &&
            (noted.error().earlier_rejection() == "positive"),
        "earlier rejection");
  if (!noted)
    check(
        std::string_view(noted.error().what())
            .ends_with("\n  after an earlier error in the instance: positive"),
        "earlier rejection note");
  // The rejected instance itself has no note
  const auto selected = instances.try_read_text(
      "a 0 1\n", "input.txt", iris::Params{{"instance", "a"}});
  check(!selected &&
            (selected.error().code() == iris::ErrorCode::CheckFailed) &&
            !selected.error().earlier_rejection(),
        "rejection without note");
}

void catalogs_instances() {
  const iris::Spec spec = iris::Spec::parse(
      "instances {name: word n: int check n > 0 \"positive\"}", "spec.iris");
  const iris::Data catalog = spec.catalog_text("a 1\nb 0\n", "input.txt");
  check((catalog.size() == 3) && (catalog.name(0) == "instances") &&
            (catalog.name(1) == "name") && (catalog.name(2) == "failed"),
        "catalog entries");
  check(catalog.integer("instances") == 2, "instance count");
  check((catalog.text("name", {0}) == "a") &&
            (catalog.text("name", {1}) == "b"),
        "instance names");
  check((catalog.text("failed", {0}).empty()) &&
            (catalog.text("failed", {1}) == "positive"),
        "rejection summaries");
  // The selector does not restrict a catalog
  const auto selected = spec.try_catalog_text("a 1\nb 2\n", "input.txt",
                                              iris::Params{{"instance", "b"}});
  check(selected && (selected->size() == 2) &&
            (selected->integer("instances") == 2),
        "try_catalog_text data");
  const auto failed = spec.try_catalog_text("a x\n", "input.txt");
  check(!failed && (failed.error().code() == iris::ErrorCode::ExpectedValue) &&
            (failed.error().context() == "instance [1] > n"),
        "try_catalog_text error");
  bool thrown = false;
  try {
    check(!spec.try_catalog(std::filesystem::path("no/such/input.txt")),
          "no catalog of a missing file");
  } catch (const std::system_error &) {
    thrown = true;
  }
  check(thrown, "missing catalog file");
}

static_assert(std::same_as<decltype(iris::catalog::instances),
                           const iris::Field<std::int64_t>>);
static_assert(
    std::same_as<decltype(iris::catalog::name),
                 const iris::Field<std::string, 1, iris::Presence::Maybe>>);
static_assert(
    std::same_as<decltype(iris::catalog::failed),
                 const iris::Field<std::string, 1, iris::Presence::Maybe>>);
static_assert(std::same_as<decltype(std::declval<const iris::Data &>().get(
                               iris::catalog::instances)),
                           std::int64_t>);
static_assert(std::same_as<decltype(std::declval<const iris::Data &>().get(
                               iris::catalog::failed)),
                           std::optional<iris::Array<std::string, 1>>>);

/// Return the strings of `array`
std::vector<std::string_view>
strings(const iris::Array<std::string, 1> &array) {
  return {array.begin(), array.end()};
}

/// Catalog conformance case `name` of Iris 0.1
iris::Data catalog_case(std::string_view name) {
  const std::filesystem::path dir =
      std::filesystem::path(IRIS_REPOSITORY) / "conformance/cases/0.1" / name;
  const iris::Spec spec = iris::Spec::load(dir / "spec.iris");
  const std::filesystem::path input = std::filesystem::exists(dir / "input.bin")
                                          ? dir / "input.bin"
                                          : dir / "input.txt";
  return spec.catalog(input);
}

void reads_catalogs_through_handles() {
  using namespace iris::catalog;
  const iris::Data smoke = catalog_case("smoke/catalog");
  check(smoke.get(instances) == 5, "smoke instances");
  const auto smoke_names = smoke.get(name);
  check(smoke_names &&
            strings(*smoke_names) ==
                std::vector<std::string_view>{"a", "c", "d", "e", "f"},
        "smoke names");
  const auto smoke_failed = smoke.get(failed);
  check(smoke_failed &&
            strings(*smoke_failed) ==
                std::vector<std::string_view>{
                    "positive", "a second line matching \"NAME {name}\"",
                    "no line matching \"X {x:int}\"",
                    "check on line 8 of the spec", ""},
        "smoke failures");

  const iris::Data named = catalog_case("params-instances/instances-7");
  check(named.get(instances) == 2, "instances-7 instances");
  const auto names = named.get(name);
  check(names && strings(*names) == std::vector<std::string_view>{"a", "b"},
        "instances-7 names");
  check(!named.get(failed), "instances-7 has no failures");
}

/// Check that `f` throws std::system_error whose message names `path`
template <class F>
void names_path(F f, const std::filesystem::path &path, std::string_view what,
                std::source_location where = std::source_location::current()) {
  try {
    (void)f();
  } catch (const std::system_error &error) {
    check(std::string_view(error.what()).contains(path.string()), what, where);
    return;
  }
  check(false, what, where);
}

void names_unreadable_files() {
  const iris::Spec spec = iris::Spec::parse("x: int\n");
  // A directory cannot be read as a file on any platform.
  for (const std::filesystem::path &path :
       {std::filesystem::path("no/such/input.txt"),
        std::filesystem::temp_directory_path()}) {
    names_path([&] { return spec.read(path); }, path, "read names the file");
    names_path([&] { return spec.try_read(path); }, path,
               "try_read names the file");
    names_path([&] { return spec.catalog(path); }, path,
               "catalog names the file");
    names_path([&] { return spec.try_catalog(path); }, path,
               "try_catalog names the file");
    names_path([&] { return iris::Spec::load(path); }, path,
               "load names the file");
    names_path([&] { return iris::Spec::try_load(path); }, path,
               "try_load names the file");
  }
}

void renders_dzn() {
  const iris::Spec spec =
      iris::Spec::parse("n: int x[2]: float var: word", "spec.iris");
  const iris::Data data = spec.read_text("3 0.5 20 \"q\"\n", "input.txt");
  check(data.dzn() == "n = 3;\nx = [0.5, 20.0];\n'var' = \"\\\"q\\\"\";\n",
        "dzn");
  check(iris::Data().dzn().empty(), "dzn without entries");
}

/**
 * Return the spelling of finite nonzero `f` from appendix B.3 by the
 * library's own conversions, which follow the algorithm only when rounding
 * to nearest
 */
std::string library_spelling(double f) {
  const double m = std::fabs(f);
  int precision = 1;
  double power = 10.0;
  while ((m < 1e17) && (m >= power)) {
    precision++;
    power *= 10.0;
  }
  std::array<char, 32> text{};
  for (;; precision++) {
    char *end = std::to_chars(text.data(), text.data() + text.size(), f,
                              std::chars_format::general, precision)
                    .ptr;
    double back = 0.0;
    std::from_chars(text.data(), end, back);
    if ((back == f) || (precision == 17)) {
      std::string t(text.data(), end);
      if (t.find_first_of(".e") == std::string::npos)
        t += ".0";
      return t;
    }
  }
}

/// Return the shortest decimal that reads back as `f`
std::string shortest(double f) {
  std::array<char, 32> text{};
  return {text.data(),
          std::to_chars(text.data(), text.data() + text.size(), f).ptr};
}

void renders_floats_exactly() {
  // Powers of two and ten with their neighbours, integers near 1e17, and
  // random bit patterns, all normal as input floats are
  std::vector<double> values;
  const auto add = [&values](double f) {
    for (const double x : {f, std::nextafter(f, 0.0), std::nextafter(f, 2 * f)})
      if (std::isnormal(x))
        values.push_back(x);
  };
  for (int e = -1022; e <= 1023; e++)
    add(std::ldexp(1.0, e));
  for (int e = -307; e <= 308; e++)
    add(std::stod("1e" + std::to_string(e)));
  for (const double f : {9007199254740992.0, 99999999999999984.0, 1e17, 0.3})
    add(f);
  // SplitMix64, for the same bit patterns on every platform
  std::uint64_t state = 2026;
  for (int i = 0; i < 20000; i++) {
    std::uint64_t z = (state += 0x9e3779b97f4a7c15U);
    z = (z ^ (z >> 30U)) * 0xbf58476d1ce4e5b9U;
    z = (z ^ (z >> 27U)) * 0x94d049bb133111ebU;
    const auto f = std::bit_cast<double>(z ^ (z >> 31U));
    if (std::isnormal(f))
      values.push_back(f);
  }
  std::string input;
  for (const double f : values)
    input += shortest(f) + '\n';
  const std::string spec = "f[" + std::to_string(values.size()) + "]: float";
  const std::pmr::string dzn = iris::Spec::parse(spec).read_text(input).dzn();
  // The leaves between "f = [" and "];\n"
  std::string_view rest = std::string_view(dzn).substr(5);
  for (const double f : values) {
    const std::size_t end = rest.find_first_of(",]");
    if (rest.substr(0, end) != library_spelling(f)) {
      check(false, "float spelling of " + shortest(f) + ": " +
                       std::string(rest.substr(0, end)));
      return;
    }
    rest.remove_prefix(rest[end] == ',' ? end + 2 : end);
  }
  check(rest == "];\n", "all floats spelled");
}

/// Set the rounding mode for the lifetime of this object
class RoundingMode {
public:
  explicit RoundingMode(int mode) { std::fesetround(mode); }
  ~RoundingMode() { std::fesetround(FE_TONEAREST); }
  RoundingMode(const RoundingMode &) = delete;
  RoundingMode(RoundingMode &&) = delete;
  RoundingMode &operator=(const RoundingMode &) = delete;
  RoundingMode &operator=(RoundingMode &&) = delete;
};

void ignores_rounding_mode() {
  // Values whose conversions depend on the rounding mode: decimals, an
  // offset, integers beyond 2^53, and float spellings
  const std::string_view spec_text =
      "let f=0.1 g[6]: float h: float offset 1 n[2]: num";
  const std::string_view input =
      "0.3333333333333333 1e23 123456.789 2.2250738585072014e-308 "
      "1.7976931348623157e308 9007199254740993\n0.1\n0.5 9007199254740993\n";
  const std::string expected =
      "f = 0.1;\n"
      "g = [0.3333333333333333, 1e+23, 123456.789, 2.2250738585072014e-308, "
      "1.7976931348623157e+308, 9007199254740992.0];\n"
      "h = 1.1;\n"
      "n = [0.5, 9007199254740992.0];\n";
  const iris::Data nearest = iris::Spec::parse(spec_text).read_text(input);
  check(nearest.dzn() == std::string_view(expected),
        "dzn when rounding to nearest");
  const std::string json = iris::driver::encode_data(nearest);
  check(iris::driver::encode_float(0.1) == "0.1", "JSON float");
  for (const auto &[mode, name] :
       {std::pair{FE_DOWNWARD, "downward"}, std::pair{FE_UPWARD, "upward"},
        std::pair{FE_TOWARDZERO, "toward zero"}}) {
    const RoundingMode rounding(mode);
    const std::string when = std::string(" when rounding ") + name;
    check(nearest.dzn() == std::string_view(expected), "dzn" + when);
    check(iris::driver::encode_data(nearest) == json, "JSON" + when);
    // Reading leaves the caller's environment, flags included, as it was
    std::feclearexcept(FE_ALL_EXCEPT);
    const iris::Data read = iris::Spec::parse(spec_text).read_text(input);
    check(std::fegetround() == mode, "rounding mode restored" + when);
    check(std::fetestexcept(FE_ALL_EXCEPT) == 0, "no flags raised" + when);
    check(read.dzn() == std::string_view(expected), "dzn of data read" + when);
    check(iris::driver::encode_data(read) == json, "JSON of data read" + when);
    check(std::fegetround() == mode, "rounding mode kept" + when);
  }
}

void renders_deep_arrays() {
  // Deep arrays are valid, so rendering them must not exhaust the stack
  constexpr std::size_t depth = 30000;
  std::string spec = "x";
  for (std::size_t i = 0; i < depth; i++)
    spec += "[1]";
  spec += ": int";
  const iris::Data data = iris::Spec::parse(spec).read_text("1");
  std::string dzn;
  std::string json;
  // A thread of its own has less stack than the main thread
  std::thread([&] {
    dzn = data.dzn();
    json = iris::driver::encode_data(data);
  }).join();
  std::string expected = "% x: ";
  for (std::size_t i = 1; i < depth; i++)
    expected += "array[int] of tuple(";
  expected += "array[int] of int" + std::string(depth - 1, ')') + "\nx = ";
  for (std::size_t i = 1; i < depth; i++)
    expected += "[(";
  expected += "[1]";
  for (std::size_t i = 1; i < depth; i++)
    expected += ",)]";
  check(dzn == expected + ";\n", "dzn of a deep array");
  check(json ==
            R"({"iris":"0.1","entries":[{"name":"x","type":"int","depth":)" +
                std::to_string(depth) +
                ",\"value\":" + std::string(depth, '[') + "1" +
                std::string(depth, ']') + "}]}\n",
        "JSON of a deep array");
}

} // namespace

int main() {
  try {
    reads_entries();
    reads_floats();
    rejects_misuse();
    flattens_arrays();
    flattens_only_rectangular_arrays();
    flattens_empty_arrays();
    flattens_through_handles();
    narrows_single_values();
    narrows_arrays();
    indexes_flat_arrays();
    iterates_rows();
    indexes_empty_flat_arrays();
    rejects_bad_flat_indices();
    passes_params();
    sets_assignments();
    selects_instances();
    returns_errors();
    shows_diagnostics();
    catalogs_instances();
    reads_catalogs_through_handles();
    names_unreadable_files();
    renders_dzn();
    renders_floats_exactly();
    ignores_rounding_mode();
    renders_deep_arrays();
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
