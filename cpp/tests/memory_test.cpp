// Tests of the allocation hook: given a memory resource, the library
// allocates from it and from nothing else. The test replaces the global
// operator new to count the allocations that bypass the resource.

#include <iris/iris.hpp>

#include <array>
#include <atomic>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <limits>
#include <memory_resource>
#include <new>
#include <optional>
#include <source_location>
#include <span>
#include <string>
#include <string_view>
#include <system_error>
#include <thread>
#include <vector>

#ifdef _WIN32
#include <crtdbg.h>
#include <malloc.h>
#endif

namespace {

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

/// Whether the standard library checks iterators, as in MSVC's debug builds.
/// Every container, also an empty one, then allocates a proxy for its
/// iterators, so such a build cannot tell which allocations are the library's
#if defined(_ITERATOR_DEBUG_LEVEL) && _ITERATOR_DEBUG_LEVEL > 0
constexpr bool checked_iterators = true;
#else
constexpr bool checked_iterators = false;
#endif

/// Whether the global operator new counts as a forbidden allocation on
/// this thread
thread_local bool global_heap_forbidden = false;
/// The calls of the global operator new while it was forbidden
std::atomic<std::size_t> forbidden_allocations{0};

/// Forbid the global operator new on this thread while this object exists
class ForbidGlobalHeap {
public:
  ForbidGlobalHeap() { global_heap_forbidden = true; }
  ~ForbidGlobalHeap() { global_heap_forbidden = false; }
  ForbidGlobalHeap(const ForbidGlobalHeap &) = delete;
  ForbidGlobalHeap(ForbidGlobalHeap &&) = delete;
  ForbidGlobalHeap &operator=(const ForbidGlobalHeap &) = delete;
  ForbidGlobalHeap &operator=(ForbidGlobalHeap &&) = delete;
};

/// Free `p` from the global heap
void global_free(void *p, std::size_t alignment) noexcept {
  if (p != nullptr)
    heap_free(p, alignment);
}

/// Allocate from the global heap, counting the call if it is forbidden
void *global_allocate(std::size_t bytes, std::size_t alignment) {
  if (global_heap_forbidden && !checked_iterators)
    forbidden_allocations++;
  void *p = heap_allocate(bytes, alignment);
  if (p == nullptr)
    throw std::bad_alloc();
  return p;
}

/// A thread-safe resource on the C heap that counts its allocations and
/// the bytes it has handed out and not got back
class CountingResource : public std::pmr::memory_resource {
public:
  [[nodiscard]] std::size_t allocations() const { return allocations_; }
  [[nodiscard]] std::size_t outstanding() const { return outstanding_; }
  /// The bytes of the largest allocation
  [[nodiscard]] std::size_t largest() const { return largest_; }
  /// The most bytes handed out and not got back at once
  [[nodiscard]] std::size_t peak() const { return peak_; }

private:
  void *do_allocate(std::size_t bytes, std::size_t alignment) override {
    void *p = heap_allocate(bytes, alignment);
    if (p == nullptr)
      throw std::bad_alloc();
    allocations_++;
    const std::size_t outstanding = outstanding_ += bytes;
    std::size_t largest = largest_;
    while ((bytes > largest) &&
           !largest_.compare_exchange_weak(largest, bytes)) {
    }
    std::size_t peak = peak_;
    while ((outstanding > peak) &&
           !peak_.compare_exchange_weak(peak, outstanding)) {
    }
    return p;
  }
  void do_deallocate(void *p, std::size_t bytes,
                     std::size_t alignment) override {
    outstanding_ -= bytes;
    heap_free(p, alignment);
  }
  [[nodiscard]] bool
  do_is_equal(const std::pmr::memory_resource &other) const noexcept override {
    return this == &other;
  }

