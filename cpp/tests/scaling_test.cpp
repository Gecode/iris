// Preparing a reader spec and finding headers and branches in its input stay
// near linear in the size of the reader spec, and the indexes that make it so
// keep the first error, the first match and what facts guarantee.

#include <iris/iris.hpp>

#include <algorithm>
#include <array>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <ctime>
#include <exception>
#include <iostream>
#include <optional>
#include <source_location>
#include <string>
#include <string_view>
#include <vector>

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

/// `count` pieces, each `piece` with every `#` replaced by its number and every
/// `@` by the next, and followed by `end`
std::string repeat(std::size_t count, std::string_view piece,
                   std::string_view end = "\n") {
  std::string out;
  for (std::size_t i = 0; i < count; i++) {
    for (const char c : piece) {
      if (c == '#')
        out += std::to_string(i);
      else if (c == '@')
        out += std::to_string(i + 1);
      else
        out += c;
    }
    out += end;
  }
  return out;
}

/// A form of reader spec that grows with a size, and an input it reads
struct Family {
  std::string_view name;
  std::string (*spec)(std::size_t size);
  std::string (*input)(std::size_t size) = nullptr;
};

/// The forms whose preparation once tested each earlier declaration
constexpr std::array prepared{
    Family{"arms",
           [](std::size_t n) {
             return "sections until eof {\n" + repeat(n, "a#: \"L#\" int") +
                    "}\n";
           }},
    Family{"arms that use an earlier arm",
           [](std::size_t n) {
             return "sections until eof {\na: \"L\" int\n" +
                    repeat(n, "a#: \"L#\" 0..a") + "}\n";
           }},
    Family{"labels",
           [](std::size_t n) {
             return "sections until eof { many a: " +
                    repeat(n, "\"L#\"", " | ") + "\"L\" int }\n";
           }},
    Family{"branches",
           [](std::size_t n) {
             return "c: choice {\n" + repeat(n, "\"q#\" => t# { v: int }") +
                    "}\n";
           }},
    Family{"branches that checks name",
           [](std::size_t n) {
             return "c: choice {\n" + repeat(n, "\"q#\" => t# { v#: int }") +
                    "}\n" +
                    repeat(n, "check c is t# || present(c.v#) || true \"m\"");
           }},
    Family{"fields that later statements use",
           [](std::size_t n) {
             return repeat(n, "a#: int") + repeat(n, "b# = a#");
           }},
    Family{"fields of a record",
           [](std::size_t n) {
             return "r: {\n" + repeat(n, "a#: int") + "}\n" +
                    repeat(n, "b# = r.a#");
           }},
    Family{"named tests",
           [](std::size_t n) {
             return "k: int\n" + repeat(n, "let b# = k == #") +
                    repeat(n, "check !b# \"m\"");
           }},
    Family{"types",
           [](std::size_t n) {
             return repeat(n, "type T# = 0..#") + repeat(n, "a#: T#");
           }},
    Family{"arms that a condition requires",
           [](std::size_t n) {
             return "k: int\nsections until eof {\n" +
                    repeat(n, "required when k == # a#: \"L#\" int") + "}\n" +
                    repeat(n, "check k != # \"m\"");
           }},
    Family{"arms that a bound requires",
           [](std::size_t n) {
             return "k: int\nsections until eof {\n" +
                    repeat(n, "required when k > # a#: \"L#\" int") + "}\n" +
                    repeat(n, "check k > # \"m\"");
           }},
    Family{"fields that checks find present",
           [](std::size_t n) {
             return "sections until eof {\n" +
                    repeat(n, "optional a#: \"L#\" int") +
                    repeat(n, "required when present(a#) b#: \"M#\" int") +
                    "}\n" + repeat(n, "check present(a#) \"m\"") +
                    repeat(n, "c# = b#");
           }},
    Family{"arms that the arm before requires",
           [](std::size_t n) {
             return "sections until eof {\noptional a0: \"L\" int\n" +
                    repeat(n, "required when present(a#) a@: \"L#\" int") +
                    "}\ncheck present(a0) \"m\"\n";
           }},
    Family{"named tests of arms that they require",
           [](std::size_t n) {
             return "sections until \"E\" { optional a0: \"L\" int }\nlet t0 = "
                    "present(a0)\n" +
                    repeat(n, "sections until \"E\" { required when t# a@: "
                              "\"L\" int }\nlet t@ = present(a@)") +
                    "check t0 \"m\"\n";
           }},
    Family{"elements that a literal index selects",
           [](std::size_t n) {
             return "rows: [9] { sections until \".\" { optional x: \"x\" int "
                    "} }\n" +
                    repeat(n, "c# = rows[#].x") +
                    repeat(n, "check present(rows[#].x) \"m\"") +
                    "sections until eof {\n" +
                    repeat(n,
                           "required when present(rows[#].x) a#: \"L#\" int") +
                    "}\n";
           }},
    Family{"copies of one element",
           [](std::size_t n) {
             return "rows: [9] { sections until \".\" { optional x: \"x\" int "
                    "} }\n" +
                    repeat(n, "c# = rows[0].x\ncheck present(rows[0].x) \"m\"");
           }},
    Family{"computed fields through a checked projection",
           [](std::size_t n) {
             return "rows: [2] { sections until \".\" { optional x: \"x\" int "
                    "} }\nr0 = rows\n" +
                    repeat(n, "c# = r0.x") +
                    "check all(r in rows: present(r.x)) \"m\"\n";
           }},
    Family{"a member of many arms",
           [](std::size_t n) {
             return "v: choice {\n" + repeat(n, "\"a#\" => t# { id: int }") +
                    "}\n" + repeat(n, "f# = v.id") + "check v is t0 \"m\"\n";
           }},
    Family{"nested records that check a variant",
           [](std::size_t n) {
             return "v: choice {\n" + repeat(n, "\"a#\" => t# { id: int }") +
                    "}\n" + repeat(n, "r#: { check v is t0 \"m\", f = v.id }");
           }},
    Family{"facts of inline lines",
           [](std::size_t n) {
             return repeat(n, "line { a#: int, check a# > 0 \"m\" }") +
                    "sections until eof {\n" +
                    repeat(n, "required when a# > 0 b#: \"L#\" int") + "}\n";
           }},
    Family{"comment prefixes",
           [](std::size_t n) {
             return "comment " + repeat(n, "\"c#;\"", " ") + "\nn: int\n";
           }},
};

