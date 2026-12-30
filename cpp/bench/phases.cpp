#include "phases.hpp"

#ifdef IRIS_BENCH_0_1
#include "api-0.1.hpp"
#else
#include "api.hpp"
#endif

#include <algorithm>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <exception>
#include <format>
#include <fstream>
#include <functional>
#include <iostream>
#include <iterator>
#include <optional>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <variant>
#include <vector>

#if __has_include(<time.h>)
#include <time.h> // NOLINT(modernize-deprecated-headers): clock_gettime
#endif

namespace iris::bench {
namespace {

using Clock = std::chrono::steady_clock;
using Nanoseconds = std::chrono::nanoseconds;

/// What a phase produces: a prepared spec, a result, a sum or a document.
/// Its destruction is outside every timed region.
using Produced = std::variant<Prepared, Output, std::int64_t, std::string>;

std::string load(const std::string &path) {
  std::ifstream file(path, std::ios::binary);
  if (!file)
    throw std::runtime_error("cannot read " + path);
  return {std::istreambuf_iterator<char>(file), {}};
}

/// Return the CPU time of this thread, in user and system mode, if the system
/// tells it
std::optional<std::int64_t> cpu_nanoseconds() {
#ifdef CLOCK_THREAD_CPUTIME_ID
  timespec time{};
  if (clock_gettime(CLOCK_THREAD_CPUTIME_ID, &time) != 0)
    return std::nullopt;
  return (std::int64_t{time.tv_sec} * 1'000'000'000) + time.tv_nsec;
#else
  return std::nullopt;
#endif
}

std::string list(const std::vector<double> &values) {
  std::string text;
  for (const double value : values)
    text += std::format("{}{:.1f}", text.empty() ? "" : ",", value);
  return "[" + text + "]";
}

/// Time `samples` samples of one or more operations each
void measure(std::string_view phase, std::size_t samples,
             const std::function<Produced()> &operation) {
  // A sample repeats a short operation until it takes this long.
  constexpr Nanoseconds least = std::chrono::milliseconds(20);
  const auto first = Clock::now();
  static_cast<void>(operation());
  const auto once = std::max(Nanoseconds(1), Nanoseconds(Clock::now() - first));
  const auto iterations = static_cast<std::size_t>(std::clamp<std::int64_t>(
      (least.count() + once.count() - 1) / once.count(), 1, 1000));
  std::vector<double> wall;
  std::vector<double> cpu;
  std::vector<Produced> kept;
  kept.reserve(iterations);
  for (std::size_t sample = 0; sample < samples; sample++) {
    const auto cpu_start = cpu_nanoseconds();
    const auto start = Clock::now();
    for (std::size_t i = 0; i < iterations; i++)
      kept.push_back(operation());
    const Nanoseconds elapsed = Clock::now() - start;
    const auto cpu_end = cpu_nanoseconds();
    const auto count = static_cast<double>(iterations);
    wall.push_back(static_cast<double>(elapsed.count()) / count);
    if (cpu_start && cpu_end)
      cpu.push_back(static_cast<double>(*cpu_end - *cpu_start) / count);
    kept.clear();
  }
  std::cout << std::format("{{\"phase\":\"{}\",\"iterations\":{},"
                           "\"wall_ns\":{},\"cpu_ns\":{}}}\n",
                           phase, iterations, list(wall), list(cpu));
}

void print(const Produced &produced) {
  if (const auto *document = std::get_if<std::string>(&produced))
    std::cout << *document;
  else if (const auto *output = std::get_if<Output>(&produced))
    std::cout << columns(*output) << '\n';
  else if (const auto *sum = std::get_if<std::int64_t>(&produced))
    std::cout << *sum << '\n';
  else
    std::cout << "prepared\n";
}

void run_phase(std::string_view phase, std::string_view mode, Count count,
               const std::function<Produced()> &operation) {
  if (mode == "print") {
    print(operation());
  } else if (mode == "once") {
    static_cast<void>(operation());
    std::cout << std::format("{{\"phase\":\"{}\"}}\n", phase);
  } else if (mode == "count") {
    if (count == nullptr)
      throw std::invalid_argument("this program does not count allocations");
    // Once before, so that memory kept for the process is not counted
    static_cast<void>(operation());
    std::optional<Produced> kept;
    const Allocations made = count([&] { kept.emplace(operation()); });
    std::cout << std::format(
        "{{\"phase\":\"{}\",\"allocations\":{{\"count\":{},\"bytes\":{},"
        "\"peak_bytes\":{},\"retained_bytes\":{}}}}}\n",
        phase, made.count, made.bytes, made.peak, made.retained);
  } else {
    measure(phase, std::stoul(std::string(mode)), operation);
  }
}

void run_program(std::span<char *> args, Count count) {
  const std::string source = load(args[1]);
  const std::string input = load(args[2]);
  const Operation operation = parse_operation(args[3]);
  const std::string_view phase = args[4];
  const std::string_view mode = args[5];
  if (phase == "idle") {
    std::cout << "{\"phase\":\"idle\"}\n";
    return;
  }
  if (phase == "prepare") {
    run_phase(phase, mode, count,
              [&]() -> Produced { return prepare(source); });
    return;
  }
  const Prepared spec = prepare(source);
  if (phase == "read") {
    run_phase(phase, mode, count, [&]() -> Produced {
      return read(spec, input, operation).value();
    });
  } else if (phase == "error") {
    run_phase(phase, mode, count, [&]() -> Produced {
      return read(spec, input, operation).error();
    });
  } else {
    const Output output = read(spec, input, operation).value();
    if (phase == "column")
      run_phase(phase, mode, count,
                [&]() -> Produced { return columns(output); });
    else if (phase == "handles")
      run_phase(phase, mode, count,
                [&]() -> Produced { return handles(output); });
    else if (phase == "json")
      run_phase(phase, mode, count, [&]() -> Produced { return json(output); });
    else if (phase == "dzn")
      run_phase(phase, mode, count, [&]() -> Produced { return dzn(output); });
    else
      throw std::invalid_argument("unknown phase " + std::string(phase));
  }
}

} // namespace

int run(std::span<char *> args, Count count) {
  if (args.size() != 6) {
    std::cerr << "usage: SPEC INPUT OPERATION PHASE print|once|count|SAMPLES\n";
    return 2;
  }
  try {
    run_program(args, count);
    return 0;
  } catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
  }
}

} // namespace iris::bench
