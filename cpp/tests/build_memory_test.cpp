// Tests of what the spec builder retains: each distinct name and path once,
// for the life of the program, and nothing else. The test replaces the
// global operator new and delete to count the bytes that are allocated and
// not yet freed. Give it a number of builds to repeat the main measurement
// at that size.

#include <iris/build.hpp>
#include <iris/iris.hpp>

#include <algorithm>
#include <array>
#include <atomic>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <functional>
#include <iostream>
#include <memory>
#include <new>
#include <source_location>
#include <span>
#include <string>
#include <string_view>
#include <tuple>

#ifdef _WIN32
#include <malloc.h>
#endif

namespace {

using namespace iris::build;

/// The bytes that the global operator new returned and that are not freed
std::atomic<std::ptrdiff_t> live_bytes{0};

constexpr std::size_t default_alignment = __STDCPP_DEFAULT_NEW_ALIGNMENT__;

/// Allocate `bytes` on the C heap after a header of one alignment unit,
/// which holds the size
void *counted_allocate(std::size_t bytes, std::size_t alignment) {
  const std::size_t header = std::max(alignment, default_alignment);
  const std::size_t total = header + bytes;
#ifdef _WIN32
  void *raw = _aligned_malloc(total, header);
#else
  // aligned_alloc needs a size that is a multiple of the alignment
  void *raw =
      std::aligned_alloc(header, (total + header - 1) / header * header);
#endif
  if (raw == nullptr)
    throw std::bad_alloc();
  std::construct_at(static_cast<std::size_t *>(raw), bytes);
  live_bytes += static_cast<std::ptrdiff_t>(bytes);
  return static_cast<std::byte *>(raw) + header;
}

/// Free `p`, which counted_allocate returned for `alignment`
void counted_free(void *p, std::size_t alignment) noexcept {
  if (p == nullptr)
    return;
  void *raw =
      static_cast<std::byte *>(p) - std::max(alignment, default_alignment);
  live_bytes -= static_cast<std::ptrdiff_t>(*static_cast<std::size_t *>(raw));
#ifdef _WIN32
  _aligned_free(raw);
#else
  std::free(raw);
#endif
}

} // namespace

// The parameters have no reserved names, whatever the standard library
// declares them
// NOLINTBEGIN(readability-inconsistent-declaration-parameter-name)
void *operator new(std::size_t bytes) {
  return counted_allocate(bytes, default_alignment);
}
void *operator new(std::size_t bytes, std::align_val_t alignment) {
  return counted_allocate(bytes, static_cast<std::size_t>(alignment));
}
void operator delete(void *p) noexcept { counted_free(p, default_alignment); }
void operator delete(void *p, std::size_t) noexcept {
  counted_free(p, default_alignment);
}
void operator delete(void *p, std::align_val_t alignment) noexcept {
  counted_free(p, static_cast<std::size_t>(alignment));
}
void operator delete(void *p, std::size_t,
                     std::align_val_t alignment) noexcept {
  counted_free(p, static_cast<std::size_t>(alignment));
}
// NOLINTEND(readability-inconsistent-declaration-parameter-name)

