// Reads the opening job shop with the installed or fetched library, with the
// count of jobs bounded by a constant of a library the host binds, and the
// DIMACS CNF, PSPLIB, QAPLIB, TSPTW, Nonogram, DIMACS colouring, TSPLIB and
// CVRPLIB readers of spec/1.0/formats.md, whose clauses wrap lines, whose
// successor rows are ragged, whose matrix rows wrap lines, whose time windows
// are checked at an explicit location, whose sections have label aliases and
// keyed rows, with and without a default, whose coordinates are floats, and
// whose packed matrix, keyed demands and depots are read and checked, and the
// WCNF reader and Taillard headers, whose choices select variants and whose
// weights are bigints, and the job shop, Sudoku, bin packing and Taillard
// readers with instances, selected by key and by index, read whole and
// catalogued, and a job shop bounded by a portable library declaration and
// a parameter, exported as dzn. A job shop built with the spec builder is
// read through its handles and a written-out handle.

#include <iris/build.hpp>
#include <iris/iris.hpp>

#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>

static_assert(iris::Spec::language_version() == "1.0");

namespace {

/// Read QAPLIB and TSP with time windows, and report what is unexpected on
/// the standard error. Return whether everything is as expected.
bool reads_matrices_as_expected() {
  const iris::Spec qaplib = iris::Spec::parse(R"(n: 1..
a: matrix[n, n] int wrapped
b: matrix[n, n] int wrapped
)",
                                              "qaplib.iris");
  // Each row of five cells wraps onto a second line
  const iris::Data assignment = qaplib.read_text(
      "   5\n"
      "    0    2    4\n    6    8\n    2    0    2\n    4    6\n"
      "    4    2    0\n    2    4\n    6    4    2\n    0    2\n"
      "    8    6    4\n    2    0\n\n"
      "  0  5  1  0\n  3\n  5  0  2  7\n  0\n  1  2  0  4\n  6\n"
      "  0  7  4  0\n  1\n  3  0  6  1\n  0\n",
      "qaplib.txt");
  const iris::IntMatrix flows = assignment["a"].int_matrix();
  const iris::IntMatrix distances = assignment["b"].int_matrix();
  bool zero_diagonal = true;
  std::size_t i = 0;
  for (const std::span<const std::int64_t> row : flows)
    zero_diagonal = zero_diagonal && (row[i++] == 0);
  if ((flows.rows() != 5) || (flows.columns() != 5) ||
      (distances.rows() != 5) || !zero_diagonal ||
      (std::vector<std::int64_t>(flows[4].begin(), flows[4].end()) !=
       std::vector<std::int64_t>{8, 6, 4, 2, 0})) {
    std::cerr << "unexpected QAPLIB matrices\n";
    return false;
  }

  const iris::Spec tsptw = iris::Spec::parse(R"(comment "#"
n: 2..1000
dist: matrix[n, n] 0..
type Time = 0..
nodes: [n] line {
  ready: Time
  due: Time
  check ready <= due at due "window closes before it opens"
}
check nodes[0].ready == 0 "depot must open at zero"
)",
                                             "tsptw.iris");
  const iris::Data tour =
      tsptw.read_text("3\n0 2 4\n3 0 2\n4 3 0\n0 20\n2 8\n5 12\n");
  const iris::IntMatrix dist = tour["dist"].int_matrix();
  std::vector<std::vector<std::int64_t>> windows;
  for (const iris::Value node : tour["nodes"])
    windows.push_back({node["ready"].integer(), node["due"].integer()});
  if ((std::vector<std::int64_t>(dist.cells().begin(), dist.cells().end()) !=
       std::vector<std::int64_t>{0, 2, 4, 3, 0, 2, 4, 3, 0}) ||
      (windows !=
       std::vector<std::vector<std::int64_t>>{{0, 20}, {2, 8}, {5, 12}})) {
    std::cerr << "unexpected TSPTW data\n";
    return false;
  }
  // The input of conformance case cases--format-tsptw-window: the second
  // window closes before it opens, which the check locates at its due time
  const auto reversed = tsptw.try_read_text(
      "3\n0 2 4\n3 0 2\n4 3 0\n0 20\n8 2\n5 12\n", "window.txt");
  const iris::Path due{std::string("nodes"), std::size_t{1},
                       std::string("due")};
  if (reversed || (reversed.error().code() != iris::ErrorCode::CheckFailed) ||
      (reversed.error().path() != due) || !reversed.error().input_span() ||
      (reversed.error().input_span()->start != 27) ||
      (reversed.error().input_span()->end != 28)) {
    std::cerr << "unexpected reversed window\n";
    return false;
  }
  return true;
}