/// The processor time of `count` runs of `operation`, which leaves out the
/// time that other processes take (elapsed time on Windows)
template <class Operation>
std::chrono::nanoseconds time(int count, const Operation &operation) {
  const std::clock_t start = std::clock();
  for (int run = 0; run < count; run++)
    operation();
  const std::chrono::duration<double> taken(
      static_cast<double>(std::clock() - start) / CLOCKS_PER_SEC);
  return std::chrono::duration_cast<std::chrono::nanoseconds>(taken);
}

void prepares_in_linear_time() {
  const auto prepare_time = [](const std::string &spec, int count) {
    return time(count, [&] { static_cast<void>(iris::Spec::parse(spec)); });
  };
  for (const Family &family : prepared) {
    const std::string small = family.spec(500);
    const std::string large = family.spec(4000);
    // One preparation of a reader spec eight times as long may take 4 times
    // as long as eight preparations, where a scan of all earlier names, arms
    // or facts takes eight times. The least times of all attempts count, since
    // other processes still share the caches.
    auto small_time = std::chrono::nanoseconds::max();
    auto large_time = std::chrono::nanoseconds::max();
    bool linear = false;
    for (int attempt = 0; !linear && (attempt < 15); attempt++) {
      small_time = std::min(small_time, prepare_time(small, 8));
      large_time = std::min(large_time, prepare_time(large, 1));
      std::cout << family.name << ": 8 of N=500 " << small_time.count() / 1000
                << " us; N=4000 " << large_time.count() / 1000 << " us\n";
      linear = large_time <= small_time * 4;
    }
    check(linear, family.name);
  }
}

