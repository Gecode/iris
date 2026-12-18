#pragma once

#include <iris/iris.hpp>

#include <cstddef>
#include <string_view>
#include <vector>

namespace jobshop {

/**
 * The opening job shop reader of spec/1.0/README.md, whose number of jobs
 * Gecode bounds
 *
 * A line per job holds its number of steps and then a machine and a
 * duration per step; a job may have no steps.
 */
inline constexpr std::string_view reader_spec = R"(n: 1..Gecode.max_int
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
)";

/// Return the library `Gecode` with the limits of Gecode's integer
/// variables, which the reader spec names (docs/adr/0024)
inline iris::Library gecode_limits() {
  return iris::Library("Gecode")
      .constant("max_int", 2147483646)
      .constant("min_int", -2147483646);
}

/**
 * The instance data of a job shop, in the ints of a Gecode model
 *
 * It copies what it needs, so it does not keep the Data it was made from.
 */
class JobShop {
public:
  /// Initialize from `data`, read with reader_spec. Throws
  /// iris::NarrowingError for a number that does not fit an int.
  explicit JobShop(const iris::Data &data)
      : jobs_(iris::narrow<int>(data["n"].integer())),
        steps_(iris::narrow<int>(data.project("jobs.m").ints())),
        machines_(
            iris::narrow<int>(data.project("jobs.steps.machine").int_rows())),
        durations_(
            iris::narrow<int>(data.project("jobs.steps.duration").int_rows())),
        starts_(job_starts(steps_)) {}

  /// Return the number of jobs
  [[nodiscard]] int jobs() const { return jobs_; }
  /// Return the number of steps of job `job`
  [[nodiscard]] int steps(int job) const {
    return steps_[static_cast<std::size_t>(job)];
  }
  /// Return the machine of step `step` of job `job`
  [[nodiscard]] int machine(int job, int step) const {
    return machines_[position(job, step)];
  }
  /// Return the duration of step `step` of job `job`
  [[nodiscard]] int duration(int job, int step) const {
    return durations_[position(job, step)];
  }

private:
  /// Return where each job's steps start among all steps, given the
  /// number of steps of each job
  static std::vector<std::size_t> job_starts(const std::vector<int> &steps) {
    std::vector<std::size_t> starts;
    starts.reserve(steps.size());
    std::size_t start = 0;
    for (const int count : steps) {
      starts.push_back(start);
      start += static_cast<std::size_t>(count);
    }
    return starts;
  }
  /// Return the position of step `step` of job `job` among all steps
  [[nodiscard]] std::size_t position(int job, int step) const {
    return starts_[static_cast<std::size_t>(job)] +
           static_cast<std::size_t>(step);
  }

  int jobs_;
  std::vector<int> steps_;
  std::vector<int> machines_;
  std::vector<int> durations_;
  std::vector<std::size_t> starts_;
};

} // namespace jobshop
