#include "cases.hpp"

#include "json.hpp"

#include <algorithm>
#include <exception>
#include <fstream>
#include <iostream>
#include <iterator>
#include <optional>
#include <stdexcept>

namespace cases {

namespace {

int failures = 0;

/// Return the case's parameters from its params.json, or none without one
iris::Params case_params(const std::filesystem::path &dir) {
  iris::Params params;
  const std::filesystem::path file = dir / "params.json";
  if (!std::filesystem::exists(file))
    return params;
  for (const auto &[name, value] : iris::driver::decode_params(read_file(file)))
    params.set(name, value);
  return params;
}

/// Return the expectation `name` of the case in `dir`, or nothing after
/// counting a failure if the case lacks it, naming the `actual` result
std::optional<std::string> expectation(const std::filesystem::path &dir,
                                       std::string_view name,
                                       const std::string &actual) {
  const std::filesystem::path file = dir / name;
  if (!std::filesystem::exists(file)) {
    check(false, file.generic_string() + " exists for " + actual);
    return std::nullopt;
  }
  return read_file(file);
}

/// Return the canonical error document `json` without its message, the
/// member after the code. The conformance suite ignores messages
/// (conformance/README.md), and some error.json files of formats/ keep the
/// wording of Gecode 6.5.0.
std::string without_message(std::string json) {
  const std::string_view key = R"(,"message":")";
  const std::size_t start = json.find(key);
  if (start == std::string::npos)
    return json;
  // The message ends at the first quote that no backslash escapes.
  std::size_t end = start + key.size();
  while (end < json.size() && json[end] != '"')
    end += (json[end] == '\\') ? 2 : 1;
  json.erase(start, end + 1 - start);
  return json;
}

} // namespace

void check(bool condition, std::string_view what, std::source_location where) {
  if (condition)
    return;
  failures++;
  std::cerr << where.file_name() << ':' << where.line()
            << ": check failed: " << what << '\n';
}

std::string read_file(const std::filesystem::path &path) {
  std::ifstream in(path, std::ios::binary);
  if (!in)
    throw std::runtime_error("cannot read " + path.generic_string());
  return {std::istreambuf_iterator<char>(in), std::istreambuf_iterator<char>()};
}

void check_spec_copy(std::string_view spec, std::string_view format,
                     std::source_location where) {
  const std::filesystem::path file = std::filesystem::path("formats") / format /
                                     (std::string(format) + ".iris");
  check(spec == read_file(file),
        "the embedded spec is " + file.generic_string(), where);
}

std::vector<std::filesystem::path> case_dirs(std::string_view format) {
  std::vector<std::filesystem::path> dirs;
  for (const std::filesystem::directory_entry &entry :
       std::filesystem::directory_iterator(std::filesystem::path("formats") /
                                           format / "cases")) {
    if (entry.is_directory())
      dirs.push_back(entry.path());
  }
  std::ranges::sort(dirs);
  return dirs;
}

std::expected<iris::Data, iris::Error>
read_case(std::string_view spec, const std::filesystem::path &dir) {
  // Generic paths name the files as error.json does on every platform.
  const std::expected<iris::Spec, iris::Error> parsed =
      iris::Spec::try_parse(spec, (dir / "spec.iris").generic_string());
  if (!parsed)
    return std::unexpected(parsed.error());
  const std::filesystem::path input = dir / "input.txt";
  return parsed->try_read_text(read_file(input), input.generic_string(),
                               case_params(dir));
}

void check_data(const iris::Data &data, const std::filesystem::path &dir) {
  const std::string actual = iris::driver::encode_data(data);
  if (const auto expected = expectation(dir, "expected.json", actual))
    check(actual == *expected,
          (dir / "expected.json").generic_string() + " is " + actual);
}

void check_error(const iris::Error &error, const std::filesystem::path &dir) {
  const std::string actual = iris::driver::encode_error(error);
  if (const auto expected = expectation(dir, "error.json", actual))
    check(without_message(actual) == without_message(*expected),
          (dir / "error.json").generic_string() + " is " + actual +
              " but for its message");
}

void check_result(const std::expected<iris::Data, iris::Error> &result,
                  const std::filesystem::path &dir) {
  if (result)
    check_data(*result, dir);
  else
    check_error(result.error(), dir);
}

std::size_t to_index(int i) {
  check(i >= 0, "an index is not negative");
  return static_cast<std::size_t>(i);
}

int run(void (*test)()) {
  try {
    test();
  } catch (const std::exception &e) {
    std::cerr << "unexpected exception: " << e.what() << '\n';
    return 1;
  }
  if (failures > 0) {
    std::cerr << failures << " checks failed\n";
    return 1;
  }
  return 0;
}

} // namespace cases
