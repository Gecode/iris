// narrow() of a column takes present integers: a Maybe column may have
// absent ones.

#include <iris/iris.hpp>

#include <cstdint>

void read(const iris::Data &data) {
#ifdef IRIS_EXPECT_FAILURE
  constexpr iris::Field<std::int64_t, 1, iris::Presence::Maybe> xs("xs");
  static_cast<void>(iris::narrow<int>(*data.get(xs)));
#else
  constexpr iris::Field<std::int64_t, 1> xs("xs");
  static_cast<void>(iris::narrow<int>(data.get(xs)));
#endif
}