  std::atomic<std::size_t> allocations_{0};
  std::atomic<std::size_t> outstanding_{0};
  std::atomic<std::size_t> largest_{0};
  std::atomic<std::size_t> peak_{0};
};

int failures = 0;

void check(bool condition, std::string_view what,
           std::source_location where = std::source_location::current()) {
  if (condition)
    return;
  failures++;
  std::cerr << where.file_name() << ':' << where.line()
            << ": check failed: " << what << '\n';
}

/// The opening job shop reader of spec/1.0/README.md, with its counts
/// bounded by a library constant
constexpr std::string_view jobshop_spec = R"(n: 1..Gecode.max_int
jobs: [n] line {
  m: 0..Gecode.max_int
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
)";

constexpr std::string_view jobshop_input = "2\n2 0 4 1 3\n0\n";

/// The library that binds Gecode.max_int. The library's names and
/// constants are the caller's, on the global heap.
const std::array<iris::Library, 1> &libraries() {
  static const std::array<iris::Library, 1> bound{
      iris::Library("Gecode").constant("max_int", 1000)};
  return bound;
}

/// Read the opening job shop, project it and render its canonical JSON with
/// `memory` as the only heap
void reads_with_resource() {
  CountingResource memory;
  {
    const ForbidGlobalHeap forbid;
    const iris::Spec spec =
        iris::Spec::parse(jobshop_spec, "jobshop.iris", libraries(), memory);
    const iris::Data data = spec.read_text(jobshop_input, "jobs");
    check(data["n"].integer() == 2, "count");
    check(data["jobs"][0]["steps"][1]["duration"].integer() == 3, "nested");
    const iris::Projection durations = data.project("jobs.steps.duration");
    check(durations.int_rows()[0].size() == 2, "projection");
    check(durations.row(1).ints().empty(), "an empty row");
    check(spec.schema().field("jobs").kind() == iris::Kind::Array, "schema");
    const std::pmr::string json = data.canonical_json();
    check(json.get_allocator().resource() == &memory &&
              json.ends_with(R"("steps":[]}]}})"),
          "the canonical JSON in the resource");
  }
  check(forbidden_allocations == 0, "no global allocation");
  check(memory.allocations() > 0, "allocations from the resource");
  check(memory.outstanding() == 0, "all memory returned");
}

/// Read strings, discarded reads, patterns and delimited repetitions with
/// `memory` as the only heap
void reads_strings_with_resource() {
  CountingResource memory;
  {
    const ForbidGlobalHeap forbid;
    const iris::Spec spec = iris::Spec::parse(R"(comment "c"
line "name : {name:word} {_:int}"
_: [until "end"] word
title: line rest
groups: [until blank or eof] line [] int
)",
                                              "strings.iris", {}, memory);
    const iris::Data data =
        spec.read_text("c a comment line that is longer than a short string\n"
                       "name : a-name-longer-than-a-short-string 7\n"
                       "skipped words end\n"
                       "  a title longer than a short string  \n"
                       "1 2\n3\n",
                       "strings");
    check(data["name"].text() == "a-name-longer-than-a-short-string",
          "a captured word");
    check(data["title"].text() == "a title longer than a short string",
          "the rest of a line");
    check(data["groups"].size() == 2 && data["groups"][0].size() == 2,
          "lines until the end");
  }
  check(forbidden_allocations == 0, "no global allocation for strings");
  check(memory.outstanding() == 0, "all memory of strings returned");
}

/// Read sections with keyed rows, absent values and their placeholders,
/// and evaluate presence, flatten and quantifiers, with `memory` as the
/// only heap
void reads_sections_with_resource() {
  CountingResource memory;
  {
    const ForbidGlobalHeap forbid;
    const iris::Spec spec = iris::Spec::parse(R"(stations: [2] {
  sections until "END" {
    optional name: "name" rest
    optional samples: "S" { row: [] int }
  }
}
sections until eof skip other {
  many edges: "e" { u: int, v: int }
  weights: "n" keyed 1..4 of 1..
  labels: "l" keyed 1..2 of word default "a-default-longer-than-a-short-string"
}
known = flatten(weights)
rows = flatten(stations.samples.row)
check all(s in stations where present(s.name): size(s.name) > 0) "unnamed"
check any(w in known: w > 1) "too light"
check size(known) < 1000000000000000000 "a bound longer than a short string"
)",
                                              "sections.iris", {}, memory);
    const iris::Data data = spec.read_text(
        "name a station name longer than a short string\nS 1 2\nEND\nEND\n"
        "e 1 2\nn 4 2\nn 1 2\nx skipped\nl 2 a-label-longer-than-a-short\n",
        "sections");
    check(!data["stations"][1]["name"].present(), "an absent name");
    check(data["known"].size() == 2 && data["rows"].size() == 1,
          "flattened values");
    check(data["labels"][0].text() == "a-default-longer-than-a-short-string",
          "a default string");
    check(data.project("stations.name").optional(), "an optional projection");
  }
  check(forbidden_allocations == 0, "no global allocation for sections");
  check(memory.outstanding() == 0, "all memory of sections returned");
}

