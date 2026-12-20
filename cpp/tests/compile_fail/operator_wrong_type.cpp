// Arithmetic takes numbers of one type: a word is no operand of `+`.

#include <iris/build.hpp>

void build() {
  using namespace iris::build;
  SpecBuilder b;
  auto n = b.field("n").read(int_());
  auto w = b.field("w").read(word());
#ifdef IRIS_EXPECT_FAILURE
  static_cast<void>(b.compute("sum", n + w));
#else
  static_cast<void>(b.compute("sum", n + n));
  static_cast<void>(w);
#endif
}
