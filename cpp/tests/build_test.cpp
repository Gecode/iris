// Tests of the spec builder: the text of its productions, a job shop built
// and read through its handles, the builder's own checks with their kinds
// and call sites, handles that fit or do not fit the success schema,
// `required`, locals without handles, handles and data that outlive the
// builder and the spec, narrowing through handles, fields of another
// arm below an array, choice arms that give one field different types, the
// presence of section arms inside a choice arm, and subnormal float literals.

#include <iris/build.hpp>
#include <iris/iris.hpp>

#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <expected>
#include <functional>
#include <iostream>
#include <limits>
#include <optional>
#include <source_location>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>

namespace {

using namespace iris::build;

int failures = 0;

void check(bool condition, std::string_view what,
           std::source_location where = std::source_location::current()) {
  if (condition)
    return;
  failures++;
  std::cerr << where.file_name() << ':' << where.line()
            << ": check failed: " << what << '\n';
}

void check_text(const SpecBuilder &b, std::string_view expected,
                std::source_location where = std::source_location::current()) {
  const std::string text = b.source();
  if (text == expected)
    return;
  failures++;
  std::cerr << where.file_name() << ':' << where.line() << ": printed\n---\n"
            << text << "---\ninstead of\n---\n"
            << expected << "---\n";
}

/// The BuildError that `call` throws, or nothing
std::optional<BuildError> build_error(const std::function<void()> &call) {
  try {
    call();
  } catch (const BuildError &error) {
    return error;
  }
  return std::nullopt;
}

void settings_and_scalar_readers() {
  SpecBuilder b;
  b.format("demo");
  b.comment({"c", "%"});
  b.separators(",");
  auto scale = b.param_or("scale", int_(), 2);
  auto n = b.field("n").read(range({.from = 1}));
  b.field("x").read(range({.from = 0, .below = n}));
  b.field("y").read(range({.to = 0}));
  b.field("z").read(bigint_range({.from = big("1")}));
  b.field("f").read(float_range({.from = -1.5, .to = 1.5}));
  b.field("a").read(range({.from = 0}).subtract(1));
  b.field("d").read(decimal(1).gt(0));
  b.field("k").read(one_of({"a", "b"}).as_indices_from(1));
  b.field("w").line().read(rest());
  b.discard().read(word());
  b.compute("s", n * scale);
  check_text(b, "format \"demo\"\n"
                "comment \"c\" \"%\"\n"
                "separators \",\"\n"
                "param scale: int = 2\n"
                "n: 1..\n"
                "x: 0..<n\n"
                "y: ..0\n"
                "z: 1n..\n"
                "f: -1.5..1.5\n"
                "a: 0.. subtract 1\n"
                "d: decimal places 1 > 0\n"
                "k: one of \"a\" | \"b\" as indices from 1\n"
                "w: line rest\n"
                "_: word\n"
                "s = n * scale\n");
}

void arrays_blocks_sections_and_expressions() {
  SpecBuilder b;
  auto n = b.field("n").read(range({.from = 1}));
  b.let("m", n + 1);
  auto [rows, cells] = b.field("rows").each(n).line().block([&](auto &s1) {
    s1.field("label").read(word());
    auto c = s1.field("cells").each(2).read(range({.from = 0}));
    s1.check(at(c, 0) <= at(c, 1), "ordered");
    return c;
  });
  auto total = b.compute("total", over(rows).sum([&](const auto &r) {
    return at(get(r, cells), 0);
  }));
  auto [w, t] = b.sections(eof()).arms([&](auto &a1) {
    auto word_arm = a1.arm("w", {"W"}).optional().read(word());
    auto int_arm = a1.arm("t", {"T"}).many().read(int_());
    return std::tuple(word_arm, int_arm);
  });
  check_text(b, "n: 1..\n"
                "let m = n + 1\n"
                "rows: [n] line {\n"
                "  label: word\n"
                "  cells: [2] 0..\n"
                "  check cells[0] <= cells[1] \"ordered\"\n"
                "}\n"
                "total = sum(x in rows: x.cells[0])\n"
                "sections until eof {\n"
                "  optional w: \"W\" word\n"
                "  many t: \"T\" int\n"
                "}\n");
  static_assert(std::same_as<decltype(rows), Field<Record, 1>>);
  static_assert(std::same_as<decltype(cells), Field<std::int64_t, 2>>);
  static_assert(std::same_as<decltype(total), Field<std::int64_t>>);
  static_assert(
      std::same_as<decltype(w), Field<std::string, 0, Presence::Maybe>>);
  static_assert(std::same_as<decltype(t), Field<std::int64_t, 1>>);
  const iris::Spec spec = b.build();
  const iris::Data data = spec.read_text("2\na 1 2\nb 3 4\nT 5\nT 6\n");
  check(data.get(total) == 4, "total");
  check(!data.get(w).has_value(), "absent optional arm");
  check(data.get(t).size() == 2 && data.get(t)[1] == 6, "many arm");
  check(data.get(cells)[1][0] == 3, "cells");
  check(rows.path() == "rows" && cells.path() == "rows.cells", "paths");
}

/// The text that the next test builds. Each builder has the test, with the
/// same text.
constexpr std::string_view section_presence = R"(rows: [3] choice {
  line "FULL" => full {
    sections until "END" {
      cap: "CAP" int default 4
      optional name: "NAME" word
      required when cap > 4 why: "WHY" word
      many tags: "TAG" word
      weights: "W" keyed 1..2 of int default 1
      slots: "S" keyed 1..2 of int
      optional tail: after "TAIL" {
        sections until "DONE" {
          limit: "LIMIT" int default 9
        }
      }
    }
    inner: choice {
      line "DEEP" => deep {
        sections until "END" {
          level: "LEVEL" int default 2
        }
      }
      line "FLAT" => flat {}
    }
  }
  line "SHORT" => short {
    sections until "END" {
      cap: "CAP" int default 3
    }
  }
}
)";

