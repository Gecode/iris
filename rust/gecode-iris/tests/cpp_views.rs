//! Generates a C++ view of every spec under the corpus roots, the 1.0 cases
//! and the format library, that `iris check` accepts, with its libraries,
//! plus specs with names that C++ spells differently, a depth beyond the
//! other languages' typed handles, and names around every width where a
//! declaration changes layout, and holds them to what they promise:
//!
//! - one program includes every view, so each compiles with the warnings of
//!   `cpp/` as errors, and pins with `static_assert` the type of each handle
//!   and of `data.get(handle)`, as the table of `<iris/handle.hpp>` gives
//!   them;
//! - the program reads each case that reads successfully, with its
//!   libraries, parameters and selector, and compares what every handle
//!   gives with untyped access to its path, so a handle that promises the
//!   wrong value type, depth or presence fails, since `data.get` checks
//!   them;
//! - with `IRIS_CLANG_FORMAT`, which names clang-format 22.1.8, every view is
//!   what clang-format writes with `cpp/.clang-format`, and with
//!   `IRIS_CLANG_TIDY`, clang-tidy 22.1.8 accepts every view with
//!   `cpp/.clang-tidy` (on macOS, export `SDKROOT` for it).
//!
//! The program builds as `cpp_build` describes, which is how the CTest test
//! `generated-views` passes on a build's compiler and flags.
mod cpp_build;
mod round_trip;

use cpp_build::{CmakeProject, cmake_path, expect_success, regex_escape, view_handles};
use gecode_iris::Spec;
use gecode_iris_cli::{CheckedSpec, check_spec_with_libraries, protocol::parse_params};
use gecode_iris_conformance::case::{Operation, Selector};
use gecode_iris_gen::{
    Language,
    program::{Cell, Value},
    view::{HandleSpec, handles, view},
    view_code_from,
};
use round_trip::{ARM_TYPES, ARM_TYPES_INPUTS, corpus, outcome};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// A view header and the handles it declares.
struct Header {
    /// The header's namespace, which is also its file name.
    name: String,
    /// Each handle with its identifier in the header.
    handles: Vec<(HandleSpec, String)>,
}

/// One read that the program compares.
struct Read {
    header: String,
    spec: PathBuf,
    libraries: Vec<PathBuf>,
    input: PathBuf,
    params: Vec<(String, String)>,
    selector: Option<Selector>,
    all: bool,
}

/// Reaches beyond the widest identifier and past a full line of the path.
const LONGEST_NAME: usize = 130;

/// Fields named like C++ keywords, macros and the names a header must not
/// take, which the identifiers must spell another way.
const SPELLINGS: &[&str] = &[
    "class",
    "auto",
    "namespace",
    "return",
    "template",
    "assert",
    "errno",
    "NULL",
    "EOF",
    "std",
    "iris",
    "b",
    "count",
    "e1",
    "aB",
    "Field",
    "int_",
    "detail",
];

/// A depth above the deepest typed handle of the other languages, which C++
/// has.
fn deep_spec() -> String {
    format!("v: {}int\n", "[1] ".repeat(9))
}

/// Names of every length around the widths where a declaration changes
/// layout, for kinds of handle type from the narrowest to the widest.
fn widths_spec() -> String {
    let mut spec = String::new();
    for length in 1..=LONGEST_NAME {
        let name = "n".repeat(length);
        writeln!(spec, "{name}_i: int").unwrap();
        writeln!(spec, "{name}_f: [1] [1] [1] float").unwrap();
    }
    spec.push_str("sections until eof {\n");
    for length in 1..=LONGEST_NAME {
        let name = "n".repeat(length);
        writeln!(spec, "  optional {name}_s: \"S{length}\" word").unwrap();
    }
    spec.push_str("}\n");
    spec
}

