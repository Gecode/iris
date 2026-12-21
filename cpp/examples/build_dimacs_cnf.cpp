#include "build_dimacs_cnf.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <format>
#include <print>

int main() {
  iris::build::SpecBuilder b;
  const DimacsCnfHandles cnf = dimacs_cnf(b);
  const iris::Spec spec = b.build();

  for (const char *example : {"three-variables", "clause-across-lines"}) {
    const iris::Data data = spec.read(
        std::format("formats/dimacs-cnf/cases/{}/input.txt", example));
    std::println("{}: {} variables", example, data.get(cnf.vars));
    for (const auto clause : data.get(cnf.clauses))
      std::println("  {}", list(clause));
  }

  try {
    (void)spec.read("formats/dimacs-cnf/cases/literal-out-of-range/input.txt");
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the reader of the clauses
  }
}