namespace {

int failures = 0;

void check(bool condition, std::string_view what,
           std::source_location where = std::source_location::current()) {
  if (condition)
    return;
  failures++;
  std::cerr << where.file_name() << ':' << where.line()
            << ": check failed: " << what << '\n';
}

/// The names of the reader spec that build_and_read builds, one for each
/// kind of name
struct Names {
  std::string param = "base_param";
  std::string type = "base_type";
  std::string capture = "base_capture";
  std::string field = "base_field";
  std::string local = "base_local";
  std::string record = "base_record";
  std::string nested = "base_nested";
  std::string choice = "base_choice";
  std::string tag = "base_tag";
  std::string arm = "base_arm";
  std::string computed = "base_computed";
  std::string binder = "base_binder";
  std::string library = "base_library";
  std::string constant = "base_constant";
};

/// Build one reader spec with every kind of name, read an input that it
/// accepts and one that its check rejects, fail to build another spec, and
/// destroy it all
void build_and_read(const Names &names) {
  SpecBuilder b;
  auto limit = b.param_or(names.param, int_(), 100);
  auto small = b.define_type(names.type,
                             [](auto r) { return r.read(range({.from = 0})); });
  auto size = b.capture(names.capture, int_());
  b.line(pattern("size {}", size));
  auto n = b.field(names.field).read(range({.from = 1}));
  auto twice = b.let(names.local, n * 2);
  auto [records, fields] = b.field(names.record).each(n).block([&](auto &r) {
    auto nested = r.field(names.nested).read(ty(small));
    auto [steps, step] = r.field("steps").each(2).block(
        [](auto &s) { return s.field("step").read(int_()); });
    return std::tuple(nested, steps, step);
  });
  auto [nested, steps, step] = fields;
  auto [choice, radius] = b.field(names.choice).choice([&](auto &c) {
    return c.token(names.tag, [](auto &s) {
      s.pattern(pattern("circle"));
      return s.field("radius").read(int_());
    });
  });
  auto arm = b.sections(eof()).arms([&](auto &a) {
    return a.arm(names.arm, {"ARM"}).optional().read(int_());
  });
  auto total = b.compute(
      names.computed, over(records).named(names.binder).sum([&](const auto &r) {
        return get(r, nested) + over(get(r, steps)).sum([&](const auto &s) {
          return get(s, step);
        });
      }));
  b.check(total <= limit && size >= twice, "too large");
  b.check(total <= library<std::int64_t>(names.library, names.constant),
          "above the constant");
  b.check(is(choice, names.tag), "a tag");
  b.check(is(name(names.choice), names.tag), "a written name");
  b.check(get(choice, radius) >= 0, "a radius");
  b.check(member(choice, "radius") >= 0, "a written member");
  const std::array<iris::Library, 1> libraries{
      iris::Library(names.library).constant(names.constant, 1000)};
  const iris::Spec spec = b.build(libraries);
  const iris::Data data =
      spec.read_text("size 4\n2\n1 2 3\n4 5 6\ncircle 7\nARM 8\n");
  check(data.get(total) == 21, "the total");
  check(data.get(arm) == 8, "the arm");
  try {
    static_cast<void>(spec.read_text("size 4\n1\n99 2 3\ncircle 7\n"));
    check(false, "the read fails its check");
  } catch (const iris::Error &error) {
    check(error.code() == iris::ErrorCode::CheckFailed, "the failed check");
  }

  SpecBuilder wrong;
  auto field = wrong.field(names.field).read(int_());
  wrong.check(is(field.dynamic(), names.tag), "not a choice");
  check(!wrong.try_build().has_value(), "a spec that does not build");
}

/// The bytes that `builds` builds with `names` leave allocated
std::ptrdiff_t retained(const Names &names, std::size_t builds) {
  const std::ptrdiff_t before = live_bytes;
  for (std::size_t i = 0; i < builds; i++)
    build_and_read(names);
  return live_bytes - before;
}

/// Build `builds` times, then as many times again. The first half holds the
/// names. A table that gained an entry per build would have to grow in the
/// second half too, even if it doubles its capacity each time.
void building_again_retains_nothing(std::size_t builds) {
  const Names names;
  const std::ptrdiff_t first = retained(names, builds);
  const std::ptrdiff_t second = retained(names, builds);
  std::cout << "the first " << builds << " builds retain " << first
            << " bytes, the next " << builds << ' ' << second << '\n';
  check(first > 0, "the names of the first build stay");
  check(second == 0, "building again retains nothing");
}

/// A kind of name: how to rename it alone, and whether the builder keeps it
struct Kind {
  std::string_view what;
  std::function<void(Names &)> rename;
  bool kept = true;
};

/// Each kind of name, renamed alone, is kept once. That its first build
/// retains memory shows that the measurement sees this kind. The names of a
/// library constant are part of their expression and are not kept.
void each_kind_of_name_is_kept_once() {
  const std::array<Kind, 15> kinds{{
      {"param", [](Names &n) { n.param = "new_param"; }},
      {"type", [](Names &n) { n.type = "new_type"; }},
      {"capture", [](Names &n) { n.capture = "new_capture"; }},
      {"field", [](Names &n) { n.field = "new_field"; }},
      {"local", [](Names &n) { n.local = "new_local"; }},
      {"record", [](Names &n) { n.record = "new_record"; }},
      {"nested field", [](Names &n) { n.nested = "new_nested"; }},
      // A name that is interned already, on a path that is not
      {"path", [](Names &n) { n.nested = n.field; }},
      {"choice", [](Names &n) { n.choice = "new_choice"; }},
      {"tag", [](Names &n) { n.tag = "new_tag"; }},
      {"arm", [](Names &n) { n.arm = "new_arm"; }},
      {"computed field", [](Names &n) { n.computed = "new_computed"; }},
      {"binder", [](Names &n) { n.binder = "new_binder"; }},
      {"library", [](Names &n) { n.library = "new_library"; }, false},
      {"constant", [](Names &n) { n.constant = "new_constant"; }, false},
  }};
  for (const Kind &kind : kinds) {
    Names names;
    kind.rename(names);
    const std::ptrdiff_t first = retained(names, 1);
    const std::ptrdiff_t again = retained(names, 10);
    check(kind.kept ? first > 0 : first == 0,
          std::string("the first build with a new name: ").append(kind.what));
    check(again == 0,
          std::string("building again with a known name: ").append(kind.what));
  }
}

} // namespace

int main(int argc, char **argv) {
  try {
    const std::span<char *> arguments(argv, static_cast<std::size_t>(argc));
    building_again_retains_nothing(
        arguments.size() > 1 ? std::stoul(arguments[1]) : 100);
    each_kind_of_name_is_kept_once();
  } catch (const std::exception &error) {
    std::cerr << "unexpected exception: " << error.what() << '\n';
    return EXIT_FAILURE;
  }
  if (failures > 0) {
    std::cerr << failures << " checks failed\n";
    return EXIT_FAILURE;
  }
  std::cout << "all checks passed\n";
  return EXIT_SUCCESS;
}