#[test]
#[ignore = "needs CMake and a C++23 compiler"]
fn cpp_views_compile_and_read_the_same_data_as_untyped_access() {
    let project = Project::new();
    let mut headers = Vec::new();
    let mut reads = Vec::new();
    for spec in corpus() {
        let Some(libraries) = spec.libraries() else {
            continue;
        };
        let origin = spec.path.to_string_lossy();
        let Ok(checked) = check_spec_with_libraries(&spec.bytes, &origin, &libraries) else {
            continue;
        };
        let header = project.write_view(&format!("view_{}", headers.len()), &checked);
        let parsed = Spec::parse_with_libraries(&spec.bytes, &origin, &libraries).unwrap();
        for case in &spec.cases {
            if outcome(&parsed, case).1.is_empty() {
                continue;
            }
            let params = parse_params(case.params.as_deref().unwrap_or("{}")).unwrap();
            reads.push(Read {
                header: header.name.clone(),
                spec: spec.path.clone(),
                libraries: spec.library_paths.clone(),
                input: case.input.clone().unwrap(),
                params: params.pairs().to_vec(),
                selector: case.selector.clone(),
                all: case.operation == Operation::ReadAll,
            });
        }
        headers.push(header);
    }
    let corpus_views = headers.len();
    assert!(
        corpus_views >= 130,
        "too few accepted specs: {corpus_views}"
    );
    assert!(reads.len() >= 100, "too few reads: {}", reads.len());

    let spellings: String = SPELLINGS
        .iter()
        .map(|name| format!("{name}: int\n"))
        .collect();
    let spelling_input = (1..=SPELLINGS.len()).map(|n| format!("{n} ")).collect();
    let widths_input = format!("{}\nS7 w\n", "1 1.5 ".repeat(LONGEST_NAME));
    let mut extras = vec![
        ("view_spellings".to_owned(), spellings, spelling_input),
        ("view_deep".to_owned(), deep_spec(), "7".to_owned()),
        ("view_widths".to_owned(), widths_spec(), widths_input),
    ];
    for (number, input) in ARM_TYPES_INPUTS.iter().enumerate() {
        let name = format!("view_arm_types_{number}");
        extras.push((name, ARM_TYPES.to_owned(), (*input).to_owned()));
    }
    for (name, spec, input) in extras {
        let name = name.as_str();
        let path = project.root().join("extra").join(format!("{name}.iris"));
        fs::write(&path, &spec).unwrap();
        let checked = check_spec_with_libraries(spec.as_bytes(), name, &[])
            .unwrap_or_else(|error| panic!("extra spec {name}: {error}\n{spec}"));
        headers.push(project.write_view(name, &checked));
        let input_path = project.root().join("extra").join(format!("{name}.txt"));
        fs::write(&input_path, input).unwrap();
        reads.push(Read {
            header: name.to_owned(),
            spec: path,
            libraries: Vec::new(),
            input: input_path,
            params: Vec::new(),
            selector: None,
            all: false,
        });
    }

    if let Some(clang_format) = std::env::var_os("IRIS_CLANG_FORMAT") {
        project.format(&clang_format, &headers);
        println!("clang-format: clean");
    }
    if let Some(clang_tidy) = std::env::var_os("IRIS_CLANG_TIDY") {
        project.tidy(&clang_tidy, &headers);
        println!("clang-tidy: clean");
    }
    fs::write(
        project.root().join("compare.cpp"),
        compare_source(&headers, &reads),
    )
    .unwrap();
    let mut lists = project.cmake.lists_head("iris_cpp_views");
    lists.push_str("program(compare compare.cpp)\n");
    fs::write(project.root().join("CMakeLists.txt"), lists).unwrap();
    project.cmake.build();
    let output = expect_success(
        Command::new(project.cmake.executable("compare")),
        "the comparison program",
    );
    let words: Vec<&str> = output.split_whitespace().collect();
    let counts: BTreeMap<&str, usize> = words
        .chunks(2)
        .map(|pair| (pair[0], pair[1].parse().unwrap()))
        .collect();
    let handles: usize = headers.iter().map(|header| header.handles.len()).sum();
    println!(
        "C++ views: {} views ({corpus_views} of the corpus), {handles} handles, {} reads, {} \
         entries compared",
        headers.len(),
        counts["reads"],
        counts["entries"]
    );
    assert_eq!(counts["reads"], reads.len());
    assert!(
        counts["entries"] >= 700,
        "too few entries: {}",
        counts["entries"]
    );
}

