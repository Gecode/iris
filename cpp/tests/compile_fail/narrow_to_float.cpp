// narrow() converts to an integer type: a float is none.

#include <iris/iris.hpp>

#include <cstdint>

void read(const iris::Data &data) {
  constexpr iris::Field<std::int64_t> n("n");
#ifdef IRIS_EXPECT_FAILURE
  static_cast<void>(iris::narrow<double>(data.get(n)));
#else
  static_cast<void>(iris::narrow<int>(data.get(n)));
#endif
}
