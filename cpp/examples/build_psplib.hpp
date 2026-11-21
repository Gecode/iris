#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <tuple>

/// A PSPLIB reader for single-mode resource-constrained project scheduling:
/// each job's successors, duration and resource requests, and the capacity of
/// each resource. Jobs are numbered from 1; the first is the supersource and
/// the last the supersink.
struct Psplib {
  iris::Spec spec;
  iris::Field<std::int64_t> n_jobs;
  iris::Field<std::int64_t> horizon;
  iris::Field<std::int64_t> n_resources;
  iris::Field<std::int64_t, 2> successor;
  iris::Field<std::int64_t, 1> duration;
  iris::Field<std::int64_t, 2> request;
  iris::Field<std::int64_t, 1> capacity;
};

inline Psplib psplib() {
  using namespace iris::build;
  // A line of asterisks between the parts of a file
  const Pattern stars = pattern("*{}", rest_of_line);
  // A file holds one project, number 1
  const Part project_one = validate(Range{.from = 1, .to = 1});

  SpecBuilder b("psplib");
  b.line(stars);
  auto basedata = b.capture("basedata", word);
  b.line(pattern("file with basedata : {}", basedata));
  auto seed = b.capture("seed", int_);
  b.line(pattern("initial value random generator : {}", seed));
  b.line(stars);
  b.line(pattern("projects : {}", project_one));
  auto n_jobs = b.capture("n_jobs", Range{.from = 3});
  b.line(pattern("jobs (incl. supersource/sink ) : {}", n_jobs));
  auto horizon = b.capture("horizon", Range{.from = 0});
  b.line(pattern("horizon : {}", horizon));
  b.line("RESOURCES");
  auto n_renewable = b.capture("n_renewable", Range{.from = 0});
  b.line(pattern("- renewable : {} R", n_renewable));
  auto n_nonrenewable = b.capture("n_nonrenewable", Range{.from = 0});
  b.line(pattern("- nonrenewable : {} N", n_nonrenewable));
  auto n_doubly = b.capture("n_doubly", Range{.from = 0});
  b.line(pattern("- doubly constrained : {} D", n_doubly));
  b.line(stars);

  b.line("PROJECT INFORMATION:");
  b.line("pronr. #jobs rel.date duedate tardcost MPM-Time");
  auto n_project_jobs = b.capture("n_project_jobs", int_);
  auto release_date = b.capture("release_date", Range{.from = 0});
  auto due_date = b.capture("due_date", Range{.from = 0});
  auto tardiness_cost = b.capture("tardiness_cost", Range{.from = 0});
  auto mpm_time = b.capture("mpm_time", Range{.from = 0});
  b.line(pattern("{} {} {} {} {} {}", project_one, n_project_jobs, release_date,
                 due_date, tardiness_cost, mpm_time));
  b.check(n_project_jobs == n_jobs - 2,
          "#jobs must be the number of jobs without the supersource and the "
          "supersink");

  b.line(stars);
  b.line("PRECEDENCE RELATIONS:");
  b.line("jobnr. #modes #successors successors");
  auto [jobs, n_successors, successor] = b.repeat(n_jobs, [&](auto &job) {
    job.as_name("jobs");
    job.each_name("job");
    job.index(1);
    job.read(discard, Range{.from = 1, .to = 1}); // the number of modes
    auto successor_count =
        job.read("n_successors", Range{.from = 0, .to = n_jobs - 1});
    auto successors = job.read(
        "successor", Range{.from = 2, .to = n_jobs}.dim(successor_count));
    return std::tuple{job.record(), successor_count, successors};
  });
  b.check(distinct(jobs.get(successor)), "a job lists a successor twice");
  b.check(jobs.list()[n_jobs - 1].get(n_successors) == 0,
          "the supersink must have no successors");

  b.line(stars);
  b.line("REQUESTS/DURATIONS:");
  b.line(pattern("jobnr. mode duration {}", rest_of_line));
  b.line(pattern("-{}", rest_of_line));
  auto n_resources =
      b.let("n_resources", n_renewable + n_nonrenewable + n_doubly);
  auto [requests, duration, request] = b.repeat(n_jobs, [&](auto &job) {
    job.as_name("requests");
    job.index(1);
    job.read(discard, Range{.from = 1, .to = 1}); // the mode
    return std::tuple{job.record(), job.read("duration", Range{.from = 0}),
                      job.read("request", Range{.from = 0}.dim(n_resources))};
  });
  auto supersource = requests.list()[0];
  auto supersink = requests.list()[n_jobs - 1];
  b.check(supersource.get(duration) == 0 && supersink.get(duration) == 0,
          "the supersource and the supersink must have duration 0");
  b.check(sum(over(duration).named("d"), [](const auto &d) { return d; }) <=
              host::int_max,
          "the total duration is too large");

  b.line(stars);
  b.line("RESOURCEAVAILABILITIES:");
  b.line(pattern("{}", rest_of_line));
  auto capacity = b.read("capacity", Range{.from = 0}.dim(n_resources));
  b.line(stars);
  return {b.build(), n_jobs,   horizon, n_resources,
          successor, duration, request, capacity};
}