/// A CMake project of the views and the program that compares them,
/// outside the repository.
struct Project {
    cmake: CmakeProject,
}

impl Project {
    fn new() -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cpp-views");
        // Views of an earlier run must not survive; the build directory may.
        for directory in ["views", "extra"] {
            let path = root.join(directory);
            if path.exists() {
                fs::remove_dir_all(&path).unwrap();
            }
            fs::create_dir_all(path).unwrap();
        }
        Self {
            cmake: CmakeProject {
                root,
                repo: cpp_build::repository(),
            },
        }
    }

    fn root(&self) -> &Path {
        &self.cmake.root
    }

    fn header_path(&self, name: &str) -> PathBuf {
        self.root().join("views").join(format!("{name}.hpp"))
    }

    /// Write the view of a checked spec as the namespace `name`.
    fn write_view(&self, name: &str, checked: &CheckedSpec) -> Header {
        let origin = format!("{name}.iris");
        let text = view_code_from(&checked.parsed, &checked.analysis, Language::Cpp, &origin)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        fs::write(self.header_path(name), &text).unwrap();
        let specs = handles(view(&checked.analysis).unwrap().schema);
        let identifiers: BTreeMap<String, String> = view_handles(&text)
            .into_iter()
            .map(|(identifier, path)| (path, identifier))
            .collect();
        assert_eq!(
            identifiers.len(),
            specs.len(),
            "{name}: one handle per entry"
        );
        let handles = specs
            .into_iter()
            .map(|spec| {
                let identifier = identifiers[&spec.path.join(".")].clone();
                (spec, identifier)
            })
            .collect();
        Header {
            name: name.to_owned(),
            handles,
        }
    }

    /// Every view is what clang-format writes.
    fn format(&self, clang_format: &OsString, headers: &[Header]) {
        let style = format!(
            "--style=file:{}",
            self.cmake.repo.join("cpp/.clang-format").display()
        );
        for chunk in headers.chunks(200) {
            let mut command = Command::new(clang_format);
            command.args([style.as_str(), "--dry-run", "--Werror"]);
            command.args(chunk.iter().map(|header| self.header_path(&header.name)));
            expect_success(command, "clang-format --dry-run --Werror");
        }
    }

    /// Every view passes clang-tidy, through a source that includes them all.
    fn tidy(&self, clang_tidy: &OsString, headers: &[Header]) {
        let source = self.root().join("tidy.cpp");
        let mut text = String::new();
        for header in headers {
            writeln!(text, "#include \"views/{}.hpp\"", header.name).unwrap();
        }
        fs::write(&source, text).unwrap();
        let views = self.root().join("views");
        let mut command = Command::new(clang_tidy);
        command.args([
            format!(
                "--config-file={}",
                self.cmake.repo.join("cpp/.clang-tidy").display()
            ),
            format!("--header-filter={}/", regex_escape(&cmake_path(&views))),
            "--quiet".to_owned(),
            "--extra-arg=-std=c++23".to_owned(),
            format!(
                "--extra-arg=-I{}",
                self.cmake.repo.join("cpp/include").display()
            ),
        ]);
        command.arg(&source);
        expect_success(command, "clang-tidy");
    }
}