/// Return the integers of the array `values`, which are all present
std::vector<std::int64_t> integers(const iris::Value values) {
  std::vector<std::int64_t> out;
  for (const iris::Value value : values)
    out.push_back(value.integer());
  return out;
}

/// Read a Nonogram, DIMACS colouring and sparse keyed rows, and report what
/// is unexpected on the standard error. Return whether everything is as
/// expected.
bool reads_sections_as_expected() {
  const iris::Spec nonogram = iris::Spec::parse(R"(separators ","
type Size = 1..
sections until eof skip other {
  width: "width" | "columns" Size
  height: "height" | "rows" Size
  rows: after "rows"
    [height] line [] 0..
  cols: after "columns"
    [width] line [] 0..
}
check all(r in rows: sum(r) + size(r) - 1 <= width) "row does not fit"
)",
                                                "nonogram.iris");
  // `columns 3` sets the width through its alias, and a bare `rows` line
  // starts the row clues
  const iris::Data board = nonogram.read_text(
      "columns 3\nrows 2\nrows\n1\n1, 1\ncolumns\n2\n0\n1\n", "board.txt");
  std::vector<std::vector<std::int64_t>> rows;
  for (const iris::Value row : board["rows"])
    rows.push_back(integers(row));
  if ((board["width"].integer() != 3) || (board["height"].integer() != 2) ||
      (rows != std::vector<std::vector<std::int64_t>>{{1}, {1, 1}}) ||
      (board["cols"].size() != 3)) {
    std::cerr << "unexpected Nonogram\n";
    return false;
  }

  const iris::Spec colouring = iris::Spec::parse(R"(comment "c"
ignore blank lines
type Kind = one of "edge" | "edges"
line "p {_:Kind} {nodes:0..} {n:0..}"
type Node = 1..nodes
sections until eof {
  many edges: "e" { u: Node, v: Node }
  weights: "n" keyed 1..nodes of 1.. default 1
}
check size(edges) == n "wrong number of edges"
)",
                                                 "colouring.iris");
  // Node 3 has no weight line and takes the default
  const iris::Data graph = colouring.read_text(
      "c a path\np edge 4 2\ne 1 2\ne 2 3\nn 1 2\nn 2 3\nn 4 2\n", "graph.col");
  if ((graph["edges"].size() != 2) || (graph["edges"][1]["v"].integer() != 3) ||
      graph.schema().field("weights").element().optional() ||
      (integers(graph["weights"]) != std::vector<std::int64_t>{2, 3, 1, 2})) {
    std::cerr << "unexpected colouring\n";
    return false;
  }
  // A key repeats before its malformed weight: the repeated key is the
  // error, at the key's token
  const auto repeated =
      colouring.try_read_text("p edge 4 0\nn 1 2\nn 1 bad\n", "repeated.col");
  if (repeated || (repeated.error().code() != iris::ErrorCode::StructureKey) ||
      (repeated.error().path() != iris::Path{std::string("weights")}) ||
      !repeated.error().input_span() ||
      (repeated.error().input_span()->start != 19) ||
      (repeated.error().input_span()->end != 20)) {
    std::cerr << "unexpected repeated key\n";
    return false;
  }

  // Without a default, a key without a line has an absent value
  const iris::Spec sparse = iris::Spec::parse(R"(sections until eof {
  weights: "n" keyed 1..4 of 1..
  sites: "s" keyed 1..2 of { x: int }
}
known = flatten(weights)
)",
                                              "sparse.iris");
  const iris::Data spread =
      sparse.read_text("n 4 2\nn 1 2\nn 2 3\ns 2 7\n", "sparse.txt");
  const iris::Value weights = spread["weights"];
  bool refused = false;
  try {
    static_cast<void>(weights[2].integer());
  } catch (const iris::AccessError &) {
    refused = true;
  }
  const iris::Projection xs = spread.project("sites.x");
  bool optional_refused = false;
  try {
    static_cast<void>(xs.ints());
  } catch (const iris::AccessError &) {
    optional_refused = true;
  }
  if (!weights.schema().element().optional() || (weights.size() != 4) ||
      !weights[0].present() || (weights[1].integer() != 3) ||
      weights[2].present() || !refused || (weights[3].integer() != 2) ||
      (integers(spread["known"]) != std::vector<std::int64_t>{2, 3, 2}) ||
      !xs.optional() || !optional_refused || xs[0].present() ||
      (xs[1].integer() != 7)) {
    std::cerr << "unexpected sparse weights\n";
    return false;
  }
  return true;
}

