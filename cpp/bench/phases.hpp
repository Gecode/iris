#pragma once

#include <cstddef>
#include <functional>
#include <span>

namespace iris::bench {

/// The allocations of one operation
struct Allocations {
  std::size_t count = 0;
  std::size_t bytes = 0;
  /// The most bytes in use at once
  std::size_t peak = 0;
  /// The bytes in use after it, which its result owns
  std::size_t retained = 0;
};

/// Run an operation and return its allocations
using Count = Allocations (*)(const std::function<void()> &operation);

/**
 * Run the program with the arguments `SPEC INPUT OPERATION PHASE MODE`
 *
 * MODE is `print`, `once`, `count` or the number of samples. The programs of
 * the other languages take the same arguments and write the same report.
 * `count` is null in the program that measures time.
 */
int run(std::span<char *> args, Count count);

} // namespace iris::bench
