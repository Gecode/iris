// narrow takes the integers the data holds: a float would be truncated to
// an integer before the check.

#include <iris/iris.hpp>

void read(const iris::Data &data) {
#ifdef IRIS_EXPECT_FAILURE
  (void)iris::narrow<int>(data.number("x"));
#else
  (void)iris::narrow<int>(data.integer("x"));
#endif
}
