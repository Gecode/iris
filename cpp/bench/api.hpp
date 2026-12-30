#pragma once

// The phases in terms of the live library, which reads Iris 1.0

#include <iris/handle.hpp>
#include <iris/iris.hpp>

#include <cstddef>
#include <cstdint>
#include <expected>
#include <numeric>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <variant>

namespace iris::bench {

/// What a program reads, with the workload whose columns it visits
struct Operation {
  enum class Kind { Dimacs, Jobs, Catalog, Select, ReadAll };
  Kind kind = Kind::Dimacs;
  /// The instance that Select reads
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
  if (text == "read_all")
    return {.kind = ReadAll};
  if (text.starts_with(select))
    return {.kind = Select,
            .index = std::stoull(std::string(text.substr(select.size())))};
  throw std::invalid_argument("unknown operation " + std::string(text));
}

using Prepared = Spec;

struct Output {
  Operation operation;
  std::variant<Data, Catalog, Instances> result;
};

inline Prepared prepare(std::string_view source) {
  return Spec::parse(source, "spec");
}

/// Return the result of the operation, or its error document
inline std::expected<Output, std::string>
read(const Prepared &spec, std::string_view input, Operation operation) {
  const auto finish = [&](auto result) -> std::expected<Output, std::string> {
    if (!result)
      return std::unexpected(result.error().canonical_json());
    return Output{operation, *std::move(result)};
  };
  using enum Operation::Kind;
  switch (operation.kind) {
  case Catalog:
    return finish(spec.try_catalog_text(input, "input"));
  case ReadAll:
    return finish(spec.try_read_all_text(input, "input"));
  case Select:
    return finish(
        spec.try_read_text(input, Selector::index(operation.index), "input"));
  case Dimacs:
  case Jobs:
    break;
  }
  return finish(spec.try_read_text(input, "input"));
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

inline std::int64_t rows(const Data &data, std::string_view path) {
  std::int64_t total = 0;
  const Projection projection = data.project(path);
  for (const std::span<const std::int64_t> row : projection.int_rows())
    total += sum(row);
  return total;
}

inline std::int64_t values(const Data &data,
                           const Field<std::int64_t, 2> &handle) {
  std::int64_t total = 0;
  for (const auto &row : data.get(handle))
    for (const std::int64_t value : row)
      total += value;
  return total;
}

inline std::int64_t instance(const Data &data) {
  static constexpr Field<std::string> name{"name"};
  static constexpr Field<std::int64_t, 1> values{"values"};
  return sum(data.get(name)) + sum(data.get(values).span().value());
}

inline std::int64_t counts(const Data &data) {
  static constexpr Field<std::int64_t, 1> count{"jobs.count"};
  std::int64_t total = 0;
  for (const std::int64_t value : data.get(count))
    total += value;
  return total;
}

inline std::int64_t variables(const Data &data) {
  static constexpr Field<std::int64_t> vars{"vars"};
  return data.get(vars);
}

/// Return the sum of every integer and byte of the result, with each integer
/// array borrowed as a span
inline std::int64_t columns(const Output &output) {
  using enum Operation::Kind;
  std::int64_t total = 0;
  switch (output.operation.kind) {
  case Dimacs: {
    const auto &data = std::get<Data>(output.result);
    return variables(data) + rows(data, "clauses");
  }
  case Jobs: {
    const auto &data = std::get<Data>(output.result);
    return counts(data) + rows(data, "jobs.steps.machine") +
           rows(data, "jobs.steps.duration");
  }
  case Select:
    return instance(std::get<Data>(output.result));
  case Catalog:
    for (const CatalogEntry &entry : std::get<iris::Catalog>(output.result))
      total += sum(entry.key().value().text());
    return total;
  case ReadAll:
    for (const Data &data : std::get<Instances>(output.result))
      total += instance(data);
    return total;
  }
  std::unreachable();
}

/// Return the sum of columns() through typed handles, one value at a time
inline std::int64_t handles(const Output &output) {
  static constexpr Field<std::int64_t, 2> clauses{"clauses"};
  static constexpr Field<std::int64_t, 2> machine{"jobs.steps.machine"};
  static constexpr Field<std::int64_t, 2> duration{"jobs.steps.duration"};
  const auto &data = std::get<Data>(output.result);
  if (output.operation.kind == Operation::Kind::Dimacs)
    return variables(data) + values(data, clauses);
  return counts(data) + values(data, machine) + values(data, duration);
}

inline std::string json(const Output &output) {
  return std::visit(
      [](const auto &result) { return std::string(result.canonical_json()); },
      output.result);
}

inline std::string dzn(const Output &output) {
  return std::string(std::get<Data>(output.result).dzn());
}

} // namespace iris::bench
