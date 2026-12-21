// Prepare a reader spec, read an input and reach its values.

#include "print.hpp"

#include <iris/iris.hpp>

#include <print>

int main() {
  const iris::Spec spec = iris::Spec::parse(R"(n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
)",
                                            "jobshop.iris");
  const iris::Data data = spec.read_text("2\n2 0 4 1 3\n0\n", "jobs.txt");

  std::println("{}", data["n"].integer());
  std::println("{}", data["jobs"][0]["steps"][1]["duration"].integer());
  const iris::Value last = data["jobs"][data["jobs"].size() - 1];
  std::println("m {}, {} steps", last["m"].integer(), last["steps"].size());
  std::println("{}", list(data.project("jobs.steps.duration").int_rows()));
}
