// The members of a language error: its code and class, the path of the
// value, where it is in the reader spec and the input, and the values around
// a failed check.

#include "print.hpp"

#include <iris/iris.hpp>

#include <format>
#include <optional>
#include <print>
#include <string>
#include <vector>

namespace {

/// `span` as `origin:line:column, bytes start..end`, or `nowhere`
std::string where(const std::optional<iris::Span> &span) {
  if (!span)
    return "nowhere";
  return std::format("{}:{}:{}, bytes {}..{}", span->origin, span->line,
                     span->column, span->start, span->end);
}

} // namespace

int main() {
  const std::string cases = "conformance/cases/1.0/";
  const iris::Spec spec = iris::Spec::load(
      cases + "spec-examples/README--opening-jobshop/spec.iris");
  for (const char *example :
       {"opening-jobshop-duplicate", "opening-jobshop-missing-duration"}) {
    try {
      (void)spec.read(std::format("{}read/{}/input.bin", cases, example));
    } catch (const iris::Error &error) {
      std::println("{} {} {}: {}", iris::code_name(error.code()),
                   iris::class_name(error.error_class()),
                   path_text(error.path()), error.message());
      std::println("  input {}", where(error.input_span()));
      std::println("  spec {}", where(error.spec_span()));
    }
  }

  // A failed check names the values around its witness.
  const std::string example =
      cases + "spec-examples/cases--taillard-catalog-spans";
  const iris::Catalog catalog =
      iris::Spec::load(example + "/spec.iris").catalog(example + "/input.bin");
  if (const iris::Error *rejection = catalog[1].rejection()) {
    std::println("{}: {}", path_text(rejection->path()), rejection->message());
    for (const iris::Witness &witness : rejection->context())
      std::println("  around {}, {}", path_text(witness.path),
                   where(witness.input_span));
  }
}
