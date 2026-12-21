/* -*- mode: C++; c-basic-offset: 2; indent-tabs-mode: nil -*- */
/*
 *  Main authors:
 *     Christian Schulte <schulte@gecode.dev>
 *
 *  Copyright:
 *     Christian Schulte, 2019
 *
 *  This file is part of Gecode, the generic constraint
 *  development environment:
 *     http://www.gecode.dev
 *
 *  Permission is hereby granted, free of charge, to any person obtaining
 *  a copy of this software and associated documentation files (the
 *  "Software"), to deal in the Software without restriction, including
 *  without limitation the rights to use, copy, modify, merge, publish,
 *  distribute, sublicense, and/or sell copies of the Software, and to
 *  permit persons to whom the Software is furnished to do so, subject to
 *  the following conditions:
 *
 *  The above copyright notice and this permission notice shall be
 *  included in all copies or substantial portions of the Software.
 *
 *  THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
 *  EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
 *  MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 *  NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
 *  LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
 *  OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
 *  WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
 *
 */

// Reduced to its instance reading and ported to the Iris C++ API from
// examples/job-shop.cpp at Gecode commit
// 599f977b7855dba2a1a5f67db1892722372067d3.

#pragma once

#include "views/jobshop.hpp"

#include <iris/iris.hpp>

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <numeric>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace gecode_examples {

/**
 * Reader spec for job shop files: the format library's
 *
 * Free text and `#` comments, then the numbers of jobs and machines, then
 * for each job a (machine, duration) pair per step, with 0-based machines.
 * This is the layout of the OR-Library and JSPLIB files. A file may contain
 * several instances, each optionally introduced by a line `instance NAME`,
 * as in OR-Library's `jobshop1.txt`, and selected by that name.
 */
inline constexpr std::string_view instance_spec = R"(comment "#" "+++"
ignore blank lines
instances key name {
  sections until "{n_jobs:1..} {n_machines:1..}" skip other {
    optional name: "instance" word
  }
  jobs: [n_jobs] line {
    steps: [n_machines] {
      machine: 0..<n_machines
      duration: 0..
    }
    check distinct(steps.machine) "a job uses a machine twice"
  }
}
)";

/**
 * The instance data of a job shop problem
 *
 * Gecode calls this class Spec, which here would clash with iris::Spec. It
 * copies the machines and durations as the ints of Gecode's model, row
 * after row, and keeps the data that its name borrows.
 */
class Problem {
public:
  /// Initialize from `data`, read with instance_spec. Throws
  /// iris::NarrowingError for a number that does not fit an int, with its
  /// path, and for a bound that does not, without one.
  explicit Problem(const iris::Data &data)
      : data_(data), name_(data.get(jobshop::name)),
        jobs_(iris::narrow<int>(data, jobshop::n_jobs)),
        machines_(iris::narrow<int>(data, jobshop::n_machines)),
        machine_(iris::narrow<int>(data, jobshop::jobs_steps_machine)),
        duration_(iris::narrow<int>(data, jobshop::jobs_steps_duration)),
        lower_(clower()), upper_(cupper()) {}

  /// Return number of jobs
  [[nodiscard]] int jobs() const { return jobs_; }
  /// Return number of machines
  [[nodiscard]] int machines() const { return machines_; }
  /// Return machine of step `j` in job `i`
  [[nodiscard]] int machine(int i, int j) const { return machine_[step(i, j)]; }
  /// Return duration of step `j` in job `i`
  [[nodiscard]] int duration(int i, int j) const {
    return duration_[step(i, j)];
  }
  /// Return lower bound
  [[nodiscard]] int lower() const { return lower_; }
  /// Return upper bound
  [[nodiscard]] int upper() const { return upper_; }
  /// Return the name of the instance, if the file names it. Gecode returns
  /// the instance option instead, which is the file name for a file.
  [[nodiscard]] std::optional<std::string_view> name() const { return name_; }

private:
  /// Return the position of step `j` of job `i` among all steps. Throws
  /// std::out_of_range for a step that does not exist.
  [[nodiscard]] std::size_t step(int i, int j) const {
    if (i < 0 || i >= jobs_ || j < 0 || j >= machines_)
      throw std::out_of_range("there is no step " + std::to_string(j) +
                              " of job " + std::to_string(i));
    return (static_cast<std::size_t>(i) * static_cast<std::size_t>(machines_)) +
           static_cast<std::size_t>(j);
  }
  /// Compute lower bound. The sums are of ints in 64 bits, which hold the
  /// sum of fewer than 2^32 of them.
  [[nodiscard]] int clower() const {
    std::int64_t l = 0;
    std::vector<std::int64_t> mach(static_cast<std::size_t>(machines()), 0);
    for (int i = 0; i < jobs(); i++) {
      std::int64_t job = 0;
      for (int j = 0; j < machines(); j++) {
        // The spec bounds each machine by the number of machines.
        mach[static_cast<std::size_t>(machine(i, j))] += duration(i, j);
        job += duration(i, j);
      }
      l = std::max(l, job);
    }
    for (const std::int64_t m : mach)
      l = std::max(l, m);
    return iris::narrow<int>(l);
  }
  /// Compute naive upper bound, the sum of all durations
  [[nodiscard]] int cupper() const {
    return iris::narrow<int>(
        std::accumulate(duration_.begin(), duration_.end(), std::int64_t{0}));
  }

  /// The data that name_ borrows
  iris::Data data_;
  std::optional<std::string_view> name_;
  int jobs_;
  int machines_;
  std::vector<int> machine_;
  std::vector<int> duration_;
  int lower_;
  int upper_;
};

} // namespace gecode_examples
