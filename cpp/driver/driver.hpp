#pragma once

#include <iris/error.hpp>
#include <iris/library.hpp>
#include <iris/spec.hpp>

#include <expected>
#include <functional>
#include <span>
#include <stdexcept>
#include <string>
#include <vector>

namespace iris::driver {

/// The answer to one request of the conformance runner
struct Answer {
  /// The bytes for standard output
  std::string output;
  /// The protocol's exit status
  int status = 0;
  /// The language errors that the output holds, in its order: the error that
  /// ended the operation, or the rejections of a catalog
  std::vector<Error> errors{};
};

/// Prepares the reader spec of a request whose spec file is at `spec_path`,
/// with the libraries of the request
using PrepareSpec = std::function<std::expected<Spec, Error>(
    const std::string &spec_path, std::span<const Library> libraries)>;

/// A file that cannot be read
class FileError : public std::runtime_error {
public:
  using std::runtime_error::runtime_error;
};

/// Return the bytes of the regular file at `path`. Throws FileError if it
/// cannot be read.
std::string read_binary_file(const std::string &path);

/// Answer the request of the conformance runner in `argv` with the reader
/// spec that `prepare` gives. Throws Misuse for a request that breaks the
/// protocol, and std::exception for a failure of the host.
Answer answer(int argc, char **argv, const PrepareSpec &prepare);

/// Answer the request in `argv` with the reader spec in its spec file, like
/// answer() with a PrepareSpec
Answer answer(int argc, char **argv);

/// Write the answer that `respond` gives to the request in `argv`, and the
/// diagnostics of its errors when it fails, and return its exit status: the
/// protocol's status for misuse or a failure of the host that `respond`
/// throws. A ResourceStop or FileError also gives a stop document on standard
/// output.
int run(int argc, char **argv,
        const std::function<Answer(int argc, char **argv)> &respond);

/// Answer the request in `argv` with the reader spec in its spec file and
/// return the protocol's exit status
int run(int argc, char **argv);

} // namespace iris::driver