/// The rejections of a catalog are located in one pass over its input
void locates_rejections_in_linear_time() {
  const iris::Spec spec = iris::Spec::parse(
      "instances { a: int, b: int, check a < b \"order\" }", "order.iris");
  const auto catalog_time = [&](const std::string &input, int count) {
    return time(count,
                [&] { static_cast<void>(spec.catalog_text(input, "input")); });
  };
  // Long padding makes counting lines the larger part of a pass
  const std::string line = std::string(400, ' ') + "2\n1\n";
  const std::string small = repeat(250, line, "");
  const std::string large = repeat(4000, line, "");
  const iris::Catalog catalog = spec.catalog_text(large, "input");
  for (std::size_t i = 0; i < catalog.size(); i++)
    if (const std::optional<iris::Error> &error = catalog[i].rejection();
        !error || !error->input_span() ||
        (error->input_span()->line != (2 * i) + 1)) {
      check(false, "the line of each rejection");
      break;
    }
  // A count from the start for each rejection takes 16 times as long
  bool linear = false;
  auto small_time = std::chrono::nanoseconds::max();
  auto large_time = std::chrono::nanoseconds::max();
  for (int attempt = 0; !linear && (attempt < 15); attempt++) {
    small_time = std::min(small_time, catalog_time(small, 16));
    large_time = std::min(large_time, catalog_time(large, 1));
    linear = large_time <= small_time * 2;
  }
  std::cout << "rejections: 16 of N=250 " << small_time.count() / 1000
            << " us; N=4000 " << large_time.count() / 1000 << " us\n";
  check(linear, "locating rejections");
}

/// The least caller's maximum of work with which `spec` reads `input`
std::uint64_t least_work(const iris::Spec &spec, std::string_view input) {
  const auto reads = [&](std::uint64_t limit) {
    try {
      static_cast<void>(spec.read_text(input, "<input>", {},
                                       iris::ReadOptions{.max_work = limit}));
    } catch (const iris::ResourceStop &) {
      return false;
    }
    return true;
  };
  std::uint64_t low = 0;
  std::uint64_t high = 1;
  while (!reads(high)) {
    low = high;
    high *= 2;
  }
  while (low + 1 < high) {
    const std::uint64_t middle = low + ((high - low) / 2);
    (reads(middle) ? high : low) = middle;
  }
  return high;
}

/// A token costs a unit of work for each of its scalars and of the
/// separators before it, however many bytes they take
void charges_scalars() {
  for (const std::string_view settings : {"", "separators \",é\"\n"}) {
    const iris::Spec spec = iris::Spec::parse(
        std::string(settings) + "x: word\ny: word\n", "scalars.iris");
    const std::uint64_t least = least_work(spec, "a b");
    const std::string label = settings.empty() ? "" : " with listed separators";
    check(least_work(spec, "abcd b") == least + 3,
          "a unit for each ASCII character" + label);
    check(least_work(spec, "aåä€ b") == least + 3,
          "a unit for each longer scalar" + label);
    check(least_work(spec, "a  \t b") == least + 3,
          "a unit for each space" + label);
    if (!settings.empty())
      check(least_work(spec, "a,éé b") == least + 3,
            "a unit for each listed separator");
  }
}

/// Bounds that a reader evaluates directly are charged and fail as others,
/// once for all elements of an array
void charges_plain_bounds() {
  constexpr std::uint64_t count = 100;
  const std::string input = "9\n" + repeat(count, "-5 ", "");
  const auto work = [&](std::string_view element) {
    return least_work(
        iris::Spec::parse("m: int\nxs: [100] " + std::string(element) + "\n",
                          "bounds.iris"),
        input);
  };
  const std::uint64_t unbounded = work("int");
  check(work("-m..m") == unbounded + 3, "the work of plain bounds");
  check(work("-9..9") == unbounded + 2, "the work of literal bounds");
  check(work("-m..m + 0") == unbounded + 5, "the work of a computed bound");
  const auto overflow = iris::Spec::parse("m: int\nx: -m..\n", "bounds.iris")
                            .try_read_text("-9223372036854775808\n0\n");
  check(!overflow && (overflow.error().code() == iris::ErrorCode::EvalOverflow),
        "the negation of a bound that overflows");
}