template <class T> using MaybeColumn = std::vector<std::optional<T>>;

/// The elements of the column of `field` in `data`, each absent or a value
template <class V>
MaybeColumn<V> column(const iris::Data &data,
                      const Field<V, 1, Presence::Maybe> &field) {
  MaybeColumn<V> values;
  const auto found = data.get(field);
  check(found.has_value(), "the array of rows is present");
  for (std::size_t i = 0; found && i < found->size(); i++) {
    const auto element = (*found)[i];
    values.push_back(element ? std::optional<V>(V(*element)) : std::nullopt);
  }
  return values;
}

/// The rows of `field` in `data`, each absent or a column as above
template <class V>
std::vector<std::optional<MaybeColumn<V>>>
rows(const iris::Data &data, const Field<V, 2, Presence::Maybe> &field) {
  std::vector<std::optional<MaybeColumn<V>>> values;
  const auto found = data.get(field);
  check(found.has_value(), "the array of rows is present");
  for (std::size_t i = 0; found && i < found->size(); i++) {
    const auto row = (*found)[i];
    if (!row) {
      values.push_back(std::nullopt);
      continue;
    }
    MaybeColumn<V> cells;
    for (std::size_t j = 0; j < row->size(); j++) {
      const auto cell = (*row)[j];
      cells.push_back(cell ? std::optional<V>(V(*cell)) : std::nullopt);
    }
    values.emplace_back(std::move(cells));
  }
  return values;
}

void a_section_arm_in_a_choice_arm_is_maybe_with_any_modifier() {
  SpecBuilder b;
  const auto handles = std::get<1>(b.field("rows").each(3).choice([](auto &c) {
    const auto full = c.line("full", [](auto &s) {
      s.pattern(pattern("FULL"));
      const auto arms = s.sections(until("END")).arms([](auto &a) {
        auto cap = a.arm("cap", {"CAP"}).read_or(int_(), 4);
        auto name = a.arm("name", {"NAME"}).optional().read(word());
        auto why = a.arm("why", {"WHY"}).required_when(cap > 4).read(word());
        auto tags = a.arm("tags", {"TAG"}).many().read(word());
        auto weights = a.arm("weights", {"W"}).keyed(1, 2).read_or(int_(), 1);
        auto slots = a.arm("slots", {"S"}).keyed(1, 2).read(int_());
        auto limit =
            std::get<1>(a.arm("tail", {"TAIL"}).optional().after([](auto r) {
              return r.block([](auto &tail) {
                return tail.sections(until("DONE")).arms([](auto &parts) {
                  return parts.arm("limit", {"LIMIT"}).read_or(int_(), 9);
                });
              });
            }));
        return std::tuple(cap, name, why, tags, weights, slots, limit);
      });
      const auto level = std::get<1>(s.field("inner").choice([](auto &i) {
        const auto deep = i.line("deep", [](auto &d) {
          d.pattern(pattern("DEEP"));
          return d.sections(until("END")).arms([](auto &a) {
            return a.arm("level", {"LEVEL"}).read_or(int_(), 2);
          });
        });
        i.line("flat", [](auto &f) { f.pattern(pattern("FLAT")); });
        return deep;
      }));
      return std::tuple_cat(arms, std::tuple(level));
    });
    c.line("short", [](auto &s) {
      s.pattern(pattern("SHORT"));
      s.sections(until("END")).arms([](auto &a) {
        static_cast<void>(a.arm("cap", {"CAP"}).read_or(int_(), 3));
      });
    });
    return full;
  }));
  using Ints = Field<std::int64_t, 1, Presence::Maybe>;
  using IntRows = Field<std::int64_t, 2, Presence::Maybe>;
  using Strings = Field<std::string, 1, Presence::Maybe>;
  using StringRows = Field<std::string, 2, Presence::Maybe>;
  static_assert(std::same_as<std::remove_const_t<decltype(handles)>,
                             std::tuple<Ints, Strings, Strings, StringRows,
                                        IntRows, IntRows, Ints, Ints>>);
  const auto &[some_cap, name, why, tags, weights, slots, limit, level] =
      handles;
  // Every arm of `rows` has a cap.
  const Field<std::int64_t, 1> cap = b.required(some_cap);
  check_text(b, section_presence);
  const iris::Data data = b.build().read_text(
      "FULL\nCAP 5\nWHY big\nTAG a\nW 2 7\nS 1 8\nTAIL\nDONE\nEND\nDEEP\n"
      "END\nSHORT\nEND\nFULL\nEND\nFLAT\n");
  const auto caps = data.get(cap);
  check(caps.size() == 3 && caps[0] == 5 && caps[1] == 3 && caps[2] == 4,
        "cap");
  const auto none = std::nullopt;
  using Column = MaybeColumn<std::int64_t>;
  using Words = MaybeColumn<std::string>;
  check(column(data, name) == Words{none, none, none}, "optional");
  check(column(data, why) == Words{"big", none, none}, "required when");
  check(column(data, limit) == Column{9, none, none}, "limit");
  check(column(data, level) == Column{2, none, none}, "level");
  check(rows(data, tags) ==
            std::vector<std::optional<Words>>{Words{"a"}, none, Words{}},
        "many");
  check(rows(data, weights) == std::vector<std::optional<Column>>{Column{1, 7},
                                                                  none,
                                                                  Column{1, 1}},
        "keyed with a default");
  check(rows(data, slots) ==
            std::vector<std::optional<Column>>{Column{8, none}, none,
                                               Column{none, none}},
        "keyed");
}