/// Read TSPLIB with float coordinates and CVRPLIB with a packed matrix,
/// keyed demands and a depot that has a demand, and report what is
/// unexpected on the standard error. Return whether everything is as
/// expected.
bool reads_routing_as_expected() {
  const iris::Spec tsplib = iris::Spec::parse(
      R"(type Metric = one of "EXPLICIT" | "EUC_2D" | "CEIL_2D" | "ATT" | "GEO"
type Coord = -1e9..1e9
type Packing = layouts {
  "FULL_MATRIX" => full
  "LOWER_ROW" => lower by rows
  "UPPER_ROW" => upper by rows
  "LOWER_COL" => lower by columns
  "UPPER_COL" => upper by columns
  "LOWER_DIAG_ROW" => lower diagonal by rows
  "UPPER_DIAG_ROW" => upper diagonal by rows
  "LOWER_DIAG_COL" => lower diagonal by columns
  "UPPER_DIAG_COL" => upper diagonal by columns
}
sections until "EOF" {
  optional name: "NAME :" rest
  many comments: "COMMENT :" rest
  optional kind: "TYPE :" word
  n: "DIMENSION :" 2..
  metric: "EDGE_WEIGHT_TYPE :" Metric default "EXPLICIT"
  packing: "EDGE_WEIGHT_FORMAT :" Packing default "FULL_MATRIX"
  optional coord_type: "NODE_COORD_TYPE :" word
  optional display_type: "DISPLAY_DATA_TYPE :" word
  required when metric != "EXPLICIT" nodes: after "NODE_COORD_SECTION"
    keyed n by id from 1 line { id: int, x: Coord, y: Coord }
  required when metric == "EXPLICIT" weights: after "EDGE_WEIGHT_SECTION"
    matrix[n, n] 0.. layout packing
  optional display: after "DISPLAY_DATA_SECTION"
    keyed n by id from 1 line { id: int, x: float, y: float }
}
)",
      "tsplib.iris");
  const iris::Data tour = tsplib.read_text("NAME : five\n"
                                           "DIMENSION : 3\n"
                                           "EDGE_WEIGHT_TYPE : EUC_2D\n"
                                           "NODE_COORD_SECTION\n"
                                           "2 3 0\n"
                                           "1 0 0\n"
                                           "3 1.5 2e0\n"
                                           "EOF\n");
  std::vector<double> coordinates;
  for (const iris::Value node : tour["nodes"])
    coordinates.push_back(node["x"].number() + node["y"].number());
  if (tour["weights"].present() ||
      (coordinates != std::vector<double>{0.0, 3.0, 3.5})) {
    std::cerr << "unexpected TSPLIB coordinates\n";
    return false;
  }

  const iris::Spec cvrplib =
      iris::Spec::parse(R"(type Metric = one of "EXPLICIT" | "EUC_2D"
type Coord = -1e9..1e9
type Packing = layouts {
  "FULL_MATRIX" => full
  "LOWER_ROW" => lower by rows
}
sections until "EOF" {
  optional name: "NAME :" rest
  many comments: "COMMENT :" rest
  _: "TYPE :" one of "CVRP"
  n: "DIMENSION :" 2..
  capacity: "CAPACITY :" 1..
  metric: "EDGE_WEIGHT_TYPE :" Metric
  packing: "EDGE_WEIGHT_FORMAT :" Packing default "FULL_MATRIX"
  optional display_type: "DISPLAY_DATA_TYPE :" word
  required when metric == "EUC_2D" nodes: after "NODE_COORD_SECTION"
    keyed n by id from 1 line { id: int, x: Coord, y: Coord }
  required when metric == "EXPLICIT" weights: after "EDGE_WEIGHT_SECTION"
    matrix[n, n] 0.. layout packing
  demands: after "DEMAND_SECTION"
    keyed n by id from 1 line { id: int, amount: 0.. }
  depots: after "DEPOT_SECTION"
    [until -1] 1..n
}
check all(d in demands: d.amount <= capacity) "demand over capacity"
check size(depots) > 0 && distinct(depots) "need distinct depots"
check all(d in depots: demands[d - 1].amount == 0) "depot has demand"
)",
                        "cvrplib.iris");
  // The input of conformance case formats--format-cvrplib
  const std::string routes = "NAME : handmade-n4-k2\n"
                             "TYPE : CVRP\n"
                             "DIMENSION : 4\n"
                             "EDGE_WEIGHT_TYPE : EXPLICIT\n"
                             "EDGE_WEIGHT_FORMAT: LOWER_ROW \n"
                             "CAPACITY : 100\n"
                             "EDGE_WEIGHT_SECTION\n"
                             "    12    15     9    20    14    11\n"
                             "DEMAND_SECTION\n"
                             "2 60 \n"
                             "1 0\n"
                             "3 30 \n"
                             "4 50\n"
                             "DEPOT_SECTION\n"
                             "1\n"
                             "-1\n"
                             "EOF\n";
  const iris::Data fleet = cvrplib.read_text(routes, "cvrplib.txt");
  const iris::IntMatrix weights = fleet["weights"].int_matrix();
  std::vector<std::int64_t> demands;
  for (const iris::Value demand : fleet["demands"])
    demands.push_back(demand["amount"].integer());
  if ((std::vector<std::int64_t>(weights.cells().begin(),
                                 weights.cells().end()) !=
       std::vector<std::int64_t>{0, 12, 15, 20, 12, 0, 9, 14, 15, 9, 0, 11, 20,
                                 14, 11, 0}) ||
      (demands != std::vector<std::int64_t>{0, 60, 30, 50})) {
    std::cerr << "unexpected CVRPLIB data\n";
    return false;
  }
  // The depot has a demand, which the check finds through the depot
  std::string loaded = routes;
  loaded.replace(loaded.find("1 0\n"), 4, "1 2\n");
  const auto depot = cvrplib.try_read_text(loaded, "depot.txt");
  const iris::Path amount{std::string("demands"), std::size_t{0},
                          std::string("amount")};
  if (depot || (depot.error().code() != iris::ErrorCode::CheckFailed) ||
      (depot.error().path() != amount) ||
      (depot.error().context().size() != 1) ||
      (depot.error().context()[0].path !=
       iris::Path{std::string("depots"), std::size_t{0}})) {
    std::cerr << "unexpected depot with a demand\n";
    return false;
  }
  return true;
}

