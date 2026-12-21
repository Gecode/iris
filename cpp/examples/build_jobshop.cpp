#include "build_jobshop.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <format>
#include <print>
#include <string>

int main() {
  iris::build::SpecBuilder b;
  const JobshopHandles shop = jobshop(b);
  const iris::Spec spec = b.build();

  // An OR-Library file names its instances, and a JSPLIB file holds one.
  for (const auto &[example, selector] :
       {std::pair{"or-library", iris::Selector::key("handmade-or")},
        std::pair{"jsplib", iris::Selector::index(0)}}) {
    const std::string path =
        std::format("formats/jobshop/cases/{}/input.txt", example);
    const iris::Data data = spec.read(path, selector);
    std::println("{}: {} jobs on {} machines",
                 data.get(shop.name).value_or("(no name)"),
                 data.get(shop.n_jobs), data.get(shop.n_machines));
    const auto durations = data.get(shop.duration);
    for (std::size_t job = 0; const auto machines : data.get(shop.machine)) {
      std::string steps;
      for (std::size_t step = 0; step < machines.size(); ++step)
        steps += std::format(" ({}, {})", machines[step], durations[job][step]);
      std::println("  job {}:{}", job++, steps);
    }
  }

  try {
    (void)spec.read("formats/jobshop/cases/duplicate-machine/input.txt",
                    iris::Selector::key("handmade-invalid"));
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the distinct check in jobshop()
  }
}
