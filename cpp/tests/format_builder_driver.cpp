// A conformance driver that reads with the format builders in cpp/examples.
//
// The first argument names a format directory under formats/, such as
// dimacs-cnf; the rest is the protocol of iris-driver:
//
//   iris-format-builder-driver jobshop read SPEC INPUT --version 1.0
//
// The driver answers with the spec that the function of the same name in
// snake case, dimacs_cnf() in examples/build_dimacs_cnf.hpp, builds, in place
// of the case's own spec, so the runner judges every case of the format
// against the builder. `iris-format-builder-driver --source FORMAT` prints the
// text that the builder builds.
//
// The builder prints its own layout, so a spec span of its answer selects
// other bytes than in the format's file, which the case records. The driver
// also answers the request with the case's own spec, and takes the spans of
// that answer when the two answers agree everywhere else and each pair of
// spans selects the same text (format_builder_spans.hpp). Every error with a
// spec span must name a line of the builder's header as its call site, and an
// error without one no call site. Otherwise the driver fails as the host, or
// answers with the builder's spans unchanged, so that the runner reports the
// difference.

#include "build_binpack.hpp"
#include "build_cvrplib.hpp"
#include "build_dimacs_cnf.hpp"
#include "build_dimacs_col.hpp"
#include "build_jobshop.hpp"
#include "build_nonogram.hpp"
#include "build_psplib.hpp"
#include "build_qaplib.hpp"
#include "build_sudoku.hpp"
#include "build_taillard.hpp"
#include "build_tsplib.hpp"
#include "build_tsptw.hpp"
#include "build_wcnf.hpp"
#include "driver.hpp"
#include "format_builder_spans.hpp"

#include <iris/build.hpp>
#include <iris/error.hpp>
#include <iris/library.hpp>
#include <iris/spec.hpp>

#include <algorithm>
#include <array>
#include <exception>
#include <expected>
#include <filesystem>
#include <format>
#include <iostream>
#include <optional>
#include <source_location>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>

namespace {

/// A format directory and the function that writes its reader into a
/// builder
struct FormatBuilder {
  std::string_view format;
  void (*write)(iris::build::SpecBuilder &b);
};

// clang-format off
constexpr std::array format_builders{
    FormatBuilder{"binpack", [](auto &b) { binpack(b); }},
    FormatBuilder{"cvrplib", [](auto &b) { cvrplib(b); }},
    FormatBuilder{"dimacs-cnf", [](auto &b) { dimacs_cnf(b); }},
    FormatBuilder{"dimacs-col", [](auto &b) { dimacs_col(b); }},
    FormatBuilder{"jobshop", [](auto &b) { jobshop(b); }},
    FormatBuilder{"nonogram", [](auto &b) { nonogram(b); }},
    FormatBuilder{"psplib", [](auto &b) { psplib(b); }},
    FormatBuilder{"qaplib", [](auto &b) { qaplib(b); }},
    FormatBuilder{"sudoku", [](auto &b) { sudoku(b); }},
    FormatBuilder{"taillard", [](auto &b) { taillard(b); }},
    FormatBuilder{"tsplib", [](auto &b) { tsplib(b); }},
    FormatBuilder{"tsptw", [](auto &b) { tsptw(b); }},
    FormatBuilder{"wcnf", [](auto &b) { wcnf(b); }},
};
// clang-format on

/// The builder of the format directory `format`, if there is one
std::optional<FormatBuilder> format_builder(std::string_view format) {
  const auto found =
      std::ranges::find(format_builders, format, &FormatBuilder::format);
  if (found == format_builders.end())
    return std::nullopt;
  return *found;
}

/// Whether `site` is a line of examples/build_NAME.hpp, with NAME the
/// format's name in snake case
bool is_in_header(const std::source_location &site, std::string_view format) {
  std::string name(format);
  std::ranges::replace(name, '-', '_');
  const std::filesystem::path file = site.file_name();
  return file.filename() == std::format("build_{}.hpp", name) &&
         file.parent_path().filename() == "examples";
}

/// Why an error of `errors` has a call site that does not fit its spec span,
/// if one has
std::optional<std::string> stray_call_site(std::span<const iris::Error> errors,
                                           std::string_view format) {
  for (const iris::Error &error : errors) {
    const auto &site = error.call_site();
    const std::string code(iris::code_name(error.code()));
    if (!error.spec_span() && site)
      return std::format("{} has no spec span but the call site {}:{}", code,
                         site->file_name(), site->line());
    if (error.spec_span() && (!site || !is_in_header(*site, format)))
      return std::format("{} at spec {}:{} has the call site {}", code,
                         error.spec_span()->line, error.spec_span()->column,
                         site ? site->file_name() : "none");
  }
  return std::nullopt;
}

/// Replaces the spec spans of `built`, the answer to the request in `argv`
/// with the spec whose text is `source`, with those of the answer with the
/// request's own spec, where translate_spans() allows it
void take_reference_spans(iris::driver::Answer &built, std::string_view source,
                          int argc, char **argv) {
  const iris::driver::Answer reference = iris::driver::answer(argc, argv);
  if (reference.status != built.status) {
    std::cerr << "iris-format-builder-driver: the statuses differ\n";
    return;
  }
  // The request names the spec file after the operation.
  const std::string reader = iris::driver::read_binary_file(argv[2]);
  auto translated = iris::format_builders::translate_spans(
      {.answer = built.output, .source = source},
      {.answer = reference.output, .source = reader});
  if (translated)
    built.output = std::move(*translated);
  else
    std::cerr << "iris-format-builder-driver: " << translated.error() << '\n';
}

/// Answers the request in `argv` with the spec that `builder` builds
iris::driver::Answer built_answer(const FormatBuilder &builder, int argc,
                                  char **argv) {
  std::string source;
  const auto build = [&](const std::string & /*spec_path*/,
                         std::span<const iris::Library> libraries)
      -> std::expected<iris::Spec, iris::Error> {
    iris::build::SpecBuilder b;
    builder.write(b);
    source = b.source();
    auto spec = b.try_build(libraries);
    if (!spec)
      throw std::runtime_error(spec.error().what());
    return std::move(*spec);
  };
  iris::driver::Answer built = iris::driver::answer(argc, argv, build);
  if (const auto stray = stray_call_site(built.errors, builder.format))
    throw std::runtime_error(*stray);
  if (built.output.contains("\"spec_span\":{"))
    take_reference_spans(built, source, argc, argv);
  return built;
}

/// Answers the command line `argv`: prints a built text, or answers a
/// request of the driver protocol
int respond(int argc, char **argv) {
  const bool prints_source =
      argc == 3 && std::string_view(argv[1]) == "--source";
  const int format_at = prints_source ? 2 : 1;
  if (argc <= format_at) {
    std::cerr << "usage: iris-format-builder-driver FORMAT REQUEST...\n"
                 "       iris-format-builder-driver --source FORMAT\n";
    return 2;
  }
  const auto builder = format_builder(argv[format_at]);
  if (!builder) {
    std::cerr << "iris-format-builder-driver: no builder for the format "
              << argv[format_at] << '\n';
    return 2;
  }
  if (prints_source) {
    iris::build::SpecBuilder b;
    builder->write(b);
    std::cout << b.source();
    return 0;
  }
  return iris::driver::run(argc - 1, argv + 1, [&](int count, char **request) {
    return built_answer(*builder, count, request);
  });
}

} // namespace

int main(int argc, char **argv) {
  try {
    return respond(argc, argv);
  } catch (const std::exception &error) {
    std::cerr << "iris-format-builder-driver: " << error.what() << '\n';
    return 3;
  }
}
