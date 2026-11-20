// narrow converts to integer types only: bool and the character types are
// not numbers.

#include <iris/iris.hpp>

#include <cstdint>

void read(const iris::Data &data) {
#ifdef IRIS_EXPECT_FAILURE
  (void)iris::narrow<bool>(data.ints("xs"));
#else
  (void)iris::narrow<unsigned char>(data.ints("xs"));
#endif
}