/// Read floats, decimals, a packed matrix, keyed rows, a conditional and a
/// required section, with `memory` as the only heap
void reads_routing_with_resource() {
  CountingResource memory;
  {
    const ForbidGlobalHeap forbid;
    const iris::Spec spec = iris::Spec::parse(R"(type P = layouts {
  "FULL_MATRIX_WITH_A_LONG_NAME" => full
  "LOWER_DIAG_ROW_WITH_A_LONG_NAME" => lower diagonal by rows
}
sections until "EOF" {
  n: "DIMENSION :" 2..
  packing: "FORMAT :" P default "FULL_MATRIX_WITH_A_LONG_NAME"
  required when n > 2 weights: after "WEIGHTS" matrix[n, n] float layout packing
  nodes: after "NODES" keyed n by id from 1 line { id: int, x: -1e9..1e9 }
}
tenths: [2] decimal places 1
point: if n == 3 then { x: float } else { x = 0.0 }
total = sum(nodes.x) + point.x
check all(w in tenths: w < 100) "large"
)",
                                              "routing.iris", {}, memory);
    const iris::Data data = spec.read_text(
        "DIMENSION : 3\nFORMAT : LOWER_DIAG_ROW_WITH_A_LONG_NAME\n"
        "WEIGHTS\n0 1.5 0 2 2.5 0\nNODES\n3 1\n1 2.5\n2 -1\nEOF\n"
        "1.5 2.5\n0.25\n",
        "routing");
    check(data["weights"].float_matrix().cells().size() == 9,
          "a packed matrix");
    check(data["nodes"][0]["x"].number() == 2.5, "rows in key order");
    check(data["total"].number() == 2.75, "a float sum");
  }
  check(forbidden_allocations == 0, "no global allocation for routing");
  check(memory.outstanding() == 0, "all memory of routing returned");
}

/// The WCNF reader of spec/1.0/formats.md, with the exact sum of the
/// legacy weights
constexpr std::string_view wcnf_spec = R"(comment "c"
type Weight = 1n..<9223372036854775808n
formula: choice {
  "p" => legacy {
    expect "wcnf"
    vars: 0..
    n: 0..
    top: 1n..
    clauses: [n] {
      weight: Weight
      literals: [until 0] -vars..vars
      hard = weight == top
      check weight <= top "weight above top"
    }
    check sum(c in clauses where !c.hard: c.weight) < top "soft weights reach top"
    total = sum(clauses.weight)
  }
  otherwise => current {
    clauses: [] {
      cost: choice {
        "h" => hard {}
        otherwise => soft { weight: Weight }
      }
      literals: [until 0] int
    }
    check sum(c in clauses where c.cost is soft: c.cost.weight) < 18446744073709551615n "total weight too large"
  }
}
)";

/// Read both WCNF forms with `memory` as the only heap: the bigint texts,
/// sums and variants allocate there, and their accessors allocate nothing
void reads_wcnf_with_resource() {
  CountingResource memory;
  {
    const ForbidGlobalHeap forbid;
    const iris::Spec spec =
        iris::Spec::parse(wcnf_spec, "wcnf.iris", {}, memory);
    const iris::Data legacy =
        spec.read_text("p wcnf 2 2 18446744073709551615\n"
                       "9223372036854775807 -1 0\n9223372036854775807 -2 0\n",
                       "legacy");
    const iris::Data current = spec.read_text("h 1 2 0\n7 -1 0\n", "current");
    const std::size_t before = memory.allocations();
    check(legacy["formula"].tag() == "legacy" &&
              legacy["formula"]["total"].bigint() == "18446744073709551614",
          "the legacy form and its exact sum");
    check(current["formula"]["clauses"][0]["cost"].tag() == "hard" &&
              current["formula"]["clauses"][1]["cost"]["weight"].bigint() ==
                  "7",
          "the current form");
    check(checked_iterators || (memory.allocations() == before),
          "no allocation when accessing");
  }
  check(forbidden_allocations == 0, "no global allocation for WCNF");
  check(memory.outstanding() == 0, "all memory of WCNF returned");
}

