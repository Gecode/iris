#include "build_psplib.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <format>
#include <print>

int main() {
  iris::build::SpecBuilder b;
  const PsplibHandles project = psplib(b);
  const iris::Spec spec = b.build();

  for (const char *example : {"four-jobs", "nonrenewable"}) {
    const iris::Data data =
        spec.read(std::format("formats/psplib/cases/{}/input.txt", example));
    std::println("{}: {} jobs, horizon {}", data.get(project.basedata),
                 data.get(project.jobs), data.get(project.horizon));
    std::println("  {} renewable, {} nonrenewable, capacities {}",
                 data.get(project.renewable), data.get(project.nonrenewable),
                 list(data.get(project.capacity)));
    const auto demands = data.get(project.demand);
    const auto successors = data.get(project.successors);
    for (std::size_t job = 0;
         const auto duration : data.get(project.duration)) {
      std::println("  job {}: duration {}, requests {}, successors {}", job + 1,
                   duration, list(demands[job]), list(successors[job]));
      ++job;
    }
  }

  try {
    (void)spec.read("formats/psplib/cases/unknown-successor/input.txt");
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the field of the successors
  }
}