/// The forms whose headers or branches a read once tested one by one
constexpr std::array read_forms{
    Family{"arms",
           [](std::size_t n) {
             return "sections until eof {\n" + repeat(n, "a#: \"L#\" int") +
                    "}\n";
           },
           [](std::size_t n) { return repeat(n, "L# #"); }},
    Family{"labels",
           [](std::size_t n) {
             return "sections until eof { many a: " +
                    repeat(n, "\"L#:\"", " | ") + "\"L\" int }\n";
           },
           [](std::size_t n) { return repeat(n, "L# : #"); }},
    Family{"skipped lines",
           [](std::size_t n) {
             return "sections until eof skip other {\n" +
                    repeat(n, "many a#: \"L#\" int") + "}\n";
           },
           [](std::size_t n) { return repeat(n, "other #"); }},
    Family{"token branches",
           [](std::size_t n) {
             return "xs: [] choice {\n" + repeat(n, "\"q#\" => t# { v: int }") +
                    "}\n";
           },
           [](std::size_t n) { return repeat(n, "q# #"); }},
    Family{"line branches with a capture and a fallback",
           [](std::size_t n) {
             return "xs: [] choice {\n" +
                    repeat(n, "line \"q# {x:int}\" => t# {}") +
                    "otherwise => other { x: line raw }\n}\n";
           },
           [](std::size_t n) { return repeat(n, "q# #\nother"); }},
};

void finds_headers_and_branches_in_linear_work() {
  for (const Family &family : read_forms) {
    const auto work = [&](std::size_t size) {
      return least_work(iris::Spec::parse(family.spec(size)),
                        family.input(size));
    };
    const std::uint64_t small = work(250);
    const std::uint64_t large = work(1000);
    std::cout << family.name << ": N=250 " << small << " units; N=1000 "
              << large << " units\n";
    // Four times the input allows five times the work, where a test of every
    // label or branch takes 16 times
    check(large <= small * 5, family.name);
  }
}

void charges_the_bytes_that_a_choice_compares() {
  constexpr std::size_t length = 2000;
  constexpr std::size_t rows = 20;
  const std::string same(length, 'a');
  // Branches whose patterns share all but their end, which each item tests to
  // its last byte
  const auto choice = [&](std::string_view scope, std::size_t count,
                          std::string_view capture) {
    std::string branch(scope);
    branch.append("\"").append(capture).append(same).append("#\" => t# {}");
    return iris::Spec::parse("xs: [" + std::to_string(rows) + "] choice {\n" +
                             repeat(count, branch) + "}\n");
  };
  const auto items = [&](std::string item) {
    return repeat(rows, item.append(same).append("19"));
  };
  // A unit stands for at most eight bytes
  constexpr std::uint64_t once = rows * length / 8;
  for (const std::string_view scope : {"", "line "}) {
    const std::string last = repeat(rows, same + "1");
    check(least_work(choice(scope, 2, ""), last) >= 2 * once,
          "the bytes of each of a few branches");
    // The index compares the shared bytes once, and the match again
    check(least_work(choice(scope, 20, ""), items("")) >= 2 * once,
          "the bytes of the index and of the match");
    // Patterns that begin with a capture have no leading text
    check(least_work(choice(scope, 20, "{_:int}:"), items("7:")) >= 20 * once,
          "the bytes of each branch that begins with a capture");
  }
}

/// The error of preparing `spec`
iris::Error prepare_error(std::string_view spec) {
  const auto parsed = iris::Spec::try_parse(spec);
  if (!parsed)
    return parsed.error();
  failures++;
  std::cerr << "preparing succeeded unexpectedly: " << spec << '\n';
  return {iris::ErrorCode::SourceSyntax, "no error"};
}

/// A `sections` with one arm for each of `labels`
std::string labelled(const std::vector<std::string_view> &labels) {
  std::string spec = "sections until eof {\n";
  std::size_t arm = 0;
  for (const std::string_view label : labels) {
    spec.append("  many a").append(std::to_string(arm++)).append(": ");
    spec.append(label).append(" {}\n");
  }
  return spec + "}\n";
}

