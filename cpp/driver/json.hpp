#pragma once

#include <iris/data.hpp>
#include <iris/error.hpp>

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

/// Parameters as name and value pairs, in the order given
using ParamPairs = std::vector<std::pair<std::string, std::string>>;

/// Decode the --params value: one JSON object with unique string keys and
/// string values. Throws Misuse for anything else.
ParamPairs decode_params(std::string_view json);

/// Return `text` as a JSON string. Throws std::runtime_error if `text` is not
/// valid UTF-8.
std::string quote_json(std::string_view text);

/// Return the canonical data document of `data`, its schema and its root
/// record, ending with a newline (spec/1.0/data.md)
std::string encode_data(const Data &data);

/// Return the canonical error document of `error`, ending with a newline
/// (spec/1.0/errors.md)
std::string encode_error(const Error &error);

} // namespace iris::driver
