// Data::get returns the type of the handle: an integer is no string.

#include <iris/handle.hpp>

#include <cstdint>
#include <string>
#include <string_view>

void read(const iris::Data &data) {
#ifdef IRIS_EXPECT_FAILURE
  constexpr iris::Field<std::int64_t> x("x");
  const std::string_view value = data.get(x);
#else
  constexpr iris::Field<std::string> x("x");
  const std::string_view value = data.get(x);
#endif
  static_cast<void>(value);
}