void arms_that_read_the_rest_of_the_label_line() {
  SpecBuilder b;
  const auto pair =
      b.define_type("Pair", [](auto r) { return r.each(2).read(int_()); });
  auto [size, w, slot, row] = b.sections(eof()).arms([&](auto &a) {
    auto sizes = a.arm("size", {"SIZE"}).inline_([](auto r) {
      return r.each(2).read(int_());
    });
    auto boxes = a.arm("boxes", {"BOX"}).many().inline_([](auto r) {
      return r.open().block([](auto &s) { return s.field("w").read(int_()); });
    });
    a.arm("move", {"MOVE"}).optional().inline_([](auto r) {
      return r.choice([](auto &c) {
        c.token("go", [](auto &s) { s.pattern(pattern("go")); });
      });
    });
    a.arm("title", {"TITLE"}).optional().read(raw());
    auto slots = a.arm("slot", {"SLOT"}).keyed(1, 2).read(ty(pair));
    auto rows = a.arm("row", {"ROW"}).keyed(1, 2).inline_([](auto r) {
      return r.each(2).read(int_());
    });
    a.discard({"SKIP"}).inline_([](auto r) { return r.each(2).read(int_()); });
    a.discard({"NOTE"}).many().after(
        [](auto r) { return r.line().read(rest()); });
    a.discard({"OLD"}).keyed(1, 2).read(int_());
    a.discard({"OLDER"}).keyed(1, 2).read_or(int_(), 0);
    a.discard({"OLDEST"}).keyed(1, 2).inline_([](auto r) {
      return r.each(2).read(int_());
    });
    a.discard({"LAST"}).keyed(1, 2).block(
        [](auto &s) { s.field("x").read(int_()); });
    return std::tuple(sizes, boxes.second, slots, rows);
  });
  check_text(b, R"(type Pair = [2] int
sections until eof {
  size: "SIZE" [2] int
  many boxes: "BOX" [] {
    w: int
  }
  optional move: "MOVE" choice {
    "go" => go {}
  }
  optional title: "TITLE" raw
  slot: "SLOT" keyed 1..2 of Pair
  row: "ROW" keyed 1..2 of [2] int
  _: "SKIP" [2] int
  many _: after "NOTE" line rest
  _: "OLD" keyed 1..2 of int
  _: "OLDER" keyed 1..2 of int default 0
  _: "OLDEST" keyed 1..2 of [2] int
  _: "LAST" keyed 1..2 of {
    x: int
  }
}
)");
  const iris::Data data = b.build().read_text(
      "SIZE 3 4\nBOX 1 2\nBOX\nSLOT 2 5 6\nROW 1 7 8\nSKIP 1 2\nNOTE\nno\n"
      "OLD 1 5\nOLDEST 1 2 3\nLAST 2 4\n");
  check(data.get(size)[1] == 4, "an inline array");
  check(data.get(w).size() == 2 && data.get(w)[0][1] == 2 &&
            data.get(w)[1].empty(),
        "a block below an inline array");
  const auto slots = data.get(slot);
  check(slots && slots->size() == 2, "a keyed arm of records");
  if (slots) {
    const auto second = (*slots)[1];
    check(!(*slots)[0] && second && (*second)[1] == 6,
          "a named reader in a keyed arm");
  }
  const auto rows = data.get(row);
  check(rows && rows->size() == 2, "a keyed arm of arrays");
  if (rows) {
    const auto first = (*rows)[0];
    check(first && (*first)[0] == 7 && !(*rows)[1], "an array in a keyed arm");
  }
}

