// An element of a flat array takes one index per level.

#include <iris/iris.hpp>

#include <cstdint>

void read(const iris::Data &data) {
  const iris::FlatArray<std::int64_t, 2> m = data.flat_ints<2>("m");
#ifdef IRIS_EXPECT_FAILURE
  (void)m.at(1);
#else
  (void)m.at(1, 0);
#endif
}
