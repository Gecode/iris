#include <iris/narrow.hpp>

#include <cstddef>
#include <cstdint>
#include <source_location>
#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <variant>

namespace iris {

namespace {

/// Return the message of NarrowingError: `300 does not fit ...` for one
/// integer, `element 3 is 300, which does not fit ...` in a span, and
/// `element (1, 0) is 300, ...` in rows
std::string describe_misfit(std::int64_t value, std::int64_t min,
                            std::uint64_t max,
                            std::span<const std::size_t> indices) {
  const std::string misfit = std::to_string(value);
  const std::string range =
      "the target range " + std::to_string(min) + ".." + std::to_string(max);
  if (indices.empty())
    return misfit + " does not fit in " + range;
  std::string position = "element ";
  if (indices.size() == 1) {
    position += std::to_string(indices[0]);
  } else {
    position += '(';
    for (std::size_t k = 0; k < indices.size(); k++)
      position += (k == 0 ? "" : ", ") + std::to_string(indices[k]);
    position += ')';
  }
  return position + " is " + misfit + ", which does not fit in " + range;
}

/// Return `path` in Iris notation, such as `jobs[1].steps[0].duration`
std::string render(const Path &path) {
  std::string text;
  for (const PathElement &element : path) {
    if (const auto *name = std::get_if<std::string>(&element)) {
      if (!text.empty())
        text += '.';
      text += *name;
    } else {
      text += '[' + std::to_string(std::get<std::size_t>(element)) + ']';
    }
  }
  return text;
}

/// Return the message of NarrowingError for the value at `path`:
/// `jobs[1].steps[0].duration is 3000000000, which does not fit ...`
std::string describe_misfit(std::int64_t value, std::int64_t min,
                            std::uint64_t max, const Path &path) {
  return render(path) + " is " + std::to_string(value) +
         ", which does not fit in the target range " + std::to_string(min) +
         ".." + std::to_string(max);
}

} // namespace

namespace detail {

Path narrowing_path(const Value &root, std::string_view field,
                    std::span<const std::size_t> indices) {
  Path path;
  Value at = root;
  std::size_t next = 0;
  for (;;) {
    while ((at.kind() == Kind::Array) && (next < indices.size())) {
      path.emplace_back(indices[next]);
      at = at[indices[next++]];
    }
    if (field.empty())
      return path;
    const std::size_t dot = field.find('.');
    const std::string_view name = field.substr(0, dot);
    field = (dot == std::string_view::npos) ? std::string_view()
                                            : field.substr(dot + 1);
    path.emplace_back(std::string(name));
    at = at[name];
  }
}

} // namespace detail

NarrowingError::NarrowingError(std::int64_t value, std::int64_t min,
                               std::uint64_t max,
                               std::span<const std::size_t> indices,
                               std::source_location call_site)
    : AccessError(describe_misfit(value, min, max, indices), call_site),
      value_(value), min_(min), max_(max),
      indices_(indices.begin(), indices.end()) {}

NarrowingError::NarrowingError(std::int64_t value, std::int64_t min,
                               std::uint64_t max,
                               std::span<const std::size_t> indices, Path path,
                               std::source_location call_site)
    : AccessError(describe_misfit(value, min, max, path), call_site),
      value_(value), min_(min), max_(max),
      indices_(indices.begin(), indices.end()), path_(std::move(path)) {}

} // namespace iris
