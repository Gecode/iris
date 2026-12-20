#include <iris/build.hpp>

#include <cstdint>
#include <exception>
#include <iostream>
#include <tuple>
#include <utility>

namespace {

using namespace iris::build;

struct Handles {
  Field<std::int64_t> n;
  Field<Record, 1> jobs;
  Field<std::int64_t, 1> jobs_m;
  Field<Record, 2> jobs_steps;
  Field<std::int64_t, 2> jobs_steps_machine;
  Field<std::int64_t, 2> jobs_steps_duration;
};

std::pair<SpecBuilder, Handles> builder() {
  SpecBuilder b;
  auto n = b.field("n").read(range({.from = 1}));
  auto t3 = b.field("jobs").each(n).line().block([&](auto &s1) {
    auto m = s1.field("m").read(range({.from = 0}));
    auto t1 = s1.field("steps").each(m).block([&](auto &s2) {
      auto machine = s2.field("machine").read(range({.from = 0, .below = m}));
      auto duration = s2.field("duration").read(range({.from = 0}));
      return std::tuple(machine, duration);
    });
    auto [steps, t2] = t1;
    auto [machine, duration] = t2;
    s1.check(distinct(machine), "machine used twice");
    return std::tuple(m, steps, machine, duration);
  });
  auto [jobs, t4] = t3;
  auto [m, steps, machine, duration] = t4;
  Handles handles{
      .n = n,
      .jobs = jobs,
      .jobs_m = m,
      .jobs_steps = steps,
      .jobs_steps_machine = machine,
      .jobs_steps_duration = duration,
  };
  return {std::move(b), handles};
}

} // namespace

int main() {
  try {
    std::cout << builder().first.source();
  } catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
  }
  return 0;
}
