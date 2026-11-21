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
#include <optional>
#include <ranges>
#include <string_view>
#include <vector>

namespace gecode_examples {

/**
 * Reader spec for job shop files
 *
 * Free text and `#` comments, then the numbers of jobs and machines, then
 * for each job a (machine, duration) pair per step, with 0-based machines.
 * This is the layout of the OR-Library and JSPLIB files. A file may contain
 * several instances, each optionally introduced by a line `instance NAME`,
 * as in OR-Library's `jobshop1.txt`.
 */
inline constexpr std::string_view instance_spec = R"(format jobshop

comment "#" "+++"
instances {
  sections skip other {
    "instance {name:word}" optional
    "{n_jobs:1..} {n_machines:1..}" last {
      check n_jobs <= (gecode.int_max - 2) / 2 / n_machines "there are too many jobs and machines"

      repeat n_jobs as jobs {
        each job
        repeat n_machines as steps {
          each step
          machine: 0..<n_machines
          duration: 0..
        }
      }
    }
  }

  check distinct(job.machine) "a job uses a machine twice; each job must use every machine once"
  check sum(j in jobs: sum(j.duration)) <= gecode.int_max "the total duration is too large"
}
)";

/**
 * The instance data of a job shop problem
 *
 * Gecode calls this class Spec, which here would clash with iris::Spec. It
 * keeps the data it was made from, because the flat arrays borrow it.
 */
class Problem {
public:
  /// Initialize from `data`, read with instance_spec, whose checks keep the
  /// sum of all durations within an int
  explicit Problem(const iris::Data &data)
      : data_(data), machine_(data.get(jobshop::machine).flat()),
        duration_(data.get(jobshop::duration).flat()),
        jobs_(iris::narrow<int>(data.get(jobshop::n_jobs))),
        machines_(iris::narrow<int>(data.get(jobshop::n_machines))),
        lower_(clower()), upper_(cupper()) {}

  /// Return number of jobs
  [[nodiscard]] int jobs() const { return jobs_; }
  /// Return number of machines
  [[nodiscard]] int machines() const { return machines_; }
  /// Return machine of step `j` in job `i`
  [[nodiscard]] int machine(int i, int j) const {
    return iris::narrow<int>(machine_[i][j]);
  }
  /// Return duration of step `j` in job `i`
  [[nodiscard]] int duration(int i, int j) const {
    return iris::narrow<int>(duration_[i][j]);
  }
  /// Return lower bound
  [[nodiscard]] int lower() const { return lower_; }
  /// Return upper bound
  [[nodiscard]] int upper() const { return upper_; }
  /// Return the name of the instance, if the file names it. Gecode returns
  /// the instance option instead, which is the file name for a file.
  [[nodiscard]] std::optional<std::string_view> name() const {
    return data_.get(jobshop::name);
  }

private:
  /// Compute lower bound
  [[nodiscard]] int clower() const {
    std::int64_t l = 0;
    std::vector<std::int64_t> mach(static_cast<std::size_t>(machines()), 0);
    for (const auto [job_machines, job_durations] :
         std::views::zip(machine_, duration_)) {
      std::int64_t job = 0;
      for (const auto [m, d] : std::views::zip(job_machines, job_durations)) {
        mach[static_cast<std::size_t>(m)] += d;
        job += d;
      }
      l = std::max(l, job);
    }
    for (const std::int64_t m : mach)
      l = std::max(l, m);
    return iris::narrow<int>(l);
  }
  /// Compute naive upper bound
  [[nodiscard]] int cupper() const {
    std::int64_t u = 0;
    for (const std::int64_t d : duration_.elements())
      u += d;
    return iris::narrow<int>(u);
  }

  iris::Data data_;
  iris::FlatArray<std::int64_t, 2> machine_;
  iris::FlatArray<std::int64_t, 2> duration_;
  int jobs_;
  int machines_;
  int lower_;
  int upper_;
};

} // namespace gecode_examples
