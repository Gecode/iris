#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <format>
#include <string>
#include <string_view>
#include <tuple>

/// The entries of a project scheduling instance that a scheduler needs
struct PsplibHandles {
  iris::Field<std::string> basedata;
  iris::Field<std::int64_t> jobs;
  iris::Field<std::int64_t> horizon;
  iris::Field<std::int64_t> renewable;
  iris::Field<std::int64_t> nonrenewable;
  /// The jobs that follow each job, numbered from 1
  iris::Field<std::int64_t, 2> successors;
  iris::Field<std::int64_t, 1> duration;
  /// What each job requests of each resource
  iris::Field<std::int64_t, 2> demand;
  iris::Field<std::int64_t, 1> capacity;
};

/// Writes `_: [count as i] { expect "R", k: int, check k == i + 1 "wrong R" }`
/// into `scope`: the labels R 1, R 2 and so on of one kind of resource
inline void psplib_labels(const auto &scope,
                          const iris::Field<std::int64_t> &count,
                          std::string_view letter) {
  using namespace iris::build;
  auto [labels, i] = scope.discard().each_as(count);
  labels.block([&](auto &label) {
    label.expect(letter);
    auto k = label.field("k").read(int_());
    label.check(k == i + 1, std::format("wrong {}", letter));
  });
}

/// Writes the job number that starts the line of job `i`, `i + 1`, and its
/// single mode into `job`
inline void psplib_job_number(const auto &job, const iris::build::Index &i) {
  using namespace iris::build;
  auto id = job.field("id").read(int_());
  job.check(id == i + 1, "wrong job number");
  job.discard().read(range({.from = 1, .to = 1}));
}

/// Writes a reader of single-mode resource-constrained project scheduling
/// instances from PSPLIB into `b`: a header with the numbers of jobs and
/// resources, the successors of each job, the duration and resource requests
/// of each job, and the capacity of each resource. Job 1 and the last job are
/// the source and the sink of the project.
inline PsplibHandles psplib(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  auto count =
      b.define_type("Count", [](auto r) { return r.read(range({.from = 0})); });
  // A count that a pattern of the header captures
  const auto number = [&](std::string_view name) {
    return b.capture(name, ty(count).scalar());
  };
  const auto single = discard_capture(range({.from = 1, .to = 1}));
  b.line_of("*");
  auto basedata = b.capture("basedata", word());
  b.line(pattern("file with basedata : {}", basedata));
  auto seed = b.capture("seed", int_());
  b.line(pattern("initial value random generator : {}", seed));
  b.line_of("*");
  b.line(pattern("projects : {}", single));
  auto jobs = number("jobs");
  b.line(pattern("jobs (incl. supersource/sink ) : {}", jobs));
  b.check(jobs >= 3, "project needs a job");
  auto horizon = number("horizon");
  b.line(pattern("horizon : {}", horizon));
  b.line(pattern("RESOURCES"));
  auto renewable = number("renewable");
  b.line(pattern("- renewable : {} R", renewable));
  auto nonrenewable = number("nonrenewable");
  b.line(pattern("- nonrenewable : {} N", nonrenewable));
  auto doubly = number("doubly");
  b.line(pattern("- doubly constrained : {} D", doubly));
  auto resources = b.let("resources", renewable + nonrenewable + doubly);
  b.line_of("*");
  b.line(pattern("PROJECT INFORMATION:"));
  b.line(pattern("pronr. #jobs rel.date duedate tardcost MPM-Time"));
  auto actual = number("actual");
  auto release = number("release");
  auto due = number("due");
  auto cost = number("cost");
  auto mpm = number("mpm");
  b.line(pattern("{} {} {} {} {} {}", single, actual, release, due, cost, mpm));
  b.check(actual == jobs - 2, "wrong job count");
  b.line_of("*");
  b.line(pattern("PRECEDENCE RELATIONS:"));
  b.line(pattern("jobnr. #modes #successors successors"));
  auto [precedence_jobs, i] = b.field("precedence").each_as(jobs);
  auto [precedence, successors] = precedence_jobs.line().block([&](auto &job) {
    psplib_job_number(job, i);
    const Range successor_count = {.from = 0, .below = jobs};
    auto successor = range({.from = 2, .to = jobs});
    auto next = job.field("successors").count(successor_count).read(successor);
    job.check(distinct(next), "duplicate successor");
    return next;
  });
  b.check(size(get(at(precedence, jobs - 1), successors)) == 0,
          "sink has successors");
  b.line_of("*");
  auto resource_labels = b.define_type("ResourceLabels", [&](auto r) {
    return r.block([&](auto &t) {
      psplib_labels(t, renewable, "R");
      psplib_labels(t, nonrenewable, "N");
      psplib_labels(t, doubly, "D");
    });
  });
  b.line(pattern("REQUESTS/DURATIONS:"));
  b.line_block([&](auto &l) {
    l.expect("jobnr.");
    l.expect("mode");
    l.expect("duration");
    l.discard().read(ty(resource_labels));
  });
  b.line_of("-");
  auto [request_jobs, j] = b.field("requests").each_as(jobs);
  auto [requests, request] = request_jobs.line().block([&](auto &job) {
    psplib_job_number(job, j);
    auto duration = job.field("duration").read(ty(count));
    auto demand = job.field("demand").each(resources).read(ty(count));
    return std::tuple{duration, demand};
  });
  auto [duration, demand] = request;
  b.check(get(at(requests, 0), duration) == 0 &&
              get(at(requests, jobs - 1), duration) == 0,
          "nonzero endpoint");
  b.line_of("*");
  b.line(pattern("RESOURCEAVAILABILITIES:"));
  b.discard().line().read(ty(resource_labels));
  auto capacity = b.field("capacity").line().each(resources).read(ty(count));
  b.line_of("*");
  return {.basedata = basedata,
          .jobs = jobs,
          .horizon = horizon,
          .renewable = renewable,
          .nonrenewable = nonrenewable,
          .successors = successors,
          .duration = duration,
          .demand = demand,
          .capacity = capacity};
}
