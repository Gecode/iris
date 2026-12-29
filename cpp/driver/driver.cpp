// The protocol of the conformance runner (conformance/README.md) for parse,
// read, read_all, catalog and dzn, with library files. iris-driver answers
// with the reader spec in the request's spec file, and the format builder
// driver of the tests with the spec that a builder builds. A catalog in dzn
// is driver misuse until its task lands.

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

using iris::driver::Answer;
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

/// Exit statuses of the driver protocol
constexpr int language_error_status = 1;
constexpr int misuse_status = 2;
constexpr int host_failure_status = 3;

/// Return the canonical document `document` as one line of output
std::string output_line(std::string_view document) {
  std::string line(document);
  line += '\n';
  return line;
}

/// Return the answer of the language error `error`
Answer error_answer(iris::Error error) {
  std::string output = output_line(error.canonical_json());
  std::vector<iris::Error> errors;
  errors.push_back(std::move(error));
  return {.output = std::move(output),
          .status = language_error_status,
          .errors = std::move(errors)};
}

/// Return the answer of the catalog `catalog`, whose rejections are its
/// errors
Answer catalog_answer(const iris::Catalog &catalog) {
  std::vector<iris::Error> rejections;
  for (const iris::CatalogEntry &entry : catalog) {
    if (entry.rejection())
      rejections.push_back(*entry.rejection());
  }
  return {.output = output_line(catalog.canonical_json()),
          .status = 0,
          .errors = std::move(rejections)};
}

Answer execute_request(const Request &request,
                       const iris::driver::PrepareSpec &prepare) {
  if (request.version != iris::Spec::language_version())
    return error_answer(
        iris::Error(iris::ErrorCode::CallVersion,
                    "this package reads Iris " +
                        std::string(iris::Spec::language_version()) + ", not " +
                        request.version));
  std::vector<iris::Library> libraries;
  for (const std::string &path : request.library_paths) {
    auto library =
        iris::Library::try_parse(iris::driver::read_binary_file(path), path);
    if (!library)
      return error_answer(library.error());
    libraries.push_back(std::move(*library));
  }
  const auto spec = prepare(request.spec_path, libraries);
  if (!spec)
    return error_answer(spec.error());
  if (request.operation == Operation::Parse)
    return {.output = R"({"iris":")" +
                      std::string(iris::Spec::language_version()) +
                      R"(","parsed":true})" + "\n",
            .status = 0};
  iris::Params params;
  for (const auto &[name, value] : request.params)
    params.set(name, value);
  const std::string input = iris::driver::read_binary_file(request.input_path);
  if (request.operation == Operation::ReadAll) {
    const auto instances =
        spec->try_read_all_text(input, request.input_path, params);
    if (!instances)
      return error_answer(instances.error());
    return {.output = output_line(instances->canonical_json()), .status = 0};
  }
  if (request.operation == Operation::Catalog) {
    const auto catalog =
        spec->try_catalog_text(input, request.input_path, params);
    if (!catalog)
      return error_answer(catalog.error());
    return catalog_answer(*catalog);
  }
  const std::expected<iris::Data, iris::Error> data =
      request.selector ? spec->try_read_text(input, *request.selector,
                                             request.input_path, params)
                       : spec->try_read_text(input, request.input_path, params);
  if (!data)
    return error_answer(data.error());
  if (request.operation == Operation::Dzn) {
    const auto document = data->try_dzn();
    if (!document)
      return error_answer(document.error());
    return {.output = std::string(*document), .status = 0};
  }
  return {.output = output_line(data->canonical_json()), .status = 0};
}

/// Report a stop of kind `kind`, "resource" or "io", with a stop document on
/// standard output and `message` on standard error, and return its exit
/// status
int report_stop(std::string_view kind, std::string_view message) {
  std::cout << R"({"iris":")" << iris::Spec::language_version()
            << R"(","stop":{"kind":")" << kind << R"(","message":)"
            << iris::driver::json_string(message) << "}}\n";
  std::cout.flush();
  std::cerr << "iris-driver: " << message << '\n';
  return host_failure_status;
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

/// Accept the catalog format `format`: json, as catalog data has no dzn
/// form in Iris 1.0
void check_format(std::string_view format) {
  if (format == "dzn")
    throw Misuse("catalog data has no dzn form in Iris 1.0 (spec/1.0/data.md)");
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
    throw FileError("not a regular file: " + path);
  std::ifstream file(path, std::ios::binary);
  if (!file)
    throw FileError("cannot open file: " + path);
  std::string bytes{std::istreambuf_iterator<char>(file), {}};
  if (file.bad())
    throw FileError("cannot read file: " + path);
  return bytes;
}

Answer answer(int argc, char **argv, const PrepareSpec &prepare) {
  return execute_request(parse_request(argc, argv), prepare);
}

Answer answer(int argc, char **argv) {
  return answer(
      argc, argv,
      [](const std::string &spec_path, std::span<const Library> libraries) {
        return Spec::try_parse(read_binary_file(spec_path), spec_path,
                               libraries);
      });
}

int run(int argc, char **argv,
        const std::function<Answer(int argc, char **argv)> &respond) {
#ifdef SIGPIPE
  // Let failed pipe writes reach the host-failure boundary.
  std::signal(SIGPIPE, SIG_IGN);
#endif
#ifdef _WIN32
  // Write dzn and JSON bytes unchanged, without CR before LF.
  _setmode(_fileno(stdout), _O_BINARY);
#endif
  try {
    const Answer result = respond(argc, argv);
    if (result.status != 0) {
      for (const Error &error : result.errors)
        std::cerr << error.what() << '\n';
    }
    std::cout << result.output;
    std::cout.flush();
    if (!std::cout)
      throw std::runtime_error("cannot write stdout");
    return result.status;
  } catch (const Misuse &error) {
    std::cerr << "iris-driver: " << error.what() << '\n';
    return misuse_status;
  } catch (const ResourceStop &stop) {
    return report_stop("resource", stop.what());
  } catch (const FileError &error) {
    return report_stop("io", error.what());
  } catch (const std::exception &error) {
    std::cerr << "iris-driver: " << error.what() << '\n';
    return host_failure_status;
  }
}

int run(int argc, char **argv) {
  return run(argc, argv, [](int count, char **arguments) {
    return answer(count, arguments);
  });
}

} // namespace iris::driver
