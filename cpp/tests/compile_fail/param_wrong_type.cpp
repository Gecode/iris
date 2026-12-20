// A parameter takes values of its type: an int parameter takes no float.

#include <iris/build.hpp>
#include <iris/params.hpp>

void build() {
  using namespace iris::build;
  SpecBuilder b;
  auto scale = b.param_or("scale", int_(), 3);
  iris::Params params;
#ifdef IRIS_EXPECT_FAILURE
  params.set(scale, 1.5);
#else
  params.set(scale, 3);
#endif
}