/// The C++ type of a handle's value type.
fn value_type(value: Value) -> &'static str {
    match value {
        Value::Int => "std::int64_t",
        Value::BigInt => "iris::BigInt",
        Value::Float => "double",
        Value::Bool => "bool",
        Value::Str => "std::string",
        Value::Record => "iris::Record",
        Value::Matrix(Cell::Int) => "iris::Matrix<std::int64_t>",
        Value::Matrix(Cell::Float) => "iris::Matrix<double>",
        Value::Matrix(Cell::BigInt) => "iris::Matrix<iris::BigInt>",
        Value::Dyn => "iris::Dynamic",
    }
}

/// The view of one value of a value type.
fn leaf_view(value: Value) -> &'static str {
    match value {
        Value::Int => "std::int64_t",
        Value::BigInt | Value::Str => "std::string_view",
        Value::Float => "double",
        Value::Bool => "bool",
        Value::Record | Value::Dyn => "iris::Value",
        Value::Matrix(Cell::Int) => "iris::IntMatrix",
        Value::Matrix(Cell::Float) => "iris::FloatMatrix",
        Value::Matrix(Cell::BigInt) => "iris::BigIntMatrix",
    }
}

/// The handle's type and the type of `data.get` of it, as the table of
/// `<iris/handle.hpp>` documents them.
fn expected_types(handle: &HandleSpec) -> (String, String) {
    let value = value_type(handle.value);
    let presence = if handle.maybe {
        "iris::Presence::Maybe"
    } else {
        "iris::Presence::Required"
    };
    let wrap = |view: String| {
        if handle.maybe {
            format!("std::optional<{view}>")
        } else {
            view
        }
    };
    let (depth, get) = match handle.depth {
        None => (
            "iris::dynamic_depth".to_owned(),
            format!("iris::Values<{value}>"),
        ),
        Some(0) => ("0".to_owned(), wrap(leaf_view(handle.value).to_owned())),
        Some(1) => (
            "1".to_owned(),
            wrap(format!("iris::Column<{value}, {presence}>")),
        ),
        Some(depth) => (
            depth.to_string(),
            wrap(format!("iris::Rows<{value}, {depth}, {presence}>")),
        ),
    };
    (format!("iris::Field<{value}, {depth}, {presence}>"), get)
}

/// A C++ string literal of `text`, which has no characters that the two
/// languages escape differently.
fn literal(text: &str) -> String {
    format!("{text:?}")
}

/// The comparison program: a function per view that pins the types of its
/// handles and compares each with untyped access, and a table of reads. A
/// view without a successful read still compiles its assertions.
fn compare_source(headers: &[Header], reads: &[Read]) -> String {
    let mut text = String::from("// NOLINTBEGIN\n");
    for header in headers {
        writeln!(text, "#include \"views/{}.hpp\"", header.name).unwrap();
    }
    text.push_str(PRELUDE);
    for header in headers {
        writeln!(
            text,
            "[[maybe_unused]] void compare_{}([[maybe_unused]] const iris::Data &data) {{",
            header.name
        )
        .unwrap();
        for (handle, identifier) in &header.handles {
            let (field, get) = expected_types(handle);
            let qualified = format!("{}::{identifier}", header.name);
            writeln!(
                text,
                "  static_assert(std::same_as<std::remove_cvref_t<decltype({qualified})>, \
                 {field}>);\n  \
                 static_assert(std::same_as<decltype(data.get({qualified})), {get}>);\n  \
                 entry(data, {qualified});"
            )
            .unwrap();
        }
        text.push_str("}\n\n");
    }
    text.push_str("const std::vector<Read> &reads() {\n  static const std::vector<Read> table{\n");
    for read in reads {
        let libraries: Vec<String> = read
            .libraries
            .iter()
            .map(|path| literal(&cmake_path(path)))
            .collect();
        let params: Vec<String> = read
            .params
            .iter()
            .map(|(name, value)| format!("{{{}, {}}}", literal(name), literal(value)))
            .collect();
        let selector = match &read.selector {
            None => "std::nullopt".to_owned(),
            Some(Selector::Index(index)) => format!("iris::Selector::index({index})"),
            Some(Selector::KeyInt(key)) => {
                format!("iris::Selector::key(std::int64_t{{{key}}})")
            }
            Some(Selector::KeyString(key)) => {
                format!("iris::Selector::key(std::string_view({}))", literal(key))
            }
        };
        writeln!(
            text,
            "      {{{}, {{{}}}, {}, {{{}}}, {selector}, {}, compare_{}}},",
            literal(&cmake_path(&read.spec)),
            libraries.join(", "),
            literal(&cmake_path(&read.input)),
            params.join(", "),
            read.all,
            read.header
        )
        .unwrap();
    }
    text.push_str("  };\n  return table;\n}\n\n} // namespace\n");
    text.push_str(MAIN);
    text.push_str("// NOLINTEND\n");
    text
}

