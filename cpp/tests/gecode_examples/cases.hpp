// Support for the tests of the ported Gecode examples: the cases of a format
// in formats/, read through a port's embedded spec and compared with their
// canonical expectations. The tests run from the repository root, so that
// the origins in errors are those of the cases' error.json files.
#pragma once

#include <iris/iris.hpp>

#include <cstddef>
#include <expected>
#include <filesystem>
#include <initializer_list>
#include <map>
#include <set>
#include <source_location>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace cases {

/// Count a failure unless `condition` holds, naming `what` and the caller
void check(bool condition, std::string_view what,
           std::source_location where = std::source_location::current());

/// Return the bytes of the file at `path`. Throws std::runtime_error if it
/// cannot be read.
std::string read_file(const std::filesystem::path &path);

/// Check that `spec`, a port's embedded spec, is the format library's spec
/// of `format`, byte for byte
void check_spec_copy(
    std::string_view spec, std::string_view format,
    std::source_location where = std::source_location::current());

/// Return the case directories of `format`, relative to the repository
/// root, in sorted order
std::vector<std::filesystem::path> case_dirs(std::string_view format);

/// Read the case in `dir` with `spec`, a port's embedded spec, named as the
/// case's spec.iris in errors, with the case's parameters
std::expected<iris::Data, iris::Error>
read_case(std::string_view spec, const std::filesystem::path &dir);

/// Check `data` against the case's expected.json as canonical JSON
void check_data(const iris::Data &data, const std::filesystem::path &dir);

/// Check `error` against the case's error.json as canonical JSON
void check_error(const iris::Error &error, const std::filesystem::path &dir);

/// Check `result` against the case's expected.json or error.json
void check_result(const std::expected<iris::Data, iris::Error> &result,
                  const std::filesystem::path &dir);

/// Return `i` as an index of a path. The ports index as Gecode does, with
/// int, and paths take std::size_t.
std::size_t to_index(int i);

/**
 * Values worked out by hand for some cases of a format, by case name
 *
 * Every case named must exist, so that renaming a case cannot silently
 * drop its values: check_all_seen() fails for a case that find() never
 * looked up.
 */
template <class T> class CaseTable {
public:
  /// The values of the cases named
  CaseTable(std::initializer_list<std::pair<const std::string, T>> values)
      : values_(values) {}

  /// Return the values of case `name`, or null if there are none
  const T *find(const std::string &name) {
    seen_.insert(name);
    const auto found = values_.find(name);
    return found == values_.end() ? nullptr : &found->second;
  }

  /// Check that every case named was looked up
  void check_all_seen(
      std::source_location where = std::source_location::current()) const {
    for (const auto &[name, value] : values_)
      check(seen_.contains(name), "case " + name + " exists", where);
  }

private:
  std::map<std::string, T> values_;
  std::set<std::string> seen_;
};

/// Run `test`, and return 0 if it threw nothing and every check held, or 1
/// after reporting what failed
int run(void (*test)());

} // namespace cases
