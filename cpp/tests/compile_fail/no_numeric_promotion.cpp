// Iris 1.0 has no numeric promotion: an int and a float are no operands of
// one `+`, and floor() makes an int of a float.

#include <iris/build.hpp>

void build() {
  using namespace iris::build;
  SpecBuilder b;
  auto n = b.field("n").read(int_());
  auto f = b.field("f").read(float_());
#ifdef IRIS_EXPECT_FAILURE
  static_cast<void>(b.compute("sum", n + f));
#else
  static_cast<void>(b.compute("sum", n + floor(expr(f))));
#endif
}
