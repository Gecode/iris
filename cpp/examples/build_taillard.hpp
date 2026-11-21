#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <string_view>
#include <tuple>

/// A reader for Taillard's flow shop and job shop instances. A file holds
/// several instances, each named by its (time) seed; the label line before
/// the counts tells the two kinds apart. A flow shop instance has no machine
/// orders.
struct Taillard {
  iris::Spec spec;
  iris::Field<std::int64_t, 0, iris::Presence::Maybe> name;
  iris::Field<std::int64_t, 0, iris::Presence::Maybe> n_jobs;
  iris::Field<std::int64_t, 0, iris::Presence::Maybe> n_machines;
  iris::Field<std::int64_t, 0, iris::Presence::Maybe> upper_bound;
  iris::Field<std::int64_t, 0, iris::Presence::Maybe> lower_bound;
  iris::Field<std::int64_t, 2, iris::Presence::Maybe> duration;
  iris::Field<std::int64_t, 2, iris::Presence::Maybe> machine;
};

/// The label line before the counts of a flow shop instance
inline constexpr std::string_view taillard_flow_shop =
    "number of jobs, number of machines, initial seed, upper bound and lower "
    "bound :";

/// The label line before the counts of a job shop instance
inline constexpr std::string_view taillard_job_shop =
    "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower "
    "bound";

inline Taillard taillard() {
  using namespace iris::build;
  using OptionalInt = iris::Field<std::int64_t, 0, iris::Presence::Maybe>;
  using OptionalMatrix = iris::Field<std::int64_t, 2, iris::Presence::Maybe>;

  SpecBuilder b("taillard");
  // Both kinds of instance define these entries, each in its own arm.
  auto name = b.forward<OptionalInt>("name");
  auto n_jobs = b.forward<OptionalInt>("n_jobs");
  auto n_machines = b.forward<OptionalInt>("n_machines");
  auto upper_bound = b.forward<OptionalInt>("upper_bound");
  auto lower_bound = b.forward<OptionalInt>("lower_bound");
  auto duration = b.forward<OptionalMatrix>("duration");
  const Part jobs_count = bind(n_jobs, Range{.from = 1});
  const Part machines_count = bind(n_machines, Range{.from = 1});
  const Part upper = bind(upper_bound, int_);
  const Part lower = bind(lower_bound, int_);
  auto machine = b.instances([&](auto &i) {
    auto machines = i.sections([&](auto &s) {
      s.optional_arm(
          Pattern().text(taillard_flow_shop), {.last = true}, [&](auto &a) {
            auto seed = a.capture("seed", int_);
            a.line(pattern("{} {} {} {} {}", jobs_count, machines_count, seed,
                           upper, lower));
            a.set(name, seed);
            a.line("processing times :");
            // One row per machine, one column per job
            a.read(duration, Range{.from = 0}.dim(n_machines).dim(n_jobs));
          });
      return s.optional_arm(
          Pattern().text(taillard_job_shop), {.last = true}, [&](auto &a) {
            auto time_seed = a.capture("time_seed", int_);
            auto machine_seed = a.capture("machine_seed", int_);
            a.line(pattern("{} {} {} {} {} {}", jobs_count, machines_count,
                           time_seed, machine_seed, upper, lower));
            a.set(name, time_seed);
            a.line("Times");
            a.read(duration, Range{.from = 0}.dim(n_jobs).dim(n_machines));
            a.line("Machines");
            auto [jobs, orders] = a.repeat(n_jobs, [&](auto &job) {
              job.as_name("jobs");
              job.each_name("job");
              auto machine_order =
                  Range{.from = 1, .to = n_machines}.dim(n_machines).offset(-1);
              return std::tuple{job.record(),
                                job.read("machine", machine_order)};
            });
            a.check(distinct(jobs.get(orders)),
                    "a job uses a machine twice; each job must use every "
                    "machine once");
            return orders;
          });
    });

    i.check(lower_bound <= upper_bound,
            "the lower bound exceeds the upper bound");
    i.check(sum(duration) <= host::int_max, "the total duration is too large");
    return machines;
  });
  return {b.build(),   name,        n_jobs,   n_machines,
          upper_bound, lower_bound, duration, machine};
}
