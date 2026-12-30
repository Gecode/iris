// The phases of the reader with a global heap that counts. Counting has a
// cost, so the program that measures time is another one.

#include "phases.hpp"

#include <algorithm>
#include <cstddef>
#include <cstdlib>
#include <functional>
#include <new>
#include <span>

#ifdef _WIN32
#include <malloc.h>
#endif

namespace {

/// The allocations since the last reset, on the one thread of the program
iris::bench::Allocations made; // NOLINT(*-avoid-non-const-global-variables)

/// Room before each block for its size, which keeps the block aligned. The
/// plain operator new promises an alignment that can exceed max_align_t's.
std::size_t header(std::size_t alignment) {
  return std::max<std::size_t>(alignment, __STDCPP_DEFAULT_NEW_ALIGNMENT__);
}

void *allocate(std::size_t bytes, std::size_t alignment) {
  const std::size_t before = header(alignment);
  const std::size_t size = (bytes + (2 * before) - 1) / before * before;
#ifdef _WIN32
  void *block = _aligned_malloc(size, before);
#else
  void *block = std::aligned_alloc(before, size);
#endif
  if (block == nullptr)
    throw std::bad_alloc();
  *static_cast<std::size_t *>(block) = bytes;
  made.count++;
  made.bytes += bytes;
  made.retained += bytes;
  made.peak = std::max(made.peak, made.retained);
  return static_cast<std::byte *>(block) + before;
}

void release(void *p, std::size_t alignment) noexcept {
  if (p == nullptr)
    return;
  void *block = static_cast<std::byte *>(p) - header(alignment);
  // Wraps around for a block from before the reset, as unsigned numbers do
  made.retained -= *static_cast<std::size_t *>(block);
#ifdef _WIN32
  _aligned_free(block);
#else
  std::free(block);
#endif
}

iris::bench::Allocations count(const std::function<void()> &operation) {
  made = {};
  operation();
  return made;
}

} // namespace

// The standard library's other forms call these. The parameters have no
// reserved names, whatever the standard library declares them.
// NOLINTBEGIN(readability-inconsistent-declaration-parameter-name)
void *operator new(std::size_t bytes) { return allocate(bytes, 1); }
void *operator new(std::size_t bytes, std::align_val_t alignment) {
  return allocate(bytes, static_cast<std::size_t>(alignment));
}
void operator delete(void *p) noexcept { release(p, 1); }
void operator delete(void *p, std::size_t) noexcept { release(p, 1); }
void operator delete(void *p, std::align_val_t alignment) noexcept {
  release(p, static_cast<std::size_t>(alignment));
}
void operator delete(void *p, std::size_t,
                     std::align_val_t alignment) noexcept {
  release(p, static_cast<std::size_t>(alignment));
}
// NOLINTEND(readability-inconsistent-declaration-parameter-name)

int main(int argc, char **argv) {
  return iris::bench::run({argv, static_cast<std::size_t>(argc)}, count);
}
