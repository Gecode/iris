// The ends of an int range are ints: a float is no end of one.

#include <iris/build.hpp>

void build() {
  using namespace iris::build;
  SpecBuilder b;
#ifdef IRIS_EXPECT_FAILURE
  static_cast<void>(b.field("n").read(range({.from = 0, .to = 2.5})));
#else
  static_cast<void>(b.field("n").read(range({.from = 0, .to = 2})));
#endif
}
