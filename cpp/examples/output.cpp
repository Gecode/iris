// Export a result as dzn for MiniZinc.

#include <iris/iris.hpp>

#include <print>
#include <string>

int main() {
  const std::string example =
      "conformance/cases/1.0/spec-examples/formats--format-cnf";
  const iris::Spec spec = iris::Spec::load(example + "/spec.iris");
  const iris::Data data = spec.read(example + "/input.bin");

  std::print("{}", data.dzn());
}
