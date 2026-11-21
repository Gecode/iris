// iris-summary: read input files with a reader spec and print the summary
// that `iris read --summary` and Gecode 6.5.0's `gecode-instance -summary`
// print, so that the three can be timed on the same work: load the spec once,
// then read each file, print its summary and destroy its data.
//
//   iris-summary [--param NAME=VALUE]... SPEC FILE...
//
// A scalar float prints in the shortest form that reads back (as Rust's does),
// and a string prints between quotes without escapes (as Gecode's does).
// Errors go to standard error with status 1, and usage errors with status 2.

#include <iris/iris.hpp>

#include <algorithm>
#include <cstddef>
#include <exception>
#include <format>
#include <iostream>
#include <span>
#include <string>
#include <string_view>
#include <vector>

namespace {

constexpr int error_status = 1;
constexpr int usage_status = 2;

/// Print the type and shape of `value`, like gecode-instance's print_shape
void print_shape(std::ostream &out, const iris::ValueRef &value) {
  out << iris::type_name(value.type()) << ' ';
  switch (value.depth()) {
  case 0:
    switch (value.type()) {
    case iris::ValueType::Int:
      out << value.integer();
      break;
    case iris::ValueType::Float:
      out << std::format("{}", value.number());
      break;
    case iris::ValueType::String:
      out << '"' << value.text() << '"';
      break;
    }
    return;
  case 1:
    out << "array " << value.size();
    return;
  default: {
    // The range of row lengths at the second level; deeper levels are elided
    const std::size_t rows = value.size();
    std::size_t shortest = 0;
    std::size_t longest = 0;
    for (std::size_t i = 0; i < rows; ++i) {
      const std::size_t length = value[i].size();
      shortest = (i == 0) ? length : std::min(shortest, length);
      longest = std::max(longest, length);
    }
    out << "array " << rows << " x " << shortest;
    if (longest != shortest)
      out << ".." << longest;
    for (std::size_t level = 2; level < value.depth(); ++level)
      out << " x ...";
    return;
  }
  }
}

/// Read `file` with `spec` and print its summary
void summarize(std::ostream &out, const iris::Spec &spec,
               const std::string &file, const iris::Params &params) {
  const iris::Data data = spec.read(file, params);
  out << file;
  if (!spec.name().empty())
    out << " [" << spec.name() << ']';
  out << '\n';
  for (std::size_t i = 0; i < data.size(); ++i) {
    out << "  " << data.name(i) << ": ";
    print_shape(out, data.value(i));
    out << '\n';
  }
}

int usage_error(std::string_view message) {
  std::cerr << "iris-summary: " << message << '\n'
            << "usage: iris-summary [--param NAME=VALUE]... SPEC FILE...\n";
  return usage_status;
}

/// Parse the command line `args`, then read and summarize its files
int run(std::span<char *> args) {
  iris::Params params;
  std::vector<std::string> paths;
  for (std::size_t i = 1; i < args.size(); ++i) {
    const std::string_view arg = args[i];
    if (arg != "--param") {
      paths.emplace_back(arg);
      continue;
    }
    if (++i == args.size())
      return usage_error("--param needs NAME=VALUE");
    const std::string_view pair = args[i];
    const std::size_t equals = pair.find('=');
    if ((equals == std::string_view::npos) || (equals == 0))
      return usage_error("--param needs NAME=VALUE");
    params.set(pair.substr(0, equals), pair.substr(equals + 1));
  }
  if (paths.size() < 2)
    return usage_error("a spec and at least one file are needed");
  const iris::Spec spec = iris::Spec::load(paths.front());
  for (std::size_t i = 1; i < paths.size(); ++i)
    summarize(std::cout, spec, paths[i], params);
  return 0;
}

} // namespace

int main(int argc, char **argv) {
  try {
    return run(std::span<char *>(argv, static_cast<std::size_t>(argc)));
  } catch (const iris::Error &error) {
    std::cerr << error.what() << '\n';
  } catch (const std::exception &error) {
    std::cerr << "iris-summary: " << error.what() << '\n';
  }
  return error_status;
}
