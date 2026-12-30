#include <iris/build.hpp>

#include <cstdint>
#include <exception>
#include <iostream>
#include <utility>

namespace {

using namespace iris::build;

struct Handles {
  Field<std::int64_t> n;
  Field<std::int64_t, 1> values;
};

std::pair<SpecBuilder, Handles> builder() {
  SpecBuilder b;
  auto limit = b.param_or("limit", range({.from = 1}),
                          member(name("Gecode"), "max_int"));
  auto n = b.field("n").read(range({.from = 1, .to = limit}));
  auto values = b.field("values").each(n).read(int_());
  Handles handles{
      .n = n,
      .values = values,
  };
  return {std::move(b), handles};
}

} // namespace

int main() {
  try {
    std::cout << builder().first.source();
  } catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
  }
  return 0;
}