/// A large declared count, matrix or keyed count reserves nothing before
/// its elements are read
void allocates_no_declared_count() {
  CountingResource memory;
  const iris::Spec spec = iris::Spec::parse(
      "n: 0..\nxs: [n] int\nys: [0..] word\n", "counts.iris", {}, memory);
  const auto evaluated = spec.try_read_text("1000000000000 1 2", "counts");
  check(!evaluated && evaluated.error().code() == iris::ErrorCode::InputMissing,
        "an evaluated count larger than the input");
  const auto read = spec.try_read_text("0 1000000000000 a b", "counts");
  check(!read && read.error().code() == iris::ErrorCode::InputMissing,
        "a read count larger than the input");
  const iris::Spec matrix = iris::Spec::parse("n: 0..\nxs: matrix[n, n] int\n",
                                              "matrix.iris", {}, memory);
  const auto cells = matrix.try_read_text("1000000 1 2", "matrix");
  check(!cells && cells.error().code() == iris::ErrorCode::InputMissing,
        "matrix dimensions larger than the input");
  // Keyed rows index the keys read, not the slots the count declares
  const iris::Spec keyed = iris::Spec::parse(
      "points: keyed 1000000000 by id from 1 line { id: int, x: int }\n",
      "keyed.iris", {}, memory);
  const auto far = keyed.try_read_text("1000000000 4\n", "keyed");
  check(!far && far.error().code() == iris::ErrorCode::InputMissing &&
            far.error().input_span() && far.error().input_span()->line == 2 &&
            far.error().input_span()->column == 1 &&
            far.error().path() == iris::Path{"points"},
        "a first key at the end of a large count, then no second row");
  check(memory.largest() < 4096, "no allocation for the declared counts");
}

/// Return the most bytes that reading `input` with `source` holds at once
std::size_t read_peak(std::string_view source, const std::string &input) {
  CountingResource memory;
  static_cast<void>(iris::Spec::parse(source, "peak.iris", {}, memory)
                        .read_text(input, "peak"));
  return memory.peak();
}

/// The bounds and counts of a reader are evaluated again for each element
/// and leave nothing behind
void keeps_nothing_of_bounds() {
  std::string input = "9 1\n";
  for (std::size_t i = 0; i < 20000; i++)
    input += "5 ";
  const std::size_t plain =
      read_peak("m: int\nunit: int\nxs: [20000] int\n", input);
  check(read_peak("m: int\nunit: int\nxs: [20000] -m..m\n", input) <
            plain + 4096,
        "the bounds of an element");
  const std::size_t rows =
      read_peak("m: int\nunit: int\nxs: [20000] [1] int\n", input);
  check(read_peak("m: int\nunit: int\nxs: [20000] [unit + 0] int\n", input) <
            rows + 4096,
        "the count of a nested repetition");
}

/// The input of a value that a check reads takes no more memory than an int
void packs_origins() {
  std::string input;
  for (std::size_t i = 0; i < 20000; i++)
    input += "5 ";
  const std::size_t plain = read_peak("xs: [20000] int\n", input);
  const std::size_t checked =
      read_peak("xs: [20000] int\ncheck sum(xs) > 0 \"empty\"\n", input);
  check(checked < (2 * plain) + 4096, "the origins of a checked array");
}

/// The instances of a file of named lines of values
constexpr std::string_view named_spec = R"(instances key name {
  line "{name:word}"
  values: line [] int
}
)";

/// Return a file of `count` named instances of eight values each
std::string named_instances(std::size_t count) {
  std::string input;
  for (std::size_t i = 0; i < count; i++)
    input += "i" + std::to_string(i) + "\n1 2 3 4 5 6 7 8\n";
  return input;
}

/// Return the most bytes that preparing the named spec and selecting
/// `selector` from `input` hold at once
std::size_t selection_peak(const std::string &input,
                           const iris::Selector &selector) {
  CountingResource memory;
  {
    const iris::Spec spec =
        iris::Spec::parse(named_spec, "named.iris", {}, memory);
    const iris::Data data = spec.read_text(input, selector, "named");
    check(data["values"].size() == 8, "the selected instance");
  }
  check(memory.outstanding() == 0, "all memory of a selection returned");
  return memory.peak();
}

