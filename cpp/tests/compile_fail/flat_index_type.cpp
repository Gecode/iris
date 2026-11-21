// A flat array takes integer indices: bool and the character types are not
// indices.

#include <iris/iris.hpp>

#include <cstdint>

void read(const iris::Data &data) {
  const iris::FlatArray<std::int64_t, 2> m = data.flat_ints<2>("m");
#ifdef IRIS_EXPECT_FAILURE
  (void)m[true];
#else
  (void)m[1];
#endif
}