/// Read both forms of WCNF, whose weights and top go beyond 64 bits, and
/// both Taillard headers, each with its own matrix layout, and report what
/// is unexpected on the standard error. Return whether everything is as
/// expected.
bool reads_choices_as_expected() {
  const iris::Spec wcnf = iris::Spec::parse(R"(comment "c"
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
    soft_weights = flatten(clauses.cost.weight)
  }
}
)",
                                            "wcnf.iris");
  const iris::Data legacy =
      wcnf.read_text("c Soft weights below 2^63 may sum to 2^64 - 2.\n"
                     "p wcnf 2 2 18446744073709551615\n"
                     "9223372036854775807 -1 0\n9223372036854775807 -2 0\n",
                     "legacy.wcnf");
  const iris::Value old = legacy["formula"];
  if ((old.tag() != std::string_view("legacy")) ||
      (old["top"].bigint() != std::string_view("18446744073709551615")) ||
      (old["total"].bigint() != std::string_view("18446744073709551614")) ||
      old["clauses"][0]["hard"].boolean()) {
    std::cerr << "unexpected legacy WCNF\n";
    return false;
  }
  const iris::Data current =
      wcnf.read_text("h 1 2 0\n7 -1 0\nh -2 0\n2 3 0\n", "current.wcnf");
  const iris::Value modern = current["formula"];
  std::vector<std::string> weights;
  for (const iris::Value weight : modern["soft_weights"])
    weights.emplace_back(weight.bigint());
  if ((modern.tag() != std::string_view("current")) ||
      (modern["clauses"][0]["cost"].tag() != std::string_view("hard")) ||
      (weights != std::vector<std::string>{"7", "2"})) {
    std::cerr << "unexpected current WCNF\n";
    return false;
  }

  const iris::Spec taillard = iris::Spec::parse(R"(type Count = 1..
shop: choice {
  line "number of jobs, number of machines, initial seed, upper bound and lower bound :" => flow {
    line "{jobs:Count} {machines:Count} {seed:int} {upper:int} {lower:int}"
    line "processing times :"
    duration_by_machine: matrix[machines, jobs] 0.. strict
  }
  line "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound" => job {
    line "{jobs:Count} {machines:Count} {seed:int} {machine_seed:int} {upper:int} {lower:int}"
    line "Times"
    duration_by_job: matrix[jobs, machines] 0.. strict
    line "Machines"
    order: matrix[jobs, machines] 1..machines subtract 1 strict
  }
}
check shop.lower <= shop.upper "bounds reversed"
)",
                                                "taillard.iris");
  const iris::Data flow = taillard.read_text(
      "number of jobs, number of machines, initial seed, upper bound and "
      "lower bound :\n"
      "          2           3        1234          20          15\n"
      "processing times :\n 1 2\n 3 4\n 5 6\n",
      "flow.txt");
  const iris::IntMatrix by_machine =
      flow["shop"]["duration_by_machine"].int_matrix();
  const iris::Data job = taillard.read_text(
      "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, "
      "Lower bound\n"
      "          2           3        4321        8765          14          "
      "11\n"
      "Times\n  3  2  4\n  2  5  1\nMachines\n  1  2  3\n  2  3  1\n",
      "job.txt");
  const iris::IntMatrix order = job["shop"]["order"].int_matrix();
  if ((flow["shop"].tag() != std::string_view("flow")) ||
      (by_machine.rows() != 3) || (by_machine.columns() != 2) ||
      (by_machine[2][0] != 5) ||
      (job["shop"].tag() != std::string_view("job")) || (order.rows() != 2) ||
      (order.columns() != 3) || (order[1][2] != 0)) {
    std::cerr << "unexpected Taillard headers\n";
    return false;
  }
  return true;
}

