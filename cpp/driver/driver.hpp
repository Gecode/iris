#pragma once

#include <string>

namespace iris::driver {

/// Return the bytes of the regular file at `path`. Throws
/// std::runtime_error if it cannot be read.
std::string read_binary_file(const std::string &path);

/// Answer the request of the conformance runner in `argv` and return the
/// protocol's exit status
int run(int argc, char **argv);

} // namespace iris::driver
