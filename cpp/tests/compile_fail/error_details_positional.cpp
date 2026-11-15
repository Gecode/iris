// ErrorDetails keeps the order of its members across releases, so that a
// positional initializer that compiled against an earlier release still
// compiles: the fourth member is the context, not the caret that 0.1.x
// added after the others. With IRIS_EXPECT_FAILURE the fourth initializer
// is a number, which only a caret in that place would accept.

#include <iris/error.hpp>

#include <cstddef>
#include <optional>
#include <string>
#include <utility>

#if defined(__GNUC__)
// The initializer leaves the later members to their defaults on purpose
#pragma GCC diagnostic ignored "-Wmissing-field-initializers"
#endif

iris::Error positional_error() {
#ifndef IRIS_EXPECT_FAILURE
  iris::ErrorDetails details{std::nullopt, std::nullopt, std::string("x: 1"),
                             std::string("repeat [1 of 2]")};
#else
  iris::ErrorDetails details{std::nullopt, std::nullopt, std::string("x: 1"),
                             std::size_t{3}};
#endif
  return {iris::ErrorCode::ExpectedValue, "expected int, found 'x'",
          std::move(details)};
}
