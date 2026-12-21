#include "allocations.hpp"

#include "cases.hpp"

#include <cstdlib>
#include <expected>
#include <new>
#include <optional>
#include <string>

#ifdef _WIN32
#include <malloc.h>
#endif

namespace {

/// The calls of the global operator new
std::size_t global_allocations = 0;

/// Return `bytes` of memory aligned to `alignment` from the C heap, or null
void *heap_allocate(std::size_t bytes, std::size_t alignment) {
  if (alignment <= alignof(std::max_align_t))
    return std::malloc(bytes == 0 ? 1 : bytes);
#ifdef _WIN32
  return _aligned_malloc(bytes, alignment);
#else
  // aligned_alloc needs a size that is a multiple of the alignment
  return std::aligned_alloc(alignment,
                            (bytes + alignment - 1) / alignment * alignment);
#endif
}

/// Free `p`, which heap_allocate returned for `alignment`
void heap_free(void *p, std::size_t alignment) noexcept {
#ifdef _WIN32
  if (alignment > alignof(std::max_align_t)) {
    _aligned_free(p);
    return;
  }
#else
  static_cast<void>(alignment);
#endif
  std::free(p);
}

/// Allocate from the C heap for the global operator new, counting the call
void *global_allocate(std::size_t bytes, std::size_t alignment) {
  global_allocations++;
  void *p = heap_allocate(bytes, alignment);
  if (p == nullptr)
    throw std::bad_alloc();
  return p;
}

} // namespace

namespace allocations {

bool library_counted() {
#ifdef GECODE_EXAMPLES_LIBRARY_HEAP_UNSEEN
  return false;
#else
  return true;
#endif
}

bool exact_counts() {
#if defined(_ITERATOR_DEBUG_LEVEL) && (_ITERATOR_DEBUG_LEVEL > 0)
  return false;
#else
  return library_counted();
#endif
}

std::size_t global() { return global_allocations; }

void *CountingResource::do_allocate(std::size_t bytes, std::size_t alignment) {
  void *p = heap_allocate(bytes, alignment);
  if (p == nullptr)
    throw std::bad_alloc();
  allocations_++;
  outstanding_ += bytes;
  return p;
}

void CountingResource::do_deallocate(void *p, std::size_t bytes,
                                     std::size_t alignment) {
  outstanding_ -= bytes;
  heap_free(p, alignment);
}

void check_read(std::string_view spec, const std::filesystem::path &dir) {
  const std::string text = cases::read_file(dir / "input.txt");
  const std::optional<iris::Selector> selector = cases::case_selector(dir);
  CountingResource memory;
  {
    std::optional<std::expected<iris::Spec, iris::Error>> prepared;
    std::optional<std::expected<iris::Data, iris::Error>> result;
    const std::size_t global = global_during([&] {
      prepared.emplace(iris::Spec::try_parse(spec, "spec.iris", {}, memory));
      if (*prepared)
        result.emplace(
            selector ? (*prepared)->try_read_text(text, *selector, "input")
                     : (*prepared)->try_read_text(text, "input"));
    });
    cases::check(result && *result, dir.generic_string() + " reads");
    cases::check(global == 0, dir.generic_string() +
                                  " reads from the memory resource alone");
    cases::check(memory.allocations() > 0,
                 dir.generic_string() + " reads from the memory resource");
  }
  cases::check(memory.outstanding() == 0,
               dir.generic_string() + " gives the memory resource back");
}

} // namespace allocations

// The replacements of the global allocation functions, named as the
// standard library declares them
// NOLINTBEGIN(readability-inconsistent-declaration-parameter-name)
void *operator new(std::size_t bytes) {
  return global_allocate(bytes, alignof(std::max_align_t));
}
void *operator new(std::size_t bytes, std::align_val_t alignment) {
  return global_allocate(bytes, static_cast<std::size_t>(alignment));
}
void operator delete(void *p) noexcept {
  heap_free(p, alignof(std::max_align_t));
}
void operator delete(void *p, std::size_t) noexcept {
  heap_free(p, alignof(std::max_align_t));
}
void operator delete(void *p, std::align_val_t alignment) noexcept {
  heap_free(p, static_cast<std::size_t>(alignment));
}
void operator delete(void *p, std::size_t,
                     std::align_val_t alignment) noexcept {
  heap_free(p, static_cast<std::size_t>(alignment));
}
// NOLINTEND(readability-inconsistent-declaration-parameter-name)
