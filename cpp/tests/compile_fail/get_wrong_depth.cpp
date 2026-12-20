// A handle of depth 1 gives a column, not one value.

#include <iris/handle.hpp>

#include <cstdint>

void read(const iris::Data &data) {
  constexpr iris::Field<std::int64_t, 1> row("row");
#ifdef IRIS_EXPECT_FAILURE
  const std::int64_t value = data.get(row);
#else
  const std::int64_t value = data.get(row)[0];
#endif
  static_cast<void>(value);
}