/// Selecting one instance holds the prefix, the instance being read and
/// the match, however many instances the file has
void selects_in_bounded_memory() {
  const std::string few = named_instances(10);
  const std::string many = named_instances(20000);
  const std::array selectors{iris::Selector::index(0),
                             iris::Selector::key("i0"),
                             iris::Selector::index(9)};
  for (const iris::Selector &selector : selectors)
    check(selection_peak(few, selector) == selection_peak(many, selector),
          "the same peak for 10 and 20000 instances");
  // A count of instances reserves nothing before they are read
  CountingResource memory;
  const iris::Spec counted = iris::Spec::parse(
      "n: 0..\ninstances n { a: int }\n", "counted.iris", {}, memory);
  const auto claimed = counted.try_catalog_text("1000000000000 1 2", "counted");
  check(!claimed && claimed.error().code() == iris::ErrorCode::InputMissing &&
            claimed.error().instance() == 2,
        "a count of instances larger than the input");
  check(memory.largest() < 4096, "no allocation for a count of instances");
}

/// Read every instance and catalog them with `memory` as the only heap
void reads_instances_with_resource() {
  CountingResource memory;
  const std::string input = named_instances(3);
  {
    const ForbidGlobalHeap forbid;
    const iris::Spec spec =
        iris::Spec::parse(named_spec, "named.iris", {}, memory);
    const iris::Instances all = spec.read_all_text(input, "named");
    check(all.size() == 3 && all[2]["name"].text() == "i2", "every instance");
    const iris::Catalog catalog = spec.catalog_text(input, "named");
    check(catalog.size() == 3 &&
              catalog[1].key() == std::optional{iris::InstanceKey("i1")},
          "every key");
    check(all.canonical_json().get_allocator().resource() == &memory &&
              catalog.canonical_json().get_allocator().resource() == &memory,
          "the canonical JSON of instances and catalogs in the resource");
  }
  check(forbidden_allocations == 0, "no global allocation for instances");
  check(memory.outstanding() == 0, "all memory of instances returned");
}

/// Accessing values allocates nothing, from the resource or elsewhere
void accesses_without_allocating() {
  CountingResource memory;
  const iris::Spec spec =
      iris::Spec::parse(jobshop_spec, "jobshop.iris", libraries(), memory);
  const iris::Data data = spec.read_text(jobshop_input, "jobs");
  const std::size_t before = memory.allocations();
  {
    const ForbidGlobalHeap forbid;
    std::int64_t total = 0;
    for (const iris::Value job : data["jobs"])
      for (const iris::FieldValue field : job.fields())
        if (field.value.kind() == iris::Kind::Int)
          total += field.value.integer();
    check(total == 2, "the step counts");
    check(data.project("jobs.m").ints().size() == 2, "a one-level projection");
  }
  check(forbidden_allocations == 0, "no global allocation when accessing");
  check(checked_iterators || (memory.allocations() == before),
        "no allocation when accessing");
}

/// Reading through handles of every kind, and narrowing through them into
/// an allocator of `memory`, allocates nothing on the global heap
void accesses_handles_without_allocating() {
  CountingResource memory;
  const iris::Spec spec =
      iris::Spec::parse(jobshop_spec, "jobshop.iris", libraries(), memory);
  const iris::Data data = spec.read_text(jobshop_input, "jobs");
  constexpr iris::Field<std::int64_t> n{"n"};
  constexpr iris::Field<std::int64_t, 1> m{"jobs.m"};
  constexpr iris::Field<std::int64_t, 2> durations{"jobs.steps.duration"};
  constexpr iris::Field<iris::Record, 1> jobs{"jobs"};
  constexpr iris::Field<iris::Dynamic, 2> machines{"jobs.steps.machine"};
  const std::size_t before = memory.allocations();
  {
    const ForbidGlobalHeap forbid;
    check(data.get(n) == 2, "a scalar handle");
    check(data.get(n.maybe()) == 2, "a possibly absent handle");
    check(data.get(n.dynamic()).integer() == 2, "a dynamic handle");
    check(data.get(m).size() == 2 && data.get(m)[0] == 2, "a column handle");
    check(data.get(durations)[0][1] == 3, "a rows handle");
    check(data.get(jobs).size() == 2, "a record handle");
    check(data.get(machines)[0].size() == 2 && data.get(machines)[1].empty(),
          "a dynamic rows handle");
    check(data.try_get(durations).has_value(), "try_get");
    check(memory.allocations() == before, "no allocation when reading");
    check(iris::narrow<int>(data, n) == 2, "narrowing a scalar");
    const std::pmr::polymorphic_allocator<int> ints(&memory);
    check(iris::narrow<int>(data, m, ints).size() == 2, "narrowing a column");
    check(iris::narrow<int>(data, durations, ints).size() == 2,
          "narrowing rows");
  }
  check(forbidden_allocations == 0,
        "no global allocation through handles or narrowing");
  // A handle that does not fit makes an AccessError, whose message the
  // global heap holds
  check(!data.try_get(iris::Field<std::string>("n")).has_value(),
        "a handle that does not fit");
}

