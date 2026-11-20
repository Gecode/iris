// Only arrays of numbers flatten: an array of strings has no flat form.

#include <iris/iris.hpp>

#include <string>

void read(const iris::Data &data) {
  constexpr iris::Field<std::string, 2> words("words");
#ifdef IRIS_EXPECT_FAILURE
  (void)data.get(words).flat();
#else
  (void)data.get(words)[0];
#endif
}
