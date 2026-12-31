#include "build_binpack.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <cstdint>
#include <format>
#include <print>
#include <string>
#include <vector>

namespace {

/// `tenths` as a decimal number with one place, such as 36.6
std::string decimal(std::int64_t tenths) {
  return std::format("{}.{}", tenths / 10, tenths % 10);
}

} // namespace

int main() {
  iris::build::SpecBuilder b;
  const BinpackHandles packing = binpack(b);
  const iris::Spec spec = b.build();

  const std::vector<iris::Data> problems{
      spec.read("formats/binpack/cases/uniform-by-name/input.txt",
                iris::Selector::key("u8_01")),
      spec.read("formats/binpack/cases/triplets/input.txt")};
  for (const iris::Data &data : problems) {
    std::vector<std::string> sizes;
    for (const std::int64_t size : data.get(packing.sizes))
      sizes.push_back(decimal(size));
    std::println("{}: {} items", data.get(packing.name), sizes.size());
    std::println("  capacity {}, at best {} bins",
                 decimal(data.get(packing.capacity)),
                 data.get(packing.best_bins));
    std::println("  sizes {}", list(sizes));
  }

  // A catalog keys every problem and rejects the ones that fail a check.
  const std::string path = "formats/binpack/cases/catalog/input.txt";
  for (const iris::CatalogEntry &entry : spec.catalog(path)) {
    const std::string name = shown(entry.key());
    if (const iris::Error *rejection = entry.rejection())
      std::println("{}: rejected, {}", name,
                   iris::code_name(rejection->code()));
    else
      std::println("{}: accepted", name);
  }

  try {
    (void)spec.read(path, iris::Selector::key("u5_01"));
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the check that every item fits
  }
}