/// Read job shop instances by key and by index, Sudoku cells, bin packing
/// in tenths, a Taillard catalog with rejections and repeated seeds, and an
/// empty row of characters, and report what is unexpected on the standard
/// error. Return whether everything is as expected.
bool reads_instances_as_expected() {
  const iris::Spec jobshop = iris::Spec::parse(R"(comment "#" "+++"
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
)",
                                               "jobshop.iris");
  const std::string_view shops = "+++\ninstance ft01\n+++\n2 2\n0 3 1 2\n"
                                 "1 4 0 1\n+++\ninstance ft02\n+++\n1 2\n"
                                 "1 5 0 6\n";
  const iris::Data by_key =
      jobshop.read_text(shops, iris::Selector::key("ft02"), "shops.txt");
  const iris::Data by_index =
      jobshop.read_text(shops, iris::Selector::index(0), "shops.txt");
  const iris::IntRows durations =
      by_key.project("jobs.steps.duration").int_rows();
  if ((jobshop.key_kind() != std::optional<iris::Kind>{iris::Kind::String}) ||
      (by_key["name"].text() != std::string_view("ft02")) ||
      (durations.size() != 1) || (durations[0][1] != 6) ||
      (by_index["name"].text() != std::string_view("ft01")) ||
      (by_index["jobs"].size() != 2)) {
    std::cerr << "unexpected job shop instances\n";
    return false;
  }

  const iris::Spec sudoku = iris::Spec::parse(R"(type Size = 1..36
instances {
  line "# size={n:Size} box={width:Size}x{height:Size}"
  check width * height == n "wrong box area"
  cells: [n] line chars ".123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0" as indices from 0
  check all(row in cells: size(row) == n) "wrong row width"
}
)",
                                              "sudoku.iris");
  // Views stay valid while the Data they come from exists
  const iris::Data puzzle = sudoku.read_text(
      "# size=4 box=2x2\n1..4\n.41.\n.14.\n4..1\n", "sudoku.txt");
  const iris::IntRows cells = puzzle.project("cells").int_rows();
  if ((cells.size() != 4) ||
      (std::vector<std::int64_t>(cells[1].begin(), cells[1].end()) !=
       std::vector<std::int64_t>{0, 4, 1, 0})) {
    std::cerr << "unexpected Sudoku cells\n";
    return false;
  }

  const iris::Spec binpack = iris::Spec::parse(R"(type Count = 1..
type Tenths = decimal places 1 > 0
problems: line Count
instances problems key name {
  name: line word
  line "{capacity:Tenths} {n:Count} {best_bins:Count}"
  sizes: [n] line Tenths
  check sum(sizes) <= best_bins * capacity "too much for the stated bins"
}
)",
                                               "binpack.iris");
  const iris::Instances problems = binpack.read_all_text(
      "1\n u4_00\n 100.0 4 2\n36.60\n63.4\n50\n50.0\n", "binpack.txt");
  const iris::Value sizes = problems[0]["sizes"];
  std::int64_t tenths = 0;
  for (const std::int64_t size : problems[0].project("sizes").ints())
    tenths += size;
  if ((problems.size() != 1) || (sizes[0].integer() != 366) ||
      (problems.schema().field("sizes").element().places() !=
       std::optional<int>{1}) ||
      (tenths != 2000)) {
    std::cerr << "unexpected bin packing instances\n";
    return false;
  }

  const iris::Spec taillard = iris::Spec::parse(R"(type Count = 1..
instances key seed {
  line "{jobs:Count} {machines:Count} {seed:int} {upper:int} {lower:int}"
  durations: matrix[machines, jobs] 0.. strict
  check lower <= upper "bounds reversed"
}
)",
                                                "taillard.iris");
  const iris::Catalog catalog = taillard.catalog_text(
      "2 1 7 9 8\n 1 2\n2 1 7 5 6\n 3 4\n1 1 3 4 4\n 5\n", "taillard.txt");
  const auto rejected =
      taillard.try_read_text("2 1 7 9 8\n 1 2\n2 1 7 5 6\n 3 4\n",
                             iris::Selector::key(7), "taillard.txt");
  if (catalog.size() != 3) {
    std::cerr << "unexpected Taillard catalog size\n";
    return false;
  }
  const std::optional<iris::Error> &bounds = catalog[1].rejection();
  if ((catalog[1].key() != std::optional{iris::InstanceKey(7)}) ||
      catalog[0].rejection() || !bounds ||
      (bounds->instance() != std::optional<std::size_t>{1}) ||
      catalog[2].rejection() || rejected ||
      (rejected.error().code() != iris::ErrorCode::CallSelection)) {
    std::cerr << "unexpected Taillard catalog\n";
    return false;
  }

  const iris::Data lines =
      iris::Spec::parse("rows: [3] line chars \"ab\" as indices from 1\n")
          .read_text("ab\n\nba\n");
  const iris::IntRows rows = lines.project("rows").int_rows();
  if ((rows.size() != 3) || !rows[1].empty() || (rows[2][0] != 2)) {
    std::cerr << "unexpected empty row\n";
    return false;
  }
  return true;
}

