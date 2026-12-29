#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <string_view>
#include <tuple>

/// The entries of a flow shop or job shop instance of Taillard's benchmarks.
/// Both layouts give the sizes, the seed and the bounds; the durations and
/// the machine order are those of one layout, absent in the other.
struct TaillardHandles {
  /// The layout: the arm `flow` or `job`
  iris::Field<iris::Record> shop;
  iris::Field<std::int64_t> jobs;
  iris::Field<std::int64_t> machines;
  iris::Field<std::int64_t> seed;
  iris::Field<std::int64_t> upper;
  iris::Field<std::int64_t> lower;
  iris::Field<std::int64_t, 0, iris::Presence::Maybe> machine_seed;
  iris::Field<iris::Matrix<std::int64_t>, 0, iris::Presence::Maybe>
      duration_by_machine;
  iris::Field<iris::Matrix<std::int64_t>, 0, iris::Presence::Maybe>
      duration_by_job;
  /// The machines of each job in order, numbered from 0
  iris::Field<iris::Matrix<std::int64_t>, 0, iris::Presence::Maybe> order;
};

/// Writes a reader of Taillard's flow shop and job shop files into `b`:
/// instances, each with a header line that names its layout, a line with its
/// sizes, seeds and bounds, and its durations, by machine in a flow shop and
/// by job in a job shop, which also gives each job's machine order. The
/// instances are keyed by their seed.
inline TaillardHandles taillard(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  // Static, so that the lambdas below need no capture of them; MSVC does not
  // capture them implicitly in a nested generic lambda.
  static constexpr std::string_view flow_shop =
      "number of jobs, number of machines, initial seed, upper bound and "
      "lower bound :";
  static constexpr std::string_view job_shop =
      "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, "
      "Lower bound";
  auto count =
      b.define_type("Count", [](auto r) { return r.read(range({.from = 1})); });
  return b.instances([&](auto &i) {
    auto [shop, layouts] = i.field("shop").choice([&](auto &c) {
      auto flow = c.line("flow", [&](auto &s) {
        s.pattern(pattern(flow_shop));
        auto jobs = s.capture("jobs", ty(count).scalar());
        auto machines = s.capture("machines", ty(count).scalar());
        auto seed = s.capture("seed", int_());
        auto upper = s.capture("upper", int_());
        auto lower = s.capture("lower", int_());
        s.line(pattern("{} {} {} {} {}", jobs, machines, seed, upper, lower));
        s.line(pattern("processing times :"));
        auto durations = matrix(machines, jobs, range({.from = 0})).strict();
        return s.field("duration_by_machine").read(durations);
      });
      auto job = c.line("job", [&](auto &s) {
        s.pattern(pattern(job_shop));
        auto jobs = s.capture("jobs", ty(count).scalar());
        auto machines = s.capture("machines", ty(count).scalar());
        auto seed = s.capture("seed", int_());
        auto machine_seed = s.capture("machine_seed", int_());
        auto upper = s.capture("upper", int_());
        auto lower = s.capture("lower", int_());
        s.line(pattern("{} {} {} {} {} {}", jobs, machines, seed, machine_seed,
                       upper, lower));
        s.line(pattern("Times"));
        auto durations = matrix(jobs, machines, range({.from = 0})).strict();
        auto duration_by_job = s.field("duration_by_job").read(durations);
        s.line(pattern("Machines"));
        auto machine = range({.from = 1, .to = machines}).subtract(1);
        auto order =
            s.field("order").read(matrix(jobs, machines, machine).strict());
        auto distinct_row = [](const auto &row) { return distinct(row); };
        s.check(over(order).named("row").all(distinct_row), "machine repeated");
        return std::tuple{jobs,  machines,        seed, machine_seed, upper,
                          lower, duration_by_job, order};
      });
      return std::tuple_cat(std::tuple{flow}, job);
    });
    auto [duration_by_machine, jobs, machines, seed, machine_seed, upper, lower,
          duration_by_job, order] = layouts;
    // Both arms read these fields, so each has one path, such as shop.seed,
    // and a value whichever arm matched.
    auto required_upper = i.required(upper);
    auto required_lower = i.required(lower);
    i.check(required_lower <= required_upper, "bounds reversed");
    auto required_seed = i.required(seed);
    i.key(required_seed);
    return TaillardHandles{.shop = shop,
                           .jobs = i.required(jobs),
                           .machines = i.required(machines),
                           .seed = required_seed,
                           .upper = required_upper,
                           .lower = required_lower,
                           .machine_seed = machine_seed,
                           .duration_by_machine = duration_by_machine,
                           .duration_by_job = duration_by_job,
                           .order = order};
  });
}
