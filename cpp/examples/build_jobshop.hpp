#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <string>
#include <tuple>

/// The entries of a job shop that a scheduler needs
struct JobshopHandles {
  iris::Field<std::string, 0, iris::Presence::Maybe> name;
  iris::Field<std::int64_t> n_jobs;
  iris::Field<std::int64_t> n_machines;
  iris::Field<std::int64_t, 2> machine;
  iris::Field<std::int64_t, 2> duration;
};

/// Writes a reader of OR-Library and JSPLIB files into `b`: one instance or
/// more, each a line with the numbers of jobs and machines, then one line per
/// job of machine and duration pairs. An OR-Library instance is named by its
/// `instance` line.
inline JobshopHandles jobshop(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  b.comment({"#", "+++"});
  b.ignore_blank_lines();
  return b.instances([](auto &i) {
    auto n_jobs = i.capture("n_jobs", range({.from = 1}));
    auto n_machines = i.capture("n_machines", range({.from = 1}));
    auto header =
        i.sections(until(pattern("{} {}", n_jobs, n_machines))).skip_other();
    auto name = header.arms([](auto &a) {
      return a.arm("name", {"instance"}).optional().read(word());
    });
    const auto read_step = [&](auto &s) {
      auto machine =
          s.field("machine").read(range({.from = 0, .below = n_machines}));
      auto duration = s.field("duration").read(range({.from = 0}));
      return std::tuple{machine, duration};
    };
    auto jobs = i.field("jobs").each(n_jobs).line().block([&](auto &job) {
      auto steps = job.field("steps").each(n_machines).block(read_step);
      auto [machine, duration] = std::get<1>(steps);
      job.check(distinct(machine), "a job uses a machine twice");
      return std::get<1>(steps);
    });
    auto [machine, duration] = std::get<1>(jobs);
    i.key(name);
    return JobshopHandles{.name = name,
                          .n_jobs = n_jobs,
                          .n_machines = n_machines,
                          .machine = machine,
                          .duration = duration};
  });
}