/// Load a spec and read files with `memory` as the only heap, apart from
/// the C library's FILE objects
void reads_files_with_resource() {
  const std::filesystem::path directory =
      std::filesystem::temp_directory_path() / "iris-memory-test";
  std::filesystem::create_directories(directory);
  const std::filesystem::path spec_path = directory / "jobshop.iris";
  const std::filesystem::path input_path = directory / "jobs.txt";
  std::ofstream(spec_path, std::ios::binary) << jobshop_spec;
  std::ofstream(input_path, std::ios::binary) << jobshop_input;
  const std::filesystem::path missing = directory / "missing.txt";
  CountingResource memory;
  {
    const ForbidGlobalHeap forbid;
    const iris::Spec spec = iris::Spec::load(spec_path, libraries(), memory);
    check(spec.read(input_path)["n"].integer() == 2, "read file");
    check(spec.try_read(input_path).has_value(), "try_read file");
    check(iris::Spec::try_load(spec_path, libraries(), memory).has_value(),
          "try_load");
  }
  check(forbidden_allocations == 0, "no global allocation with files");
  check(memory.outstanding() == 0, "all memory of files returned");
  bool thrown = false;
  try {
    static_cast<void>(iris::Spec::load(missing, libraries(), memory));
  } catch (const std::system_error &) {
    thrown = true;
  }
  check(thrown, "a missing file throws");
  thrown = false;
  {
    const iris::Spec spec = iris::Spec::load(spec_path, libraries(), memory);
    try {
      static_cast<void>(spec.read(missing));
    } catch (const std::system_error &) {
      thrown = true;
    }
  }
  check(thrown, "reading a missing file throws");
  check(memory.outstanding() == 0, "no memory kept by a missing file");
  std::filesystem::remove_all(directory);
}

/// Errors use the global heap, but take nothing from the resource for good
void returns_memory_on_errors() {
  CountingResource memory;
  {
    const auto bad_spec =
        iris::Spec::try_parse("x: int\nlet y = @", "bad", {}, memory);
    check(!bad_spec &&
              (bad_spec.error().code() == iris::ErrorCode::SourceCharacter),
          "preparation error");
    const auto unbound =
        iris::Spec::try_parse(jobshop_spec, "jobshop", {}, memory);
    check(!unbound &&
              (unbound.error().code() == iris::ErrorCode::SourceLibrary),
          "missing library");
    const iris::Spec spec =
        iris::Spec::parse(jobshop_spec, "jobshop", libraries(), memory);
    const auto bad_read = spec.try_read_text("1\n2 0 4 0 3\n", "bad");
    check(!bad_read &&
              (bad_read.error().code() == iris::ErrorCode::CheckFailed),
          "read error");
    bool stopped = false;
    try {
      const iris::Spec rows =
          iris::Spec::parse("n: 0..\nrows: [n] {}\n", "rows", {}, memory);
      [[maybe_unused]] const auto result =
          rows.try_read_text("1000000000000000");
    } catch (const iris::ResourceStop &) {
      stopped = true;
    }
    check(stopped, "a resource stop");
  }
  check(memory.outstanding() == 0, "all memory returned after errors");
}

/// Without a resource, the library allocates from the default resource
void uses_default_resource() {
  CountingResource memory;
  std::pmr::memory_resource *outer = std::pmr::set_default_resource(&memory);
  {
    const ForbidGlobalHeap forbid;
    const iris::Spec spec =
        iris::Spec::parse(jobshop_spec, "<spec>", libraries());
    check(spec.read_text(jobshop_input, "jobs")["n"].integer() == 2,
          "read with the default resource");
  }
  std::pmr::set_default_resource(outer);
  check(forbidden_allocations == 0, "no global allocation by default");
  check(memory.allocations() > 0, "allocations from the default resource");
  check(memory.outstanding() == 0, "default resource memory returned");
}

