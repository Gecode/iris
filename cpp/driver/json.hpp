#pragma once

#include <iris/instances.hpp>

#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace iris::driver {

/// A request that breaks the driver protocol, such as an unknown option
class Misuse : public std::runtime_error {
public:
  using std::runtime_error::runtime_error;
};

/// Return `text`, which must be UTF-8, as a JSON string
std::string json_string(std::string_view text);

/// Parameters as name and value pairs, in the order given
using ParamPairs = std::vector<std::pair<std::string, std::string>>;

/// Decode the --params value: one JSON object with unique string keys and
/// string values. Throws Misuse for anything else.
ParamPairs decode_params(std::string_view json);

/// Decode the --selector value: one JSON object with exactly one of
/// `index`, a nonnegative signed 64-bit integer, `key_int`, a signed 64-bit
/// integer, and `key_string`, a string. Throws Misuse for anything else.
Selector decode_selector(std::string_view json);

} // namespace iris::driver
