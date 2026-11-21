#include "build_psplib.hpp"

#include <iris/iris.hpp>

#include <cstddef>
#include <cstdint>
#include <print>
#include <span>
#include <string>

namespace {

/// `row` as `[1, 2, 3]`
std::string list(std::span<const std::int64_t> row) {
  std::string text = "[";
  for (std::size_t i = 0; i < row.size(); ++i)
    text += (i == 0 ? "" : ", ") + std::to_string(row[i]);
  return text + "]";
}

} // namespace

int main() {
  const Psplib project = psplib();
  const iris::Data data =
      project.spec.read("formats/psplib/cases/four-jobs/input.txt");
  std::println("{} jobs, horizon {}", data.get(project.n_jobs),
               data.get(project.horizon));
  std::println("{} resources with capacities {}", data.get(project.n_resources),
               list(data.get(project.capacity)));
  const auto successors = data.get(project.successor);
  const std::span<const std::int64_t> duration = data.get(project.duration);
  const auto requests = data.get(project.request);
  for (std::size_t job = 0; job < successors.size(); ++job) {
    std::println("job {}: duration {}, requests {}, successors {}", job + 1,
                 duration[job], list(requests[job]), list(successors[job]));
  }
}