/// What the program declares before the comparison functions: how a typed
/// view and untyped access describe what they give, which must agree.
const PRELUDE: &str = r#"
#include <iris/iris.hpp>

#include <concepts>
#include <cstddef>
#include <cstdint>
#include <exception>
#include <format>
#include <fstream>
#include <iostream>
#include <iterator>
#include <optional>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

namespace {

std::size_t entries = 0;

std::string quoted(std::string_view text) {
  return "\"" + std::string(text) + "\"";
}

template <class T> struct IsOptional : std::false_type {};
template <class T> struct IsOptional<std::optional<T>> : std::true_type {};
template <class T> struct IsValues : std::false_type {};
template <class V> struct IsValues<iris::Values<V>> : std::true_type {};

std::string walk(const iris::Value &value,
                 std::span<const std::string_view> path, bool in_arm);

template <class M> std::string matrix(const M &cells) {
  std::string text = std::format("{}x{}[", cells.rows(), cells.columns());
  for (std::size_t row = 0; row < cells.rows(); ++row)
    for (std::size_t column = 0; column < cells.columns(); ++column) {
      if ((row != 0) || (column != 0))
        text += ", ";
      if constexpr (std::same_as<M, iris::BigIntMatrix>)
        text += quoted(cells.cell(row, column));
      else
        text += std::format("{}", cells.cells()[(row * cells.columns()) + column]);
    }
  return text + "]";
}

/// What a typed view gives
template <class T> std::string describe(const T &view) {
  if constexpr (IsOptional<T>::value) {
    return view ? describe(*view) : std::string("absent");
  } else if constexpr (std::same_as<T, std::int64_t> ||
                       std::same_as<T, double>) {
    return std::format("{}", view);
  } else if constexpr (std::same_as<T, bool>) {
    return view ? "true" : "false";
  } else if constexpr (std::same_as<T, std::string_view>) {
    return quoted(view);
  } else if constexpr (std::same_as<T, iris::Value>) {
    return walk(view, {}, false);
  } else if constexpr (std::same_as<T, iris::IntMatrix> ||
                       std::same_as<T, iris::FloatMatrix> ||
                       std::same_as<T, iris::BigIntMatrix>) {
    return matrix(view);
  } else if constexpr (IsValues<T>::value) {
    if (const auto size = view.size()) {
      std::string text = "[";
      for (std::size_t i = 0; i < *size; ++i)
        text += (i == 0 ? "" : ", ") + describe(*view[i]);
      return text + "]";
    }
    const auto value = view.value();
    return value ? describe(*value) : std::string("absent");
  } else {
    std::string text = "[";
    bool first = true;
    for (const auto &element : view) {
      text += (first ? "" : ", ") + describe(element);
      first = false;
    }
    return text + "]";
  }
}

/// One value as untyped access gives it
std::string leaf(const iris::Value &value) {
  switch (value.kind()) {
  case iris::Kind::Int:
    return describe(value.integer());
  case iris::Kind::BigInt:
    return quoted(value.bigint());
  case iris::Kind::Float:
    return describe(value.number());
  case iris::Kind::Bool:
    return describe(value.boolean());
  case iris::Kind::String:
    return quoted(value.text());
  case iris::Kind::Matrix:
    switch (value.schema().element().kind()) {
    case iris::Kind::Float:
      return matrix(value.float_matrix());
    case iris::Kind::BigInt:
      return matrix(value.bigint_matrix());
    default:
      return matrix(value.int_matrix());
    }
  default: {
    std::string text = value.kind() == iris::Kind::Variant
                           ? std::string(value.tag()) + "{"
                           : std::string("{");
    bool first = true;
    for (const auto &field : value.fields()) {
      text += (first ? "" : ", ") + std::string(field.name) + ": " +
              walk(field.value, {}, false);
      first = false;
    }
    return text + "}";
  }
  }
}

/// The value at `path` below `value`, each array on the way a list, as
/// untyped access gives it: a field that the selected arm lacks is absent
std::string walk(const iris::Value &value,
                 std::span<const std::string_view> path, bool in_arm) {
  if (value.schema().optional() && !value.present())
    return "absent";
  if (value.kind() == iris::Kind::Array) {
    std::string text = "[";
    bool first = true;
    for (const iris::Value element : value) {
      text += (first ? "" : ", ") + walk(element, path, in_arm);
      first = false;
    }
    return text + "]";
  }
  if (path.empty())
    return leaf(value);
  in_arm = in_arm || (value.kind() == iris::Kind::Variant);
  std::optional<iris::Value> field;
  try {
    field = value.field(path.front());
  } catch (const iris::AccessError &) {
    if (!in_arm)
      throw;
    return "absent";
  }
  return walk(*field, path.subspan(1), in_arm);
}

std::vector<std::string_view> split(std::string_view path) {
  std::vector<std::string_view> names;
  for (std::size_t dot = path.find('.'); dot != std::string_view::npos;
       dot = path.find('.')) {
    names.push_back(path.substr(0, dot));
    path.remove_prefix(dot + 1);
  }
  names.push_back(path);
  return names;
}

/// Compare what a handle gives with untyped access to its path
template <class H> void entry(const iris::Data &data, const H &handle) {
  const std::string typed = describe(data.get(handle));
  const std::vector<std::string_view> path = split(handle.path());
  const std::string untyped = walk(data.root(), path, false);
  if (typed != untyped)
    throw std::runtime_error(std::string(handle.path()) + ": " + typed +
                             " is not " + untyped);
  ++entries;
}

std::string contents(std::string_view path) {
  std::ifstream file{std::string(path), std::ios::binary};
  return {std::istreambuf_iterator<char>(file), {}};
}

struct Read {
  std::string_view spec;
  std::vector<std::string_view> libraries;
  std::string_view input;
  std::vector<std::pair<std::string_view, std::string_view>> params;
  std::optional<iris::Selector> selector;
  bool all;
  void (*compare)(const iris::Data &);
};

"#;

/// Read each case through its spec and compare every handle of the view.
const MAIN: &str = r#"
int main() {
  std::size_t count = 0;
  std::size_t failures = 0;
  for (const Read &read : reads()) {
    try {
      std::vector<iris::Library> libraries;
      for (const std::string_view path : read.libraries)
        libraries.push_back(iris::Library::parse(contents(path), path));
      const iris::Spec spec = iris::Spec::load(read.spec, libraries);
      iris::Params params;
      for (const auto &[name, value] : read.params)
        params.set(name, value);
      if (read.all) {
        const iris::Instances instances = spec.read_all(read.input, params);
        for (std::size_t i = 0; i < instances.size(); ++i)
          read.compare(instances[i]);
      } else if (read.selector) {
        read.compare(spec.read(read.input, *read.selector, params));
      } else {
        read.compare(spec.read(read.input, params));
      }
      ++count;
    } catch (const std::exception &failure) {
      ++failures;
      std::cerr << read.input << ": " << failure.what() << "\n";
    }
  }
  std::cout << "reads " << count << " entries " << entries << "\n";
  return failures == 0 ? 0 : 1;
}
"#;