void reports_the_first_overlapping_label() {
  using Labels = std::vector<std::string_view>;
  for (const Labels &legal : {
           // Neither ends at a token boundary in the other
           Labels{R"("A")", R"("AB")", R"("ABC")"},
           Labels{R"("A B")", R"("A C")", R"("AB C")"},
           // An `after` label wins on a bare line and matches no other
           Labels{R"("A")", R"(after "A")"},
           Labels{R"(after "A")", R"("A")", R"(after "B:")"},
           Labels{R"(after "A")", R"(after "A B")", R"("A B C")"},
       })
    check(iris::Spec::try_parse(labelled(legal)).has_value(), legal.front());
  struct Overlap {
    Labels labels;
    /// The text of the later of the first two labels that overlap, which is
    /// its last in the reader spec
    std::string_view at;
  };
  for (const Overlap &overlap : {
           Overlap{{R"("A")", R"("B")", R"("A B")", R"("B C")"}, R"("A B")"},
           Overlap{{R"("A B")", R"("C")", R"("A")", R"("C D")"}, R"("A")"},
           Overlap{{R"("Z")", R"("A")", R"("Y")", R"("A:")"}, R"("A:")"},
           Overlap{{R"("A:")", R"("A:B")"}, R"("A:B")"},
           Overlap{{R"(after "A")", R"("B")", R"(after "A")"}, R"("A")"},
           Overlap{{R"("A")", R"(after "A")", R"(after "A:")"}, R"("A:")"},
           Overlap{{R"("A")", R"("C")", R"(after "A B")"}, R"("A B")"},
           Overlap{{R"(after "A B")", R"("C")", R"("A")"}, R"("A")"},
           // The last overlap in the order of the labels' texts comes first
           Overlap{{R"("Z")", R"("Z Z")", R"("A")", R"("A A")"}, R"("Z Z")"},
           // The first label of an arm is before its second
           Overlap{{R"("B" | "A")", R"("A A" | "B B")"}, R"("A A")"},
       }) {
    const std::string spec = labelled(overlap.labels);
    const iris::Error error = prepare_error(spec);
    const std::size_t start = spec.rfind(overlap.at);
    check((error.code() == iris::ErrorCode::SourceDuplicate) &&
              error.spec_span() && (error.spec_span()->start == start) &&
              (error.spec_span()->end == start + overlap.at.size()),
          overlap.at);
  }
}

/// The tags of the elements of `xs` that `spec` reads from `input`
std::vector<std::string> tags(std::string_view spec, std::string_view input) {
  const iris::Data data = iris::Spec::parse(spec).read_text(input);
  std::vector<std::string> tags;
  for (std::size_t i = 0; i < data["xs"].size(); i++)
    tags.emplace_back(data["xs"][i].tag());
  return tags;
}

void chooses_the_first_of_many_branches() {
  const std::string lines = "xs: [] choice {\n" +
                            repeat(10, "line \"fill#\" => fill# {}") +
                            R"(line "a b {x:int}" => number {}
line "a b {_:rest}" => rest {}
line "a" => a {}
line "a: {x:word}" => colon {}
line "{x:int} b" => leading {}
line "a c" => c {}
otherwise => other { text: line raw }
}
)";
  check(tags(lines, "a b 1\na \t b x\na b\na\na:x\n7 b\na  c\nfill9\nfill\n"
                    "ab\n") ==
            std::vector<std::string>{"number", "rest", "rest", "a", "colon",
                                     "leading", "c", "fill9", "other", "other"},
        "the first of many line branches");
  // Branches with equal leading text keep their order
  const std::string tokens = "xs: [] choice {\n" +
                             repeat(10, "\"fill#\" => fill# {}") +
                             R"("p{_:one of \"a\" | \"b\"}" => label {}
"p{_:int}" => int {}
"{_:word}" => word {}
"p" => p {}
}
)";
  check(tags(tokens, "pa p x p-1 fill3") ==
            std::vector<std::string>{"label", "word", "word", "int", "fill3"},
        "the first of many token branches");
}

/// The canonical JSON of what the arms `arms` read from `input`, with commas
/// as separators, from its data on
std::string sections(std::string_view arms, std::string_view input) {
  std::string spec = "separators \",\"\nsections until eof {\n";
  spec.append(arms).append("\n}\n");
  const iris::Data data = iris::Spec::parse(spec).read_text(input);
  const std::string json(data.canonical_json());
  return json.substr(json.find("\"data\":"));
}

