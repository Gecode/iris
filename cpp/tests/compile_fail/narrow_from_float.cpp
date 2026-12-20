// narrow() converts the integers of the data: a float is none.

#include <iris/iris.hpp>

void read(const iris::Data &data) {
#ifdef IRIS_EXPECT_FAILURE
  constexpr iris::Field<double> x("x");
#else
  constexpr iris::Field<std::int64_t> x("x");
#endif
  static_cast<void>(iris::narrow<int>(data.get(x)));
}