/// Read a job shop whose count is bounded by a constant of a portable
/// library declaration, with as many jobs as a parameter asks for, and
/// export it as dzn
bool exports_dzn_as_expected() {
  const std::array libraries{iris::Library::parse(
      "library Gecode\nlet max_int = 100\n", "gecode.lib")};
  const iris::Spec spec = iris::Spec::parse(R"(param jobs: 1..Gecode.max_int = 1
durations: [jobs] line [] 0..
)",
                                            "jobs.iris", libraries);
  const iris::Data data =
      spec.read_text("4 3\n\n2\n", "jobs.txt", iris::Params{{"jobs", "3"}});
  if (data.dzn() != "durations_offsets = [0, 2, 2, 3];\n"
                    "durations_values = [4, 3, 2];\n") {
    std::cerr << "unexpected dzn\n";
    return false;
  }
  return true;
}

bool builds_and_reads_through_handles() {
  using namespace iris::build;
  SpecBuilder b;
  auto n = b.field("n").read(range({.from = 1}));
  auto [jobs, steps] = b.field("jobs").each(n).line().block([&](auto &s1) {
    auto m = s1.field("m").read(range({.from = 0}));
    return s1.field("steps").each(m).block([&](auto &s2) {
      auto machine = s2.field("machine").read(range({.from = 0, .below = m}));
      auto duration = s2.field("duration").read(range({.from = 0}));
      return std::tuple(machine, duration);
    });
  });
  static_cast<void>(jobs);
  auto [machine, duration] = steps.second;
  const iris::Data data = b.build().read_text("2\n2 0 4 1 3\n1 0 5\n");
  constexpr iris::Field<std::int64_t, 2> written{"jobs.steps.duration"};
  const std::vector<int> machines = iris::narrow<int>(data.get(machine));
  if ((data.get(n) != 2) || (machines != std::vector<int>{0, 1, 0}) ||
      (data.get(duration)[1][0] != 5) || (data.get(written)[0][1] != 3)) {
    std::cerr << "unexpected built job shop\n";
    return false;
  }
  return true;
}

} // namespace