/// Threads read with one spec and its resource at the same time
void reads_on_threads() {
  CountingResource memory;
  const iris::Spec spec =
      iris::Spec::parse(jobshop_spec, "jobshop", libraries(), memory);
  const std::size_t before = memory.allocations();
  std::atomic<int> reads{0};
  const auto read = [&] {
    const ForbidGlobalHeap forbid;
    for (int k = 0; k < 50; k++)
      if (spec.read_text(jobshop_input, "jobs")["n"].integer() == 2)
        reads++;
  };
  {
    std::jthread a(read);
    std::jthread b(read);
  }
  check(reads == 100, "every read on threads");
  check(forbidden_allocations == 0, "no global allocation on threads");
  check(memory.allocations() > before, "threads allocate from the resource");
}

/// Read with parameters, narrow an optional field through a check and
/// export the data as dzn with `memory` as the only heap
void exports_dzn_with_resource() {
  CountingResource memory;
  {
    const ForbidGlobalHeap forbid;
    const iris::Spec spec = iris::Spec::parse(R"(param k: 1..Gecode.max_int = 2
param label: word = "a-default-longer-than-a-short-string"
metric: word
items: [k] choice {
  "n" => number { x: int }
  "s" => text { name: word }
}
sections until eof {
  required when metric == "E" w: after "W" [k] int
  x: "X" float default 1.5
}
check metric == "E" "explicit"
name = label
)",
                                              "dzn.iris", libraries(), memory);
    iris::Params params(memory);
    params.set("k", "3");
    const iris::Data data = spec.read_text(
        "E\nn 1 s a-name-longer-than-a-short-one n 2\nW\n1 2 3\n", "dzn",
        params);
    check(!data.schema().field("w").optional(), "a narrowed field");
    const std::pmr::string dzn = data.dzn();
    check(dzn.contains("w = [1, 2, 3];") &&
              dzn.contains("name = \"a-default-longer-than-a-short-string\";"),
          "the dzn text");
  }
  check(forbidden_allocations == 0, "no global allocation for dzn");
  check(memory.outstanding() == 0, "all memory of dzn returned");
}

/// dzn is written from the columns: its text is shorter than the column of
/// values, and nothing else grows with the data
void writes_dzn_from_columns() {
  std::string input;
  for (std::size_t i = 0; i < 20000; i++)
    input += "5 ";
  CountingResource memory;
  const iris::Data data =
      iris::Spec::parse("rows: [20000] { x: int, ys: [0] int }\n",
                        "column.iris", {}, memory)
          .read_text(input, "column");
  const std::size_t largest = memory.largest();
  const std::pmr::string dzn = data.dzn();
  check(dzn.contains("rows_x = [5, 5, "), "the column of a record");
  check(memory.largest() == largest, "no list of the values of a column");
}

} // namespace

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
  global_free(p, alignof(std::max_align_t));
}
void operator delete(void *p, std::size_t) noexcept {
  global_free(p, alignof(std::max_align_t));
}
void operator delete(void *p, std::align_val_t alignment) noexcept {
  global_free(p, static_cast<std::size_t>(alignment));
}
void operator delete(void *p, std::size_t,
                     std::align_val_t alignment) noexcept {
  global_free(p, static_cast<std::size_t>(alignment));
}

// NOLINTEND(readability-inconsistent-declaration-parameter-name)

/// Fails every allocation after the first `budget`
class FailingResource : public std::pmr::memory_resource {
public:
  explicit FailingResource(std::size_t budget) : budget_(budget) {}
  [[nodiscard]] std::size_t outstanding() const { return outstanding_; }

private:
  void *do_allocate(std::size_t bytes, std::size_t alignment) override {
    if (budget_ == 0)
      throw std::bad_alloc();
    budget_--;
    void *p = heap_allocate(bytes, alignment);
    if (p == nullptr)
      throw std::bad_alloc();
    outstanding_ += bytes;
    return p;
  }
  void do_deallocate(void *p, std::size_t bytes,
                     std::size_t alignment) override {
    outstanding_ -= bytes;
    heap_free(p, alignment);
  }
  [[nodiscard]] bool
  do_is_equal(const std::pmr::memory_resource &other) const noexcept override {
    return this == &other;
  }

