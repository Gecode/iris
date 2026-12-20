// A brace of a pattern is part of `{}`, `{{` or `}}`.

#include <iris/build.hpp>

void build() {
  using namespace iris::build;
  SpecBuilder b;
  auto x = b.capture("x", int_());
#ifdef IRIS_EXPECT_FAILURE
  b.line(pattern("{x} {}", x));
#else
  b.line(pattern("{{x}} {}", x));
#endif
}
