// A `let` binding is no field of the result, so no handle reads it.

#include <iris/build.hpp>

void read(const iris::Data &data) {
  using namespace iris::build;
  SpecBuilder b;
  auto n = b.field("n").read(int_());
  auto twice = b.let("twice", n * 2);
#ifdef IRIS_EXPECT_FAILURE
  static_cast<void>(data.get(twice));
#else
  static_cast<void>(data.get(n));
  static_cast<void>(twice);
#endif
}
