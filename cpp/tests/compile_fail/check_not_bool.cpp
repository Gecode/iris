// A check takes a condition: an int is none.

#include <iris/build.hpp>

void build() {
  using namespace iris::build;
  SpecBuilder b;
  auto n = b.field("n").read(int_());
#ifdef IRIS_EXPECT_FAILURE
  b.check(n, "nonzero");
#else
  b.check(n != 0, "nonzero");
#endif
}