void finds_headers_that_end_at_a_colon_or_a_separator() {
  // An `after` label is the whole line, and then wins
  check(sections("many a: \"A\" int\nmany b: after \"A\" int\n"
                 "many c: \"C:\" int\nmany d: \"AB C\" int",
                 "A 1\nA\n2\nC : 3\nC:4\nAB  \t C 5\nA,6\n")
            .starts_with(R"("data":{"a":[1,6],"b":[2],"c":[3,4],"d":[5]})"),
        "the boundaries of labels");
  // Of two labels that a line starts with, the first of the reader spec
  const std::string more = "many a: \"A,B\" word";
  const std::string less = "many b: \"A\" word";
  check(sections(more + '\n' + less, "A,B x\nA,C\n")
            .starts_with(R"("data":{"a":["x"],"b":["C"]})"),
        "the longer label first");
  check(sections(less + '\n' + more, "A,B\nA,C\n")
            .starts_with(R"("data":{"b":["B","C"],"a":[]})"),
        "the shorter label first");
}

/// The names of the optional fields of `spec`, each followed by a space
std::string optional_fields(const std::string &spec) {
  const iris::Spec parsed = iris::Spec::parse(spec);
  const iris::Schema record = parsed.schema();
  std::string optional;
  for (std::size_t i = 0; i < record.size(); i++) {
    if (record.field(i).optional())
      optional.append(record.name(i)).append(" ");
  }
  return optional;
}

void decides_the_arms_that_a_condition_requires() {
  const std::string spec = R"(k: int
let first = k == 1
let named = first || k == 2
sections until eof {
  required when k == 1 a: "a" int
  required when named b: "b" int
  required when present(a) c: "c" int
  required when k == 2 d: "d" int
}
)";
  struct Decided {
    std::string_view checks;
    std::string_view optional;
  };
  for (const Decided &decided : {
           Decided{"", "a b c d "},
           // That an arm is present is a fact, which decides the next one
           Decided{"check k == 1 \"m\"\n", "d "},
           Decided{"check first \"m\"\n", "d "},
           Decided{"check k == 2 \"m\"\n", "a c "},
           Decided{"check k == 3 \"m\"\n", "a b c d "},
           Decided{"check present(a) \"m\"\n", "b d "},
           Decided{"check named \"m\"\n", "a b c d "},
           // The facts of a repetition's element end with it
           Decided{"rows: [k] { check k == 1 \"m\" }\n", "a b c d "},
       })
    check(optional_fields(spec + std::string(decided.checks)) ==
              decided.optional,
          decided.checks);
}

void decides_the_arms_that_a_bound_requires() {
  // A check of `known` leaves an arm optional where it decides the condition
  // false or not at all
  const std::string spec = R"(k: int
b: bigint
xs: [k] int
sections until eof {
  required when k > 0 a: "a" int
  required when 1 > k c: "c" int
  required when !(k <= 1) d: "d" int
  required when k != 0 e: "e" int
  required when k == 3 f: "f" int
  required when k <= 5 g: "g" int
  required when b >= 100000000000000000000n h: "h" int
  required when size(xs) != 0 i: "i" int
  required when k < 9223372036854775807 j: "j" int
}
)";
  struct Decided {
    std::string_view known;
    std::string_view optional;
  };
  for (const Decided &decided : {
           Decided{"true", "a c d e f g h i j "},
           Decided{"k > 0", "c d f g h i j "},
           Decided{"0 < k", "c d f g h i j "},
           Decided{"!(k > 0)", "a d e f h i "},
           Decided{"0 >= k", "a d e f h i "},
           Decided{"k > 1", "c f g h i j "},
           Decided{"k > -1", "a c d e f g h i j "},
           Decided{"k > -2 && k != 0", "a c d f g h i j "},
           Decided{"k == 3", "c h i "},
           Decided{"!(k != 3)", "c h i "},
           Decided{"k != 3", "a c d e f g h i j "},
           Decided{"k >= 3 && 3 >= k", "c h i "},
           // Of two bounds that hold together the tighter one, and where
           // paths meet the weaker one
           Decided{"k > 0 && k > 1", "c f g h i j "},
           Decided{"k > 0 || k > 1", "c d f g h i j "},
           Decided{"k > 1 || b > 0n", "a c d e f g h i j "},
           Decided{"k < 1 || k == 5", "a c d e f h i "},
           Decided{"!(k <= 1 || k >= 6)", "c f h i "},
           Decided{"b > 99999999999999999999n", "a c d e f g i j "},
           Decided{"b > -(-99999999999999999999n)", "a c d e f g i j "},
           Decided{"b > 99999999999999999998n", "a c d e f g h i j "},
           Decided{"size(xs) > 0", "a c d e f g h j "},
           Decided{"size(xs) >= 0", "a c d e f g h i j "},
           // Bounds of values that are not k
           Decided{"k + 0 > 0", "a c d e f g h i j "},
           Decided{"all(x in xs: k > 0 && x > 0)", "a c d e f g h i j "},
           // No value satisfies these, and the first fact decides
           Decided{"k > 5 && k < 3", "c f g h i j "},
           Decided{"k < 3 && k > 5", "a c d e f h i "},
           Decided{"k == 1 && k == 2", "c d f h i "},
           Decided{"k != 3 && k == 3", "c f h i "},
           Decided{"k != 0 && k >= 0 && k <= 0", "a d f h i "},
           Decided{"k >= 0 && k <= 0 && k != 0", "a d e f h i "},
           Decided{"k < 10 && k > 7 && k < 5", "c f g h i "},
       }) {
    // After the sections, before them, and through a name
    const std::string known(decided.known);
    const std::string check_known = "check " + known + " \"m\"\n";
    std::string before = spec;
    before.insert(spec.find("sections"), check_known);
    std::string named = spec;
    named.insert(spec.find("sections"), "let known = " + known + "\n");
    named += "check known \"m\"\n";
    const std::string optional = optional_fields(spec + check_known);
    check(optional == decided.optional, known);
    check(optional_fields(before) == optional, "before: " + known);
    check(optional_fields(named) == optional, "named: " + known);
  }
}

