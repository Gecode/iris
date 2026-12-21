// Allocation counts for the tests of the ported Gecode examples: the calls
// of the global operator new, which allocations.cpp replaces, and a memory
// resource that counts its own. The tests run on one thread.
#pragma once

#include <iris/iris.hpp>

#include <cstddef>
#include <filesystem>
#include <memory_resource>
#include <string_view>
#include <utility>

namespace allocations {

/**
 * Return whether the counts of the global heap see the library's
 * allocations
 *
 * They do not when the library is a Windows DLL, which takes operator new
 * from its own copy of the runtime's static part, so the tests skip the
 * counts there.
 */
bool library_counted();

/**
 * Return whether the counts of the global heap are exact: they see the
 * library's allocations, and a container allocates only for its elements
 *
 * They are not in a debug MSVC build, where `_ITERATOR_DEBUG_LEVEL` is above
 * 0 and every container allocates a proxy from the global heap, even when
 * it is empty, so the tests skip the counts of each port there. A read
 * through a memory resource still allocates nothing on the global heap.
 */
bool exact_counts();

/// Return the calls of the global operator new so far
std::size_t global();

/// Return the calls of the global operator new while `f` runs
template <class F> std::size_t global_during(F &&f) {
  const std::size_t before = global();
  std::forward<F>(f)();
  return global() - before;
}

/// The result of a call and the calls of the global operator new during it
template <class T> struct Counted {
  T value;
  std::size_t global;
};

/// Return the result of `f()` and the calls of the global operator new
/// while it runs
template <class F> auto counted(F &&f) {
  const std::size_t before = global();
  auto value = std::forward<F>(f)();
  const std::size_t after = global();
  return Counted<decltype(value)>{std::move(value), after - before};
}

/// Return the calls of the global operator new of one access to the
/// library's `data` through `handle`, whose result it discards
template <class Handle>
std::size_t access_cost(const iris::Data &data, const Handle &handle) {
  return global_during([&] { static_cast<void>(data.get(handle)); });
}

/// A memory resource on the C heap that counts its allocations
class CountingResource : public std::pmr::memory_resource {
public:
  /// Return the number of allocations
  [[nodiscard]] std::size_t allocations() const { return allocations_; }
  /// Return the bytes handed out and not got back
  [[nodiscard]] std::size_t outstanding() const { return outstanding_; }

private:
  void *do_allocate(std::size_t bytes, std::size_t alignment) override;
  void do_deallocate(void *p, std::size_t bytes,
                     std::size_t alignment) override;
  [[nodiscard]] bool
  do_is_equal(const std::pmr::memory_resource &other) const noexcept override {
    return this == &other;
  }

  std::size_t allocations_ = 0;
  std::size_t outstanding_ = 0;
};

/// Check that preparing `spec`, a port's embedded spec, and reading the
/// case in `dir` with it, through a memory resource, allocate from the
/// resource alone and give all its memory back
void check_read(std::string_view spec, const std::filesystem::path &dir);

} // namespace allocations
