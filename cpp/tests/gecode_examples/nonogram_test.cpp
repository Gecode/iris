// The nonogram port reads every case of formats/nonogram as the conformance
// suite expects, and its specification agrees with the data.

#include "cases.hpp"
#include "gecode.hpp"
#include "nonogram.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <cstdint>
#include <filesystem>
#include <initializer_list>
#include <iostream>
#include <string_view>

namespace {

using cases::check;

/// Return the specification of `data` through untyped access, as Gecode's
/// specification() builds it
Gecode::IntArgs untyped_specification(const iris::Data &data) {
  Gecode::IntArgs s;
  s << iris::narrow<int>(data.integer("width"))
    << iris::narrow<int>(data.integer("height"));
  for (const std::string_view name : {"col", "row"}) {
    for (std::size_t k = 0; k < data.size(name); k++) {
      Gecode::IntArgs clues;
      for (const std::int64_t c : data.ints(name, {k}))
        if (c > 0)
          clues << iris::narrow<int>(c);
      s << clues.size() << clues;
    }
  }
  return s;
}

void test() {
  cases::check_spec_copy(gecode_examples::instance_spec, "nonogram");
  // The lines of clues 1,1 1,1 1 1,1 1,1, each as its number of clues and
  // the clues
  const Gecode::IntArgs x_lines = Gecode::IntArgs()
                                  << 2 << 1 << 1 << 2 << 1 << 1 << 1 << 1 << 2
                                  << 1 << 1 << 2 << 1 << 1;
  cases::CaseTable<Gecode::IntArgs> specifications{
      // Width and height 5, then the columns and the rows, which are the same
      {"five-by-five", Gecode::IntArgs() << 5 << 5 << x_lines << x_lines},
  };
  int read = 0;
  int rejected = 0;
  for (const std::filesystem::path &dir : cases::case_dirs("nonogram")) {
    const auto result = cases::read_case(gecode_examples::instance_spec, dir);
    cases::check_result(result, dir);
    const Gecode::IntArgs *expected =
        specifications.find(dir.filename().string());
    if (!result) {
      check(expected == nullptr, "a case with a specification reads");
      rejected++;
      continue;
    }
    read++;
    const Gecode::IntArgs s = gecode_examples::specification(*result);
    check(s == untyped_specification(*result), "specification");
    if (expected != nullptr)
      check(s == *expected, "specification by hand");
  }
  specifications.check_all_seen();
  std::cout << "nonogram: " << read << " cases read, " << rejected
            << " rejected\n";
}

} // namespace

int main() { return cases::run(test); }
