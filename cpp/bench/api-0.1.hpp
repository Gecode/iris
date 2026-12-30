#pragma once

// The phases in terms of the saved library, which reads Iris 0.1. Only
// scripts/reader-benchmark.py compiles it, against an export of that library.

#include <iris/handle.hpp>
#include <iris/iris.hpp>

// The saved library renders JSON only in its conformance driver, whose writer
// the script uses to check the outputs and does not measure.
#include <json.hpp>

#include <cstddef>
#include <cstdint>
#include <expected>
#include <numeric>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>

namespace iris::bench {

struct Operation {
  enum class Kind { Dimacs, Jobs, Catalog, Select };
  Kind kind = Kind::Dimacs;
  std::size_t index = 0;
};

inline Operation parse_operation(std::string_view text) {
  using enum Operation::Kind;
  constexpr std::string_view select = "select:";
  if (text == "dimacs")
    return {.kind = Dimacs};
  if (text == "jobs")
    return {.kind = Jobs};
  if (text == "catalog")
    return {.kind = Catalog};
  if (text.starts_with(select))
    return {.kind = Select,
            .index = std::stoull(std::string(text.substr(select.size())))};
  throw std::invalid_argument("unknown operation " + std::string(text));
}

using Prepared = Spec;

struct Output {
  Operation operation;
  Data data;
};

inline Prepared prepare(std::string_view source) {
  return Spec::parse(source, "spec");
}

inline std::expected<Output, std::string>
read(const Prepared &spec, std::string_view input, Operation operation) {
  Params params;
  // Iris 0.1 counts instances from 1.
  if (operation.kind == Operation::Kind::Select)
    params.set("instance", std::to_string(operation.index + 1));
  auto data = (operation.kind == Operation::Kind::Catalog)
                  ? spec.try_catalog_text(input, "input", params)
                  : spec.try_read_text(input, "input", params);
  if (!data)
    return std::unexpected(driver::encode_error(data.error()));
  return Output{operation, *std::move(data)};
}

inline std::int64_t sum(std::span<const std::int64_t> values) {
  return std::accumulate(values.begin(), values.end(), std::int64_t{0});
}

inline std::int64_t sum(std::string_view text) {
  return std::accumulate(text.begin(), text.end(), std::int64_t{0},
                         [](std::int64_t total, char byte) {
                           return total + static_cast<unsigned char>(byte);
                         });
}

inline std::int64_t rows(const Data &data,
                         const Field<std::int64_t, 2> &handle) {
  std::int64_t total = 0;
  for (const auto &row : data.get(handle))
    total += sum(row);
  return total;
}

inline std::int64_t columns(const Output &output) {
  static constexpr Field<std::int64_t> vars{"vars"};
  static constexpr Field<std::int64_t, 2> clause{"clause"};
  static constexpr Field<std::int64_t, 1> count{"count"};
  static constexpr Field<std::int64_t, 2> machine{"machine"};
  static constexpr Field<std::int64_t, 2> duration{"duration"};
  static constexpr Field<std::string, 1> names{"name"};
  static constexpr Field<std::string> name{"name"};
  static constexpr Field<std::int64_t, 1> values{"values"};
  const Data &data = output.data;
  using enum Operation::Kind;
  std::int64_t total = 0;
  switch (output.operation.kind) {
  case Dimacs:
    return data.get(vars) + rows(data, clause);
  case Jobs:
    return sum(data.get(count)) + rows(data, machine) + rows(data, duration);
  case Select:
    return sum(data.get(name)) + sum(data.get(values));
  case Catalog:
    for (const std::string_view text : data.get(names))
      total += sum(text);
    return total;
  }
  std::unreachable();
}

/// The handles of Iris 0.1 lead to spans, as columns() uses them
inline std::int64_t handles(const Output &output) { return columns(output); }

inline std::string json(const Output &output) {
  return driver::encode_data(output.data);
}

inline std::string dzn(const Output &output) {
  return std::string(output.data.dzn());
}

} // namespace iris::bench
