// The protocol of the conformance runner (conformance/README.md) for parse,
// read, read_all, catalog and dzn, with library files, which iris-driver
// answers. A catalog in dzn is driver misuse until its task lands.

#include "driver.hpp"
#include "json.hpp"

#include <iris/library.hpp>
#include <iris/spec.hpp>

#include <csignal>
#include <exception>
#include <expected>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#ifdef _WIN32
#include <cstdio>
#include <fcntl.h>
#include <io.h>
#endif

namespace {

using iris::driver::Misuse;

enum class Operation { Parse, Read, ReadAll, Catalog, Dzn };

struct Request {
  Operation operation = Operation::Parse;
  std::string spec_path;
  std::string input_path;
  /// The library files, in the order the request names them
  std::vector<std::string> library_paths;
  iris::driver::ParamPairs params;
  /// The instance a read selects, if the request names one
  std::optional<iris::Selector> selector;
  /// The requested language version
  std::string version{iris::Spec::language_version()};
};

struct Response {
  std::string output;
  int status = 0;
};

/// Exit statuses of the driver protocol
constexpr int language_error_status = 1;
constexpr int misuse_status = 2;
constexpr int host_failure_status = 3;

/// Return the response for the language error `error`
Response error_response(const iris::Error &error) {
  std::cerr << error.what() << '\n';
  return {.output = iris::driver::encode_error(error),
          .status = language_error_status};
}

Response execute_request(const Request &request) {
  if (request.version != iris::Spec::language_version())
    return error_response(
        iris::Error(iris::ErrorCode::CallVersion,
                    "this package reads Iris " +
                        std::string(iris::Spec::language_version()) + ", not " +
                        request.version));
  const std::string text = iris::driver::read_binary_file(request.spec_path);
  std::vector<iris::Library> libraries;
  for (const std::string &path : request.library_paths) {
    auto library =
        iris::Library::try_parse(iris::driver::read_binary_file(path), path);
    if (!library)
      return error_response(library.error());
    libraries.push_back(std::move(*library));
  }
  const auto spec = iris::Spec::try_parse(text, request.spec_path, libraries);
  if (!spec)
    return error_response(spec.error());
  if (request.operation == Operation::Parse)
    return {.output = "{\"iris\":" +
                      iris::driver::quote_json(iris::Spec::language_version()) +
                      ",\"parsed\":true}\n",
            .status = 0};
  iris::Params params;
  for (const auto &[name, value] : request.params)
    params.set(name, value);
  const std::string input = iris::driver::read_binary_file(request.input_path);
  if (request.operation == Operation::ReadAll) {
    const auto instances =
        spec->try_read_all_text(input, request.input_path, params);
    if (!instances)
      return error_response(instances.error());
    return {.output = iris::driver::encode_instances(*instances), .status = 0};
  }
  if (request.operation == Operation::Catalog) {
    const auto catalog =
        spec->try_catalog_text(input, request.input_path, params);
    if (!catalog)
      return error_response(catalog.error());
    return {.output = iris::driver::encode_catalog(*catalog), .status = 0};
  }
  const std::expected<iris::Data, iris::Error> data =
      request.selector ? spec->try_read_text(input, *request.selector,
                                             request.input_path, params)
                       : spec->try_read_text(input, request.input_path, params);
  if (!data)
    return error_response(data.error());
  if (request.operation == Operation::Dzn) {
    const auto document = data->try_dzn();
    if (!document)
      return error_response(document.error());
    return {.output = std::string(*document), .status = 0};
  }
  return {.output = iris::driver::encode_data(*data), .status = 0};
}

Operation parse_operation(std::string_view command) {
  if (command == "parse")
    return Operation::Parse;
  if (command == "read")
    return Operation::Read;
  if (command == "read_all")
    return Operation::ReadAll;
  if (command == "catalog")
    return Operation::Catalog;
  if (command == "dzn")
    return Operation::Dzn;
  throw Misuse("unknown command: " + std::string(command));
}

/// Accept the catalog format `format`: json, as dzn has no form in the
/// Specification until its task lands
void check_format(std::string_view format) {
  if (format == "dzn")
    throw Misuse("catalogs in dzn have no form in the Specification yet; "
                 "their command line is task v1-065");
  if (format != "json")
    throw Misuse("expected catalog format json or dzn");
}

Request parse_request(int argc, char **argv) {
  if (argc < 3)
    throw Misuse("usage: iris-driver parse|read|read_all|catalog|dzn SPEC "
                 "[INPUT] [--library FILE]... [--params JSON] "
                 "[--selector JSON] [--format json] [--version " +
                 std::string(iris::Spec::language_version()) + "]");
  const std::vector<std::string_view> args(argv + 1, argv + argc);
  Request request;
  request.operation = parse_operation(args[0]);
  request.spec_path = args[1];
  std::size_t next = 2;
  if (request.operation != Operation::Parse) {
    if ((args.size() < 3) || args[2].starts_with("--"))
      throw Misuse("missing input path");
    request.input_path = args[next++];
  }
  if (request.spec_path.starts_with("--"))
    throw Misuse("missing spec path");
  std::set<std::string_view> seen;
  while (next < args.size()) {
    const std::string_view option = args[next++];
    if (option == "--library") {
      if (next == args.size())
        throw Misuse("missing option value: --library");
      request.library_paths.emplace_back(args[next++]);
      continue;
    }
    const bool selects = (request.operation == Operation::Read) ||
                         (request.operation == Operation::Dzn);
    const bool known =
        (option == "--version") || (option == "--params") ||
        ((option == "--selector") && selects) ||
        ((option == "--format") && (request.operation == Operation::Catalog));
    if (!known)
      throw Misuse("unknown option or extra positional argument: " +
                   std::string(option));
    if (!seen.insert(option).second)
      throw Misuse("repeated option: " + std::string(option));
    if (next == args.size())
      throw Misuse("missing option value: " + std::string(option));
    const std::string_view value = args[next++];
    if (option == "--version")
      request.version = value;
    else if (option == "--selector")
      request.selector = iris::driver::decode_selector(value);
    else if (option == "--format")
      check_format(value);
    else
      request.params = iris::driver::decode_params(value);
  }
  if ((request.operation == Operation::Parse) && !request.params.empty())
    throw Misuse("parse requires empty params");
  return request;
}

} // namespace

namespace iris::driver {

std::string read_binary_file(const std::string &path) {
  if (!std::filesystem::is_regular_file(path))
    throw std::runtime_error("not a regular file: " + path);
  std::ifstream file(path, std::ios::binary);
  if (!file)
    throw std::runtime_error("cannot open file: " + path);
  std::string bytes{std::istreambuf_iterator<char>(file), {}};
  if (file.bad())
    throw std::runtime_error("cannot read file: " + path);
  return bytes;
}

int run(int argc, char **argv) {
#ifdef SIGPIPE
  // Let failed pipe writes reach the host-failure boundary.
  std::signal(SIGPIPE, SIG_IGN);
#endif
#ifdef _WIN32
  // Write dzn and JSON bytes unchanged, without CR before LF.
  _setmode(_fileno(stdout), _O_BINARY);
#endif
  try {
    const Response response = execute_request(parse_request(argc, argv));
    std::cout << response.output;
    std::cout.flush();
    if (!std::cout)
      throw std::runtime_error("cannot write stdout");
    return response.status;
  } catch (const Misuse &error) {
    std::cerr << "iris-driver: " << error.what() << '\n';
    return misuse_status;
  } catch (const std::exception &error) {
    std::cerr << "iris-driver: " << error.what() << '\n';
    return host_failure_status;
  }
}

} // namespace iris::driver
