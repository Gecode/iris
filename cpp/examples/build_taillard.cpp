#include "build_taillard.hpp"
#include "print.hpp"

#include <iris/iris.hpp>

#include <cstdint>
#include <format>
#include <print>
#include <utility>

int main() {
  iris::build::SpecBuilder b;
  const TaillardHandles shop = taillard(b);
  const iris::Spec spec = b.build();

  // An instance is selected by its index in the file or by its seed.
  for (const auto &[example, selector] :
       {std::pair{"flow-shop-second", iris::Selector::index(1)},
        std::pair{"seed-selector", iris::Selector::key(5678)},
        std::pair{"job-shop", iris::Selector::index(0)}}) {
    const iris::Data data = spec.read(
        std::format("formats/taillard/cases/{}/input.txt", example), selector);
    std::println("{}: {} shop {}, {} jobs on {} machines", example,
                 data.get(shop.shop).tag(), data.get(shop.seed),
                 data.get(shop.jobs), data.get(shop.machines));
    std::println("  bounds {}..{}, machine seed {}", data.get(shop.lower),
                 data.get(shop.upper), shown(data.get(shop.machine_seed)));
    std::println("  by machine {}", shown(data.get(shop.duration_by_machine)));
    std::println("  by job {}", shown(data.get(shop.duration_by_job)));
    std::println("  machine order {}", shown(data.get(shop.order)));
  }

  // The catalog keys each instance by its seed and keeps its first failed
  // check.
  for (const iris::CatalogEntry &entry :
       spec.catalog("formats/taillard/cases/job-shop-catalog/input.txt")) {
    const std::string seed = shown(entry.key());
    if (const iris::Error *rejection = entry.rejection()) {
      std::println("{}: rejected, {} at {}", seed, rejection->message(),
                   path_text(rejection->path()));
    } else {
      std::println("{}: accepted", seed);
    }
  }

  try {
    (void)spec.read("formats/taillard/cases/repeated-machine/input.txt",
                    iris::Selector::index(1));
  } catch (const iris::Error &error) {
    print_error(error); // the call site is the check of the machine order
  }
}