void a_capture_reader_is_escaped_inside_its_pattern() {
  SpecBuilder b;
  auto x = b.capture("x", one_of({"a", "b\\c"}));
  b.line(pattern("{} \"{}", x, discard_capture(one_of({"q"}))));
  check_text(b, R"(line "{x:one of \"a\" | \"b\\\\c\"} \"{_:one of \"q\"}"
)");
  const iris::Data data = b.build().read_text("b\\c \"q\n");
  check(data.get(x) == "b\\c", "escaped capture");
}

void a_count_named_key_keeps_its_parentheses() {
  SpecBuilder b;
  auto key = b.field("key").read(int_());
  b.instances([&](auto &i) {
    i.count(key);
    i.field("x").read(int_());
  });
  check_text(b, "key: int\n"
                "instances (key) {\n"
                "  x: int\n"
                "}\n");
}

void a_binder_over_a_projected_field_starts_its_paths_at_its_elements() {
  SpecBuilder b;
  auto n = b.field("n").read(int_());
  auto [jobs, inner] = b.field("jobs").each(n).block([&](auto &job) {
    return job.field("steps").each(n).block(
        [&](auto &step) { return step.field("machine").read(int_()); });
  });
  auto [steps, machine] = inner;
  b.check(over(jobs).named("job").all([&](const auto &job) {
    return over(get(job, steps)).named("step").all([&](const auto &step) {
      return get(step, machine) < n;
    });
  }),
          "machine");
  check_text(b, "n: int\n"
                "jobs: [n] {\n"
                "  steps: [n] {\n"
                "    machine: int\n"
                "  }\n"
                "}\n"
                "check all(job in jobs: all(step in job.steps: "
                "step.machine < n)) \"machine\"\n");
  const iris::Data data = b.build().read_text("2\n0 1\n1 0\n");
  check(data.get(machine)[1][0] == 1, "machines");
}

/// The job shop of the C++ section of docs/builders.md, as written there
void the_job_shop_of_the_guide() {
  SpecBuilder b;
  b.comment({"#", "+++"});
  b.ignore_blank_lines();
  auto handles = b.instances([&](auto &i) {
    auto n_jobs = i.capture("n_jobs", range({.from = 1}));
    auto n_machines = i.capture("n_machines", range({.from = 1}));
    auto header =
        i.sections(until(pattern("{} {}", n_jobs, n_machines))).skip_other();
    auto name = header.arms([&](auto &a) {
      return a.arm("name", {"instance"}).optional().read(word());
    });
    // block returns the record's handle and the lambda's value.
    auto steps =
        std::get<1>(i.field("jobs").each(n_jobs).line().block([&](auto &job) {
          auto fields = std::get<1>(
              job.field("steps").each(n_machines).block([&](auto &step) {
                auto machine = step.field("machine").read(
                    range({.from = 0, .below = n_machines}));
                auto duration = step.field("duration").read(range({.from = 0}));
                return std::tuple(machine, duration);
              }));
          job.check(distinct(std::get<0>(fields)),
                    "a job uses a machine twice");
          return fields;
        }));
    i.key(name);
    auto [machine, duration] = steps;
    return std::tuple(name, n_jobs, n_machines, machine, duration);
  });
  auto [name, n_jobs, n_machines, machine, duration] = handles;
  check_text(b, R"(comment "#" "+++"
ignore blank lines
instances key name {
  sections until "{n_jobs:1..} {n_machines:1..}" skip other {
    optional name: "instance" word
  }
  jobs: [n_jobs] line {
    steps: [n_machines] {
      machine: 0..<n_machines
      duration: 0..
    }
    check distinct(steps.machine) "a job uses a machine twice"
  }
}
)");
  const iris::Spec spec = b.build();
  const iris::Data data = spec.read_text(
      "instance a\n1 1\n0 5\n\ninstance b\n2 2\n0 1 1 2\n1 3 0 4\n",
      iris::Selector::key("b"));
  check(data.get(n_jobs) == 2 && data.get(n_machines) == 2, "sizes");
  const auto first_job = data.get(machine)[0];
  check(first_job.size() == 2 && first_job[0] == 0 && first_job[1] == 1,
        "first job");
  check(data.get(duration)[1][1] == 4, "durations");
  const std::optional<std::string_view> label = data.get(name);
  check(label == "b", "key");
}

/// The handles of a job shop, built in a function so that the builder and
/// the spec end before the handles are used
struct JobShop {
  Field<std::int64_t> n;
  Field<std::int64_t, 2> machine;
  Field<std::int64_t, 2> duration;
};

std::pair<iris::Data, JobShop> read_job_shop(std::string_view input) {
  SpecBuilder b;
  auto n = b.field("n").read(range({.from = 1}));
  auto [jobs, steps] = b.field("jobs").each(n).line().block([&](auto &s1) {
    auto m = s1.field("m").read(range({.from = 0}));
    return s1.field("steps").each(m).block([&](auto &s2) {
      auto machine = s2.field("machine").read(range({.from = 0}));
      auto duration = s2.field("duration").read(range({.from = 0}));
      return std::tuple(machine, duration);
    });
  });
  static_cast<void>(jobs);
  auto [step_records, fields] = steps;
  static_cast<void>(step_records);
  auto [machine, duration] = fields;
  iris::Data data = b.build().read_text(input);
  return {std::move(data), JobShop{n, machine, duration}};
}

void handles_and_data_outlive_the_builder_and_the_spec() {
  auto [data, handles] = read_job_shop("2\n2 0 3 1 2\n1 1 4\n");
  check(data.get(handles.n) == 2, "n");
  const auto machines = data.get(handles.machine);
  check(machines.size() == 2 && machines[0].size() == 2 &&
            machines[1].size() == 1,
        "rows of machines");
  check(machines[0][1] == 1 && machines[1][0] == 1, "machines");
  check(handles.duration.path() == "jobs.steps.duration", "builder path");
  // A written-out handle with the same path reads the same.
  constexpr iris::Field<std::int64_t, 2> written{"jobs.steps.duration"};
  check(data.get(written)[0][0] == data.get(handles.duration)[0][0],
        "written-out handle");
}

void narrowing_through_handles() {
  auto [data, handles] = read_job_shop("2\n2 0 3 1 300\n1 1 4\n");
  const std::vector<int> machines =
      iris::narrow<int>(data.get(handles.machine));
  check(machines == std::vector<int>{0, 1, 1}, "narrowed rows");
  try {
    static_cast<void>(iris::narrow<std::int8_t>(data.get(handles.duration)));
    check(false, "300 fits no int8");
  } catch (const iris::NarrowingError &error) {
    check(error.value() == 300, "the value that does not fit");
    check(std::vector<std::size_t>(error.indices().begin(),
                                   error.indices().end()) ==
              std::vector<std::size_t>{0, 1},
          "row and column of the value");
  }
  const std::vector<int> first =
      iris::narrow<int>(data.get(handles.machine)[0]);
  check(first == std::vector<int>{0, 1}, "narrowed column");
}

void a_handle_must_fit_the_data() {
  auto [data, handles] = read_job_shop("1\n1 0 3\n");
  constexpr iris::Field<double> wrong_type{"n"};
  constexpr iris::Field<std::int64_t, 1> wrong_depth{"jobs.steps.machine"};
  constexpr iris::Field<std::int64_t> missing{"nothing"};
  check(!data.try_get(wrong_type).has_value(), "a float handle of an int");
  check(!data.try_get(wrong_depth).has_value(), "a handle of another depth");
  check(!data.try_get(missing).has_value(), "a handle of no field");
  check(data.try_get(handles.n).has_value(), "the handle of the field");
  // A Maybe handle reads a required field too.
  check(data.get(handles.n.maybe()) == std::optional<std::int64_t>(1),
        "maybe of required");
  // A dynamic handle leaves the value type to the data.
  check(data.get(handles.n.dynamic()).integer() == 1, "dynamic of int");
}

void a_field_of_another_arm_is_absent_below_an_array() {
  const iris::Spec spec =
      iris::Spec::parse("shape: choice {\n"
                        "  \"a\" => listed { items: [2] { x: int } }\n"
                        "  otherwise => counted { items: [2] { y: int } }\n"
                        "}\n");
  constexpr iris::Field<std::int64_t, 1, iris::Presence::Maybe> y{
      "shape.items.y"};
  constexpr iris::Field<std::int64_t, iris::dynamic_depth,
                        iris::Presence::Maybe>
      dynamic_y{"shape.items.y"};
  // The elements of the listed arm lack `y`, so each position is absent.
  const iris::Data listed = spec.read_text("a\n1\n2\n");
  const auto absent = listed.get(y);
  check(absent && absent->size() == 2 && !(*absent)[0] && !(*absent)[1],
        "absent below the array of another arm");
  const auto positions = listed.get(dynamic_y);
  const auto first = positions[0];
  const auto second = positions[1];
  check(positions.size() == 2 && first && first->absent() && second &&
            second->absent(),
        "absent dynamic positions");
  const iris::Data counted = spec.read_text("3\n4\n");
  const auto values = counted.get(y);
  check(values && (*values)[0] == 3 && (*values)[1] == 4,
        "the values of the selected arm");
}

void arms_of_different_value_types_read_through_a_dynamic_handle() {
  SpecBuilder b;
  const auto handles = std::get<1>(b.field("t").choice([](auto &c) {
    const auto first = c.token("a", [](auto &s) {
      s.pattern(pattern("a"));
      auto y = s.field("y").read(int_());
      // The handle keeps the type of its own arm in expressions.
      s.check(y > 0, "positive");
      return y;
    });
    const auto second = c.token("b", [](auto &s) {
      s.pattern(pattern("b"));
      auto y = s.field("y").read(float_());
      s.check(y > 0.0, "positive");
      return y;
    });
    return std::pair(first, second);
  }));
  const Field<std::int64_t, 0, Presence::Maybe> of_a = handles.first;
  const Field<double, 0, Presence::Maybe> of_b = handles.second;
  check_text(b, "t: choice {\n"
                "  \"a\" => a {\n"
                "    y: int\n"
                "    check y > 0 \"positive\"\n"
                "  }\n"
                "  \"b\" => b {\n"
                "    y: float\n"
                "    check y > 0.0 \"positive\"\n"
                "  }\n"
                "}\n");
  const iris::Spec spec = b.build();
  const iris::Data first = spec.read_text("a 3");
  const iris::Data second = spec.read_text("b 2.5");
  for (const auto y : {of_a.dynamic(), of_b.dynamic()}) {
    const auto an_int = first.get(y);
    const auto a_float = second.get(y);
    check(an_int && an_int->integer() == 3, "the int of the first arm");
    check(a_float && a_float->number() == 2.5, "the float of the second arm");
  }
  // Neither static type holds for both arms.
  check(!first.try_get(of_a).has_value(), "an int handle of both arms");
  check(!second.try_get(of_b).has_value(), "a float handle of both arms");
}

void arms_of_different_depths_read_through_a_handle_of_any_depth() {
  SpecBuilder b;
  const auto handles = std::get<1>(b.field("t").each(2).choice([](auto &c) {
    const auto first = c.token("a", [](auto &s) {
      s.pattern(pattern("a"));
      return s.field("y").read(int_());
    });
    const auto second = c.token("b", [](auto &s) {
      s.pattern(pattern("b"));
      return s.field("y").each(2).read(int_());
    });
    return std::pair(first, second);
  }));
  const Field<std::int64_t, 1, Presence::Maybe> of_a = handles.first;
  const Field<std::int64_t, 2, Presence::Maybe> of_b = handles.second;
  const iris::Data data = b.build().read_text("b 5 6 a 3");
  for (const auto y : {of_a.any_depth(), of_b.any_depth()}) {
    const auto positions = data.get(y);
    check(positions.size() == 2, "one position for each element");
    const auto row = positions[0];
    const auto value = positions[1];
    check(row && row->size() == 2, "the array of the deeper arm");
    const auto element = row ? (*row)[1] : std::nullopt;
    check(element && element->value() == 6, "an element of the deeper arm");
    check(value && value->value() == 3, "the value of the other arm");
  }
  check(!data.try_get(of_a).has_value(), "a handle of one arm's depth");
}

void a_field_below_a_record_of_one_arm_is_absent_in_the_other() {
  SpecBuilder b;
  const auto handles = std::get<1>(b.field("t").choice([](auto &c) {
    c.token("a", [](auto &s) {
      s.pattern(pattern("a"));
      static_cast<void>(s.field("y").read(int_()));
    });
    return c.token("b", [](auto &s) {
      s.pattern(pattern("b"));
      return s.field("y").block(
          [](auto &r) { return r.field("z").read(int_()); });
    });
  }));
  const Field<Record, 0, Presence::Maybe> y = std::get<0>(handles);
  const Field<std::int64_t, 0, Presence::Maybe> z = std::get<1>(handles);
  const iris::Spec spec = b.build();
  const iris::Data first = spec.read_text("a 3");
  const iris::Data second = spec.read_text("b 4");
  check(!first.get(z), "absent below an int");
  check(second.get(z) == 4, "the field of the record");
  const auto an_int = first.get(y.dynamic());
  const auto a_record = second.get(y.dynamic());
  check(an_int && an_int->integer() == 3, "the int of the first arm");
  check(a_record && a_record->kind() == iris::Kind::Record,
        "the record of the second arm");
}

void a_field_of_an_arm_that_a_check_rules_out_builds() {
  SpecBuilder b;
  const auto [t, y] = b.field("t").choice([](auto &c) {
    c.token("a", [](auto &s) {
      s.pattern(pattern("a"));
      static_cast<void>(s.field("y").read(float_()));
    });
    return c.token("b", [](auto &s) {
      s.pattern(pattern("b"));
      return s.field("y").read(int_());
    });
  });
  b.check(is(t, "b"), "only b");
  auto present = b.required(y);
  check(b.build().read_text("b 4").get(present) == 4, "the arm that is left");
}

void a_handle_that_does_not_fit_its_own_arm_is_a_handle_error() {
  // The other arm has the depth that the handle claims.
  SpecBuilder b;
  std::uint_least32_t line = 0;
  b.field("t").choice([&](auto &c) {
    c.token("a", [&](auto &s) {
      s.pattern(pattern("a"));
      static_cast<void>(s.field("y").read(int_()));
    });
    c.token("b", [&](auto &s) {
      s.pattern(pattern("b"));
      auto xs = s.field("xs").each(2).read(int_());
      line = std::source_location::current().line() + 1;
      static_cast<void>(s.compute("y", expr(xs)));
    });
  });
  const auto error = build_error([&] { static_cast<void>(b.build()); });
  check(error && error->kind() == BuildErrorKind::Handle &&
            error->call_site() && error->call_site()->line() == line,
        "a handle of another arm's depth");
}

void required_narrows_presence() {
  SpecBuilder b;
  auto w = b.sections(eof()).arms(
      [&](auto &a1) { return a1.arm("w", {"W"}).optional().read(word()); });
  auto present = b.required(w);
  static_assert(std::same_as<decltype(present), Field<std::string>>);
  // The success schema leaves `w` optional, so build() rejects the claim.
  const auto error = build_error([&] { static_cast<void>(b.build()); });
  check(error && error->kind() == BuildErrorKind::Presence,
        "required of an optional field");
}

void locals_have_no_handle_and_no_entry() {
  SpecBuilder b;
  auto n = b.field("n").read(int_());
  auto twice = b.let("twice", n * 2);
  auto shown = b.compute("shown", twice + 1);
  const iris::Data data = b.build().read_text("3");
  check(data.get(shown) == 7, "a computed field of a local");
  constexpr iris::Field<std::int64_t> local{"twice"};
  check(!data.try_get(local).has_value(), "a local is no field");
}

void subnormal_floats_build_and_read_back() {
  SpecBuilder b;
  const double tiny = std::numeric_limits<double>::denorm_min();
  auto t = b.compute("t", Expr<double>(tiny));
  auto u = b.compute("u", Expr<double>(-tiny * 3));
  check_text(b, "t = 5e-324\n"
                "u = -1.5e-323\n");
  const iris::Data data = b.build().read_text("");
  check(data.get(t) == tiny, "the smallest subnormal reads back");
  check(data.get(u) == -tiny * 3, "a negative subnormal reads back");
}

void builder_checks() {
  // A statement in a block that is not the innermost open one.
  {
    SpecBuilder b;
    const auto error = build_error([&] {
      static_cast<void>(b.field("xs").each(2).block([&](auto &s1) {
        static_cast<void>(b.field("y").read(int_()));
        return s1.field("v").read(int_());
      }));
      static_cast<void>(b.build());
    });
    check(error && error->kind() == BuildErrorKind::Scope, "scope");
  }
  // A handle of another builder. The builder records each failure where it
  // happens and build() reports the first.
  {
    SpecBuilder other;
    auto x = other.field("x").read(int_());
    SpecBuilder b;
    const std::source_location site = std::source_location::current();
    static_cast<void>(b.compute("y", x + 1));
    const auto error = build_error([&] { static_cast<void>(b.build()); });
    check(error && error->kind() == BuildErrorKind::Provenance, "provenance");
    check(error && error->call_site() &&
              error->call_site()->line() == site.line() + 1,
          "the call site of the statement");
  }
  // A name that has no spelling in Iris text.
  {
    SpecBuilder b;
    static_cast<void>(b.field("a b").read(int_()));
    const auto error = build_error([&] { static_cast<void>(b.build()); });
    check(error && error->kind() == BuildErrorKind::Printable, "printable");
  }
  // A bigint sentinel is digits, so its text cannot add a statement.
  {
    SpecBuilder b;
    static_cast<void>(
        b.field("x").until_bigint("0n] int\ny: [1").read(bigint()));
    const auto error = build_error([&] { static_cast<void>(b.build()); });
    check(error && error->kind() == BuildErrorKind::Printable, "a sentinel");
  }
  // Every function that takes a name refuses text that is not one, so no
  // text can add statements to the spec.
  {
    using Use = void (*)(SpecBuilder &, std::string_view);
    const std::array<Use, 7> uses{
        [](SpecBuilder &b, std::string_view text) {
          b.check(name(text) >= 0, "x");
        },
        [](SpecBuilder &b, std::string_view text) {
          b.check(library<std::int64_t>(text, "max_int") >= 0, "x");
        },
        [](SpecBuilder &b, std::string_view text) {
          b.check(library<std::int64_t>("Gecode", text) >= 0, "x");
        },
        [](SpecBuilder &b, std::string_view text) {
          auto xs = b.field("xs").each(2).read(int_());
          b.check(over(xs).named(text).all([](auto x) { return x > 0; }), "x");
        },
        [](SpecBuilder &b, std::string_view text) {
          auto shape = b.field("shape").choice([](auto &c) {
            c.token("circle", [](auto &s) { s.pattern(pattern("circle")); });
          });
          b.check(is(shape, text), "x");
        },
        [](SpecBuilder &b, std::string_view text) {
          auto shape = b.field("shape").block(
              [](auto &s) { static_cast<void>(s.field("r").read(int_())); });
          b.check(member(shape, text) >= 0, "x");
        },
        [](SpecBuilder &b, std::string_view text) {
          static_cast<void>(b.field("rows").keyed(2, text, 1, [](auto &row) {
            static_cast<void>(row.field("id").read(int_()));
          }));
        },
    };
    for (const Use use : uses) {
      for (const std::string_view text :
           {"0 \"m\"\nextra: int\ncheck true", "_", "a b", "a.b", ""}) {
        SpecBuilder b;
        use(b, text);
        const auto error = build_error([&] { static_cast<void>(b.build()); });
        // A path of members is several names.
        check((text == "a.b" && (use == uses[5])) ||
                  (error && error->kind() == BuildErrorKind::Printable),
              "text that is not a name");
      }
      SpecBuilder b;
      use(b, "id");
      const auto error = build_error([&] { static_cast<void>(b.build()); });
      check(!error || error->kind() != BuildErrorKind::Printable, "a name");
    }
  }
  // A capture that no line binds.
  {
    SpecBuilder b;
    static_cast<void>(b.capture("a", int_()));
    const auto error = build_error([&] { static_cast<void>(b.build()); });
    check(error && error->kind() == BuildErrorKind::Reference,
          "unbound capture");
  }
  // Text the language rejects names the statement and the line.
  {
    SpecBuilder b;
    auto n = b.field("n").read(int_());
    const std::source_location site = std::source_location::current();
    static_cast<void>(b.field("n").read(int_()));
    const auto error = build_error([&] { static_cast<void>(b.build()); });
    check(error && error->kind() == BuildErrorKind::Language, "language");
    check(error && error->error().has_value(), "the language error");
    check(error && error->call_site() &&
              error->call_site()->line() == site.line() + 1,
          "the call site of the duplicate");
    check(error && error->emitted_line() &&
              error->emitted_line()->second == "n: int",
          "the emitted line");
    static_cast<void>(n);
    const auto tried = b.try_build();
    check(!tried && tried.error().kind() == BuildErrorKind::Language,
          "try_build");
  }
}

void read_errors_name_the_statement() {
  SpecBuilder b;
  auto n = b.field("n").read(int_());
  const std::source_location site = std::source_location::current();
  b.check(n > 0, "positive");
  const iris::Spec spec = b.build();
  try {
    static_cast<void>(spec.read_text("0"));
    check(false, "the check fails");
  } catch (const iris::Error &error) {
    check(error.call_site() && error.call_site()->line() == site.line() + 1,
          "the call site of the check");
  }
  // A spec parsed from text has no call sites.
  const iris::Spec text = iris::Spec::parse(b.source());
  try {
    static_cast<void>(text.read_text("0"));
  } catch (const iris::Error &error) {
    check(!error.call_site(), "no call site without a builder");
  }
}

} // namespace

int main() {
  try {
    settings_and_scalar_readers();
    a_section_arm_in_a_choice_arm_is_maybe_with_any_modifier();
    arms_that_read_the_rest_of_the_label_line();
    a_capture_reader_is_escaped_inside_its_pattern();
    a_count_named_key_keeps_its_parentheses();
    a_binder_over_a_projected_field_starts_its_paths_at_its_elements();
    the_job_shop_of_the_guide();
    arrays_blocks_sections_and_expressions();
    handles_and_data_outlive_the_builder_and_the_spec();
    narrowing_through_handles();
    a_handle_must_fit_the_data();
    a_field_of_another_arm_is_absent_below_an_array();
    arms_of_different_value_types_read_through_a_dynamic_handle();
    arms_of_different_depths_read_through_a_handle_of_any_depth();
    a_field_below_a_record_of_one_arm_is_absent_in_the_other();
    a_field_of_an_arm_that_a_check_rules_out_builds();
    a_handle_that_does_not_fit_its_own_arm_is_a_handle_error();
    required_narrows_presence();
    locals_have_no_handle_and_no_entry();
    subnormal_floats_build_and_read_back();
    builder_checks();
    read_errors_name_the_statement();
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
