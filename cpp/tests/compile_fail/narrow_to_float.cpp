// narrow converts to integer types only: a float target would not check.

#include <iris/iris.hpp>

#include <cstdint>

void read(const iris::Data &data) {
#ifdef IRIS_EXPECT_FAILURE
  (void)iris::narrow<double>(data.integer("n"));
#else
  (void)iris::narrow<int>(data.integer("n"));
#endif
}