void decides_shared_and_long_chains_of_named_tests() {
  const auto chain = [](std::size_t count, std::string_view other) {
    std::string spec = "k: int\nlet b0 = k == 1\n";
    for (std::size_t i = 0; i < count; i++) {
      const std::string test = "b" + std::to_string(i);
      spec.append("let b").append(std::to_string(i + 1)).append(" = ");
      spec.append(test).append(" && ");
      spec.append(other.empty() ? std::string_view(test) : other).append("\n");
    }
    return spec.append("sections until eof {\n  required when b")
        .append(std::to_string(count))
        .append(" a: \"a\" int\n}\n");
  };
  // Each test uses the one before twice, which once doubled the time
  const std::string shared = chain(100, "");
  check(optional_fields(shared) == "a ", "shared tests that nothing decides");
  check(optional_fields(shared + "check b0 \"m\"\n").empty(),
        "shared tests that the first decides");
  // No stack grows with the chain
  const std::string deep = chain(20000, "b0");
  check(optional_fields(deep) == "a ", "a chain that nothing decides");
  check(optional_fields(deep + "check b0 \"m\"\n").empty(),
        "a chain that its first test decides");
  const std::string bounds = chain(20000, "k > 0");
  check(optional_fields(bounds + "check k > 0 \"m\"\n") == "a ",
        "a chain of which a bound decides all but the first");
  check(optional_fields(bounds + "check k >= 1 && k < 2 \"m\"\n").empty(),
        "a chain that two bounds decide");
}

void forgets_the_columns_of_a_dropped_schema() {
  // A type's schema is dropped once it is checked, and its layouts column must
  // not stay for the word in `a`, which takes its place
  const iris::Error error =
      prepare_error(R"(type R = { q: layouts { "FULL" => full } }
a: { w: word }
n: int
m: matrix[n, n] int layout a.w
)");
  check(error.code() == iris::ErrorCode::SourceType,
        "a layout by a word is no layouts field");
}

} // namespace

int main() {
  try {
    prepares_in_linear_time();
    locates_rejections_in_linear_time();
    charges_scalars();
    charges_plain_bounds();
    finds_headers_and_branches_in_linear_work();
    charges_the_bytes_that_a_choice_compares();
    reports_the_first_overlapping_label();
    chooses_the_first_of_many_branches();
    finds_headers_that_end_at_a_colon_or_a_separator();
    decides_the_arms_that_a_condition_requires();
    decides_the_arms_that_a_bound_requires();
    decides_shared_and_long_chains_of_named_tests();
    forgets_the_columns_of_a_dropped_schema();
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
