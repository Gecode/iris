// A row of a flat array has one level fewer than the array.

#include <iris/iris.hpp>

#include <cstdint>

void read(const iris::Data &data) {
  const iris::FlatArray<std::int64_t, 2> m = data.flat_ints<2>("m");
#ifdef IRIS_EXPECT_FAILURE
  const iris::FlatArray<std::int64_t, 2> row = m[0];
#else
  const iris::FlatArray<std::int64_t, 1> row = m[0];
#endif
  (void)row;
}