int main() try {
  const std::array libraries{iris::Library("Gecode").constant("max_int", 100)};
  const iris::Spec spec = iris::Spec::parse(R"(n: 1..Gecode.max_int
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
)",
                                            "jobshop.iris", libraries);
  const auto data = spec.try_read_text("2\n2 0 4 1 3\n0\n", "jobs.txt");
  if (!data) {
    std::cerr << data.error().what() << '\n';
    return EXIT_FAILURE;
  }
  std::int64_t total = 0;
  for (const iris::Value job : (*data)["jobs"])
    for (const iris::Value step : job["steps"])
      total += step["duration"].integer();
  const iris::IntRows machines = data->project("jobs.steps.machine").int_rows();
  const std::span<const std::int64_t> first = machines[0];
  if ((total != 7) || (machines.size() != 2) ||
      (std::vector<std::int64_t>(first.begin(), first.end()) !=
       std::vector<std::int64_t>{0, 1}) ||
      !machines[1].empty()) {
    std::cerr << "unexpected data\n";
    return EXIT_FAILURE;
  }

  const iris::Spec cnf = iris::Spec::parse(R"(format "dimacs-cnf"
comment "c"
stop "%"
line "p cnf {vars:0..} {n:0..}"
clauses: [n] [until 0] -vars..vars
)",
                                           "dimacs-cnf.iris");
  const iris::Data formula =
      cnf.read_text("c wrapped\np cnf 3 3\n1 -3\n2 0 0 3 0\n");
  std::vector<std::vector<std::int64_t>> clauses;
  for (const iris::Value clause : formula["clauses"]) {
    clauses.emplace_back();
    for (const iris::Value literal : clause)
      clauses.back().push_back(literal.integer());
  }
  if ((cnf.name() != "dimacs-cnf") ||
      (clauses !=
       std::vector<std::vector<std::int64_t>>{{1, -3, 2}, {}, {3}})) {
    std::cerr << "unexpected clauses\n";
    return EXIT_FAILURE;
  }
  const iris::Spec psplib = iris::Spec::parse(R"(type Count = 0..
line of "*"
line "file with basedata : {basedata:word}"
line "initial value random generator : {seed:int}"
line of "*"
line "projects : {_:1..1}"
line "jobs (incl. supersource/sink ) : {jobs:Count}"
check jobs >= 3 "project needs a job"
line "horizon : {horizon:Count}"
line "RESOURCES"
line "- renewable : {renewable:Count} R"
line "- nonrenewable : {nonrenewable:Count} N"
line "- doubly constrained : {doubly:Count} D"
let resources = renewable + nonrenewable + doubly
line of "*"
line "PROJECT INFORMATION:"
line "pronr. #jobs rel.date duedate tardcost MPM-Time"
line "{_:1..1} {actual:Count} {release:Count} {due:Count} {cost:Count} {mpm:Count}"
check actual == jobs - 2 "wrong job count"
line of "*"
line "PRECEDENCE RELATIONS:"
line "jobnr. #modes #successors successors"
precedence: [jobs as i] line {
  id: int
  check id == i + 1 "wrong job number"
  _: 1..1
  successors: [0..<jobs] 2..jobs
  check distinct(successors) "duplicate successor"
}
check size(precedence[jobs - 1].successors) == 0 "sink has successors"
line of "*"
type ResourceLabels = {
  _: [renewable as i] { expect "R", k: int, check k == i + 1 "wrong R" }
  _: [nonrenewable as i] { expect "N", k: int, check k == i + 1 "wrong N" }
  _: [doubly as i] { expect "D", k: int, check k == i + 1 "wrong D" }
}
line "REQUESTS/DURATIONS:"
line {
  expect "jobnr."
  expect "mode"
  expect "duration"
  _: ResourceLabels
}
line of "-"
requests: [jobs as i] line {
  id: int
  check id == i + 1 "wrong job number"
  _: 1..1
  duration: Count
  demand: [resources] Count
}
check requests[0].duration == 0 && requests[jobs - 1].duration == 0 "nonzero endpoint"
line of "*"
line "RESOURCEAVAILABILITIES:"
_: line ResourceLabels
capacity: line [resources] Count
line of "*"
)",
                                              "psplib.iris");
  const std::string project =
      R"(************************************************************************
