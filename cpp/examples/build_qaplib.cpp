#include "build_qaplib.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <print>
#include <utility>

int main() {
  iris::build::SpecBuilder b;
  const QaplibHandles qap = qaplib(b);
  const iris::Spec spec = b.build();

  const iris::Data data =
      spec.read("formats/qaplib/cases/wrapped-rows/input.txt");
  std::println("size {}", data.get(qap.n));
  for (const auto &[label, matrix] :
       {std::pair{"A", data.get(qap.a)}, std::pair{"B", data.get(qap.b)}}) {
    std::println("{}:", label);
    for (const auto row : matrix)
      std::println("  {}", list(row));
  }

  try {
    (void)spec.read("formats/qaplib/cases/short-row/input.txt");
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the reader of a
  }
}
