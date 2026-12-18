#include <iris/params.hpp>

#include <iris/data.hpp>

#include "memory.hpp"
#include "numbers.hpp"

#include <array>
#include <charconv>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>

namespace iris {

namespace detail {

/// The values of Params, in the order their names were first set
struct ParamsImpl {
  Seq<String> names;
  Seq<String> values;
  /// Return the value of `name`, or nothing if it is not set
  [[nodiscard]] std::optional<std::string_view>
  get(std::string_view name) const {
    for (std::size_t i = 0; i < names.size(); i++)
      if (names[i] == name)
        return values[i];
    return std::nullopt;
  }
};

} // namespace detail

/*
 * Parameters
 */

Params::Params() : Params(*std::pmr::get_default_resource()) {}

Params::Params(std::pmr::memory_resource &memory) : memory_(&memory) {}

Params::Params(
    std::initializer_list<std::pair<std::string_view, std::string_view>> pairs)
    : Params(pairs, *std::pmr::get_default_resource()) {}

Params::Params(
    std::initializer_list<std::pair<std::string_view, std::string_view>> pairs,
    std::pmr::memory_resource &memory)
    : Params(memory) {
  for (const auto &[name, value] : pairs)
    set(name, value);
}

void Params::set(std::string_view name, std::string_view value) {
  const detail::MemoryScope scope(*memory_);
  // Copy both arguments before changing anything: they may point into
  // this Params, and an allocation failure must leave it unchanged.
  detail::String owned_name(name);
  detail::String owned_value(value);
  detail::ParamsImpl &values = own();
  for (std::size_t i = 0; i < values.names.size(); i++)
    if (values.names[i] == owned_name) {
      values.values[i].swap(owned_value);
      return;
    }
  values.names.reserve(values.names.size() + 1);
  values.values.reserve(values.values.size() + 1);
  // Neither push_back allocates after the reservations, and moving a
  // string with an equal allocator does not throw.
  values.names.push_back(std::move(owned_name));
  values.values.push_back(std::move(owned_value));
}

void Params::set_assignment(std::string_view assignment) {
  // The rule of the iris CLI's --param: split at the first '='
  const std::size_t equals = assignment.find('=');
  const auto reject = [&](std::string_view problem) {
    throw std::invalid_argument("parameter assignment '" +
                                std::string(assignment) + "' " +
                                std::string(problem) + "; expected NAME=VALUE");
  };
  if (equals == std::string_view::npos)
    reject("has no '='");
  if (equals == 0)
    reject("has an empty name");
  set(assignment.substr(0, equals), assignment.substr(equals + 1));
}

void Params::set_float(std::string_view name, double value) {
  if (std::isfinite(value)) {
    detail::FloatBuffer buffer{};
    set(name, detail::write_float(value, buffer));
    return;
  }
  // The texts that section 9.2's float conversion rejects, as in Rust
  set(name, std::isnan(value) ? "NaN" : (value > 0 ? "inf" : "-inf"));
}

namespace {

/// The values of Params without values. It is built before every scope, as
/// the first read would otherwise bind it to a resource that it outlives:
/// an empty container of a debug MSVC build holds an allocation.
const detail::ParamsImpl no_params;

} // namespace

detail::ParamsImpl &Params::own() {
  if (!impl_)
    impl_ = detail::make_shared<detail::ParamsImpl>();
  else if (impl_.use_count() > 1)
    impl_ = detail::make_shared<detail::ParamsImpl>(*impl_);
  return *impl_;
}

const detail::ParamsImpl &Params::values() const {
  return impl_ ? *impl_ : no_params;
}

void Params::select_instance(std::size_t number,
                             std::source_location call_site) {
  constexpr auto largest = std::numeric_limits<std::int64_t>::max();
  if (number == 0)
    throw AccessError("instance numbers start at 1", call_site);
  if (!std::in_range<std::int64_t>(number))
    throw AccessError("instance number " + std::to_string(number) +
                          " is above " + std::to_string(largest) +
                          ", the largest",
                      call_site);
  std::array<char, std::numeric_limits<std::size_t>::digits10 + 1> text{};
  const char *end =
      std::to_chars(text.data(), text.data() + text.size(), number).ptr;
  set("instance", std::string_view(text.data(), end));
}

void Params::select_instance_named(std::string_view name,
                                   std::source_location call_site) {
  // The rule of Specification section 9.4, which the reader applies
  if (const std::optional<std::int64_t> number = detail::parse_int(name))
    throw AccessError("instance name '" + std::string(name) +
                          "' reads as the number " + std::to_string(*number) +
                          "; select an instance with an integer name by its "
                          "number",
                      call_site);
  set("instance", name);
}

std::size_t Params::size() const { return values().names.size(); }

std::string_view Params::name(std::size_t i) const {
  if (i >= size())
    throw AccessError("parameter index " + std::to_string(i) +
                      " is out of range");
  return values().names[i];
}

std::optional<std::string_view> Params::get(std::string_view name) const {
  return values().get(name);
}

} // namespace iris
