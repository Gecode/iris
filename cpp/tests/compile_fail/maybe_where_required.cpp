// A Maybe handle gives an optional value, which is no value until checked.

#include <iris/handle.hpp>

#include <cstdint>

void read(const iris::Data &data) {
  constexpr iris::Field<std::int64_t, 0, iris::Presence::Maybe> w("w");
#ifdef IRIS_EXPECT_FAILURE
  const std::int64_t value = data.get(w);
#else
  const std::int64_t value = data.get(w).value_or(0);
#endif
  static_cast<void>(value);
}
