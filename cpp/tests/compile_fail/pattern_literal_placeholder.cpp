// A pattern without arguments has no `{}`.

#include <iris/build.hpp>

void build() {
  using namespace iris::build;
  SpecBuilder b;
#ifdef IRIS_EXPECT_FAILURE
  b.line(pattern("n = {}"));
#else
  b.line(pattern("n = {{}}"));
#endif
}