  std::size_t budget_;
  std::size_t outstanding_ = 0;
};

/// Params::set copies arguments that point into the same Params
void sets_params_safely() {
  iris::Params aliased{{"first", "1"}};
  for (int i = 0; i < 8; i++)
    aliased.set("name" + std::to_string(i), aliased.name(0));
  check(aliased.size() == 9 && aliased.get("name7") == "first",
        "set from a name of the same Params");
  aliased.set("first", aliased.name(3));
  check(aliased.get("first") == "name2", "replace from the same Params");
}

/// Params::set leaves the Params unchanged when an allocation fails
void keeps_params_on_failure() {
  // Long strings, so that every set allocates.
  const std::string key(64, 'k');
  const std::string value(64, 'v');
  for (std::size_t budget = 0; budget < 16; budget++) {
    FailingResource memory(budget);
    {
      iris::Params params(memory);
      std::size_t expected = 0;
      for (int i = 0; i < 3; i++) {
        bool failed = false;
        try {
          params.set(key + std::to_string(i), value);
        } catch (const std::bad_alloc &) {
          failed = true;
        }
        if (!failed)
          expected++;
        check(params.size() == expected, "size after a failed set");
        for (std::size_t j = 0; j < params.size(); j++)
          check(params.get(params.name(j)) == value,
                "value after a failed set");
      }
    }
    check(memory.outstanding() == 0, "memory after a failed set");
  }
}

/// Whether moving a container allocates, as it does in a debug MSVC build. It
/// does so in a noexcept constructor, so a failing resource ends the program.
#if defined(_ITERATOR_DEBUG_LEVEL) && (_ITERATOR_DEBUG_LEVEL > 0)
constexpr bool moves_allocate = true;
#else
constexpr bool moves_allocate = false;
#endif

/// Report assertions and aborts on standard error. The debug C runtime on
/// Windows shows them in a dialog, which waits forever without a desktop.
void report_failures_on_stderr() {
#ifdef _WIN32
  // The release C runtime defines both calls as nothing.
  for ([[maybe_unused]] const int kind : {_CRT_WARN, _CRT_ERROR, _CRT_ASSERT}) {
    _CrtSetReportMode(kind, _CRTDBG_MODE_FILE);
    _CrtSetReportFile(kind, _CRTDBG_FILE_STDERR);
  }
  _set_abort_behavior(0, _WRITE_ABORT_MSG | _CALL_REPORTFAULT);
#endif
}

/// Run `step`, naming it first so that a crash or a timeout shows where
void run(std::string_view name, void (*step)()) {
  std::cerr << name << '\n';
  step();
}

int main() {
  report_failures_on_stderr();
  try {
    // The library is the caller's, made before any allocation is forbidden
    static_cast<void>(libraries());
    run("reads_with_resource", reads_with_resource);
    run("reads_strings_with_resource", reads_strings_with_resource);
    run("reads_sections_with_resource", reads_sections_with_resource);
    run("reads_routing_with_resource", reads_routing_with_resource);
    run("reads_wcnf_with_resource", reads_wcnf_with_resource);
    run("allocates_no_declared_count", allocates_no_declared_count);
    run("keeps_nothing_of_bounds", keeps_nothing_of_bounds);
    run("packs_origins", packs_origins);
    run("accesses_without_allocating", accesses_without_allocating);
    run("accesses_handles_without_allocating",
        accesses_handles_without_allocating);
    run("selects_in_bounded_memory", selects_in_bounded_memory);
    run("reads_instances_with_resource", reads_instances_with_resource);
    run("reads_files_with_resource", reads_files_with_resource);
    run("returns_memory_on_errors", returns_memory_on_errors);
    run("uses_default_resource", uses_default_resource);
    run("reads_on_threads", reads_on_threads);
    run("exports_dzn_with_resource", exports_dzn_with_resource);
    run("writes_dzn_from_columns", writes_dzn_from_columns);
    run("sets_params_safely", sets_params_safely);
    if constexpr (!moves_allocate)
      run("keeps_params_on_failure", keeps_params_on_failure);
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
