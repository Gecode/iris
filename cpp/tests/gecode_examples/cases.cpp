#include "cases.hpp"

#include <algorithm>
#include <array>
#include <charconv>
#include <cstdint>
#include <exception>
#include <fstream>
#include <iostream>
#include <iterator>
#include <optional>
#include <ranges>
#include <stdexcept>
#include <system_error>

namespace cases {

namespace {

int failures = 0;

/// The keys of a case.toml that describe the case without changing its read
constexpr std::array<std::string_view, 6> descriptive_keys{
    "title", "section", "source", "tags", "carried_from", "change"};

/// The files that a case of a port may hold
constexpr std::array<std::string_view, 5> case_files{
    "case.toml", "spec.iris", "input.txt", "expected.json", "error.json"};

/// Throw std::runtime_error naming `problem` in the case in `dir`
[[noreturn]] void unsupported(const std::filesystem::path &dir,
                              std::string_view problem) {
  throw std::runtime_error(dir.generic_string() + ": " + std::string(problem) +
                           ", which the ports' tests do not support");
}

/// Return `text` without the white space around it
std::string_view trimmed(std::string_view text) {
  const std::size_t first = text.find_first_not_of(" \t\r\n");
  if (first == std::string_view::npos)
    return {};
  return text.substr(first, text.find_last_not_of(" \t\r\n") + 1 - first);
}

/// Return the decimal integer `text` as a T, or nothing if it is not one
template <class T> std::optional<T> integer(std::string_view text) {
  T value{};
  const auto [end, error] =
      std::from_chars(text.data(), text.data() + text.size(), value);
  if (error != std::errc() || end != text.data() + text.size())
    return std::nullopt;
  return value;
}

/// Return the selector of the inline table `table`, such as
/// `{ key_string = "handmade-or" }`, of the case in `dir`
iris::Selector selector_of(std::string_view table,
                           const std::filesystem::path &dir) {
  if (!table.starts_with('{') || !table.ends_with('}'))
    unsupported(dir, "a selector that is no inline table");
  const std::string_view entry = table.substr(1, table.size() - 2);
  const std::size_t equals = entry.find('=');
  if (equals == std::string_view::npos)
    unsupported(dir, "an empty selector");
  const std::string_view kind = trimmed(entry.substr(0, equals));
  const std::string_view value = trimmed(entry.substr(equals + 1));
  if (kind == "key_string" && value.size() >= 2 && value.starts_with('"') &&
      value.ends_with('"') && !value.contains('\\'))
    return iris::Selector::key(value.substr(1, value.size() - 2));
  if (kind == "key_int")
    if (const auto key = integer<std::int64_t>(value))
      return iris::Selector::key(*key);
  if (kind == "index")
    if (const auto index = integer<std::size_t>(value))
      return iris::Selector::index(*index);
  unsupported(dir, "the selector " + std::string(table));
}

/// Check that `dir` holds no file but those of case_files
void check_case_files(const std::filesystem::path &dir) {
  for (const std::filesystem::directory_entry &entry :
       std::filesystem::directory_iterator(dir)) {
    const std::string name = entry.path().filename().string();
    if (!std::ranges::contains(case_files, name))
      unsupported(dir, "the file " + name);
  }
}

/// Return the expectation `name` of the case in `dir`, or nothing after
/// counting a failure if the case lacks it, naming the `actual` result
std::optional<std::string> expectation(const std::filesystem::path &dir,
                                       std::string_view name,
                                       std::string_view actual) {
  const std::filesystem::path file = dir / name;
  if (!std::filesystem::exists(file)) {
    check(false, file.generic_string() + " exists for " + std::string(actual));
    return std::nullopt;
  }
  return read_file(file);
}

/// Return the index after the JSON string that starts at `start` in `json`
std::size_t string_end(std::string_view json, std::size_t start) {
  std::size_t at = start + 1;
  while (at < json.size() && json[at] != '"')
    at += (json[at] == '\\') ? 2U : 1U;
  return std::min(at + 1, json.size());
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

std::optional<iris::Selector> case_selector(const std::filesystem::path &dir) {
  check_case_files(dir);
  std::optional<iris::Selector> selector;
  bool reads = false;
  const std::string toml = read_file(dir / "case.toml");
  for (const auto line_range : std::views::split(toml, '\n')) {
    const std::string_view line = trimmed(std::string_view(line_range));
    if (line.empty() || line.starts_with('#'))
      continue;
    const std::size_t equals = line.find('=');
    if (equals == std::string_view::npos)
      unsupported(dir, "the case.toml line " + std::string(line));
    const std::string_view key = trimmed(line.substr(0, equals));
    const std::string_view value = trimmed(line.substr(equals + 1));
    if (key == "operation" && value == R"("read")")
      reads = true;
    else if (key == "selector")
      selector = selector_of(value, dir);
    else if (!std::ranges::contains(descriptive_keys, key))
      unsupported(dir, "the case.toml line " + std::string(line));
  }
  if (!reads)
    unsupported(dir, "an operation other than read");
  return selector;
}

std::expected<iris::Data, iris::Error>
read_case(std::string_view spec, const std::filesystem::path &dir,
          std::pmr::memory_resource &memory) {
  const std::optional<iris::Selector> selector = case_selector(dir);
  // Generic paths name the files alike on every platform.
  const std::expected<iris::Spec, iris::Error> parsed = iris::Spec::try_parse(
      spec, (dir / "spec.iris").generic_string(), {}, memory);
  if (!parsed)
    return std::unexpected(parsed.error());
  const std::filesystem::path input = dir / "input.txt";
  const std::string text = read_file(input);
  const std::string origin = input.generic_string();
  if (selector)
    return parsed->try_read_text(text, *selector, origin);
  return parsed->try_read_text(text, origin);
}

void check_data(const iris::Data &data, const std::filesystem::path &dir) {
  const std::string actual(std::string_view(data.canonical_json()));
  // The expectation ends with a newline, which the document does not.
  if (const auto expected = expectation(dir, "expected.json", actual))
    check(actual + '\n' == *expected,
          (dir / "expected.json").generic_string() + " is " + actual);
}

void check_error(const iris::Error &error, const std::filesystem::path &dir) {
  const std::string actual = error.canonical_json();
  if (const auto expected = expectation(dir, "error.json", actual))
    check(without_message_and_origins(actual) ==
              without_message_and_origins(trimmed(*expected)),
          (dir / "error.json").generic_string() + " is " + actual +
              " but for its message and origins");
}

void check_result(const std::expected<iris::Data, iris::Error> &result,
                  const std::filesystem::path &dir) {
  if (result)
    check_data(*result, dir);
  else
    check_error(result.error(), dir);
}

std::string without_message_and_origins(std::string_view json) {
  std::string normalized;
  // The key of the member whose value comes next, with its quotes
  std::string_view key;
  std::size_t at = 0;
  while (at < json.size()) {
    if (json[at] != '"') {
      normalized += json[at++];
      continue;
    }
    const std::size_t end = string_end(json, at);
    const std::string_view string = json.substr(at, end - at);
    at = end;
    if (at < json.size() && json[at] == ':') {
      key = string;
      normalized += string;
    } else if (key == R"("message")") {
      normalized += R"("")";
    } else if (key == R"("origin")") {
      normalized += "null";
    } else {
      normalized += string;
    }
  }
  return normalized;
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
