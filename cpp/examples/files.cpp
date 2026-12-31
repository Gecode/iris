// Read a file of several instances: a catalog, a selection by key or by
// index, and every instance at once.

#include "print.hpp"

#include <iris/iris.hpp>

#include <format>
#include <print>
#include <string>
#include <tuple>
#include <vector>

int main() {
  const std::string cases = "conformance/cases/1.0/spec-examples";
  const std::string rejections = cases + "/cases--catalog-rejections";
  const iris::Spec spec = iris::Spec::load(rejections + "/spec.iris");
  const std::string path = rejections + "/input.bin";

  // A catalog lists every instance with its key and first failed check.
  for (const iris::CatalogEntry &entry : spec.catalog(path)) {
    const iris::Error *rejection = entry.rejection();
    std::println("{} {} {}", entry.index(), shown(entry.key()),
                 rejection ? rejection->message() : "accepted");
  }

  // A read selects one instance by key or by index.
  std::println("{} {}",
               spec.read(path, iris::Selector::key("C"))["value"].integer(),
               spec.read(path, iris::Selector::index(0))["value"].integer());
  try {
    (void)spec.read(path, iris::Selector::key("B"));
  } catch (const iris::Error &error) {
    std::println("{} {} {}", iris::code_name(error.code()),
                 shown(error.instance()), path_text(error.path()));
  }

  // read_all reads every instance of a file whose instances all pass.
  const std::string shared = cases + "/cases--all-shared-fields";
  const iris::Instances instances =
      iris::Spec::load(shared + "/spec.iris").read_all(shared + "/input.bin");
  std::vector<std::string> rows;
  for (const iris::Data instance : instances)
    rows.push_back(std::format("({}, {}, {})", instance["count"].integer(),
                               instance["name"].text(),
                               instance["value"].integer()));
  std::println("{}", list(rows));
}