file with basedata            : handmade1.bas
initial value random generator: 4711
************************************************************************
projects                      :  1
jobs (incl. supersource/sink ):  6
horizon                       :  10
RESOURCES
  - renewable                 :  2   R
  - nonrenewable              :  0   N
  - doubly constrained        :  0   D
************************************************************************
PROJECT INFORMATION:
pronr.  #jobs rel.date duedate tardcost  MPM-Time
    1      4      0        7        3        7
************************************************************************
PRECEDENCE RELATIONS:
jobnr.    #modes  #successors   successors
   1        1          2           2   3
   2        1          1           4
   3        1          2           4   5
   4        1          1           6
   5        1          1           6
)"
      "   6        1          0        \n"
      R"(************************************************************************
REQUESTS/DURATIONS:
jobnr. mode duration  R 1  R 2
------------------------------------------------------------------------
  1      1     0       0    0
  2      1     3       2    1
  3      1     2       1    3
  4      1     4       3    0
  5      1     1       2    2
  6      1     0       0    0
************************************************************************
RESOURCEAVAILABILITIES:
  R 1  R 2
    4    4
************************************************************************
)";
  const iris::Data schedule = psplib.read_text(project, "project.txt");
  std::vector<std::vector<std::int64_t>> successors;
  for (const iris::Value job : schedule["precedence"]) {
    successors.emplace_back();
    for (const iris::Value next : job["successors"])
      successors.back().push_back(next.integer());
  }
  if (successors != std::vector<std::vector<std::int64_t>>{
                        {2, 3}, {4}, {4, 5}, {6}, {6}, {}}) {
    std::cerr << "unexpected successors\n";
    return EXIT_FAILURE;
  }
  // The input of conformance case cases--format-psplib-short: job 3 without
  // its second successor
  std::string missing = project;
  const std::string_view third_job =
      "   3        1          2           4   5\n";
  missing.erase(missing.find(third_job) + third_job.size() - 5, 4);
  const auto shortened = psplib.try_read_text(missing, "short.txt");
  const iris::Path successor{std::string("precedence"), std::size_t{2},
                             std::string("successors"), std::size_t{1}};
  if (shortened ||
      (shortened.error().code() != iris::ErrorCode::InputMissing) ||
      (shortened.error().path() != successor) ||
      !shortened.error().input_span() ||
      (shortened.error().input_span()->start != 905) ||
      (shortened.error().input_span()->end != 905)) {
    std::cerr << "unexpected short successors\n";
    return EXIT_FAILURE;
  }
  if (!reads_matrices_as_expected() || !reads_sections_as_expected() ||
      !reads_routing_as_expected() || !reads_choices_as_expected() ||
      !reads_instances_as_expected() || !exports_dzn_as_expected() ||
      !builds_and_reads_through_handles())
    return EXIT_FAILURE;
  const iris::Data named =
      iris::Spec::parse("name: word\n").read_text("jobshop\n");
  if (named["name"].text() != std::string_view("jobshop")) {
    std::cerr << "unexpected word\n";
    return EXIT_FAILURE;
  }
  std::cout << "jobs " << (*data)["n"].integer() << ", total duration " << total
            << ", clauses " << clauses.size() << ", jobs with successors "
            << successors.size() << '\n';
  return EXIT_SUCCESS;
} catch (const std::exception &error) {
  // An error preparing the spec, or a failed allocation
  std::cerr << error.what() << '\n';
  return EXIT_FAILURE;
}
