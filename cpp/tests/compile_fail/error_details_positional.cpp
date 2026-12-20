// ErrorDetails keeps the order of its members, so that a positional
// initializer stays valid: the call site of a builder's statement comes
// after the context. With IRIS_EXPECT_FAILURE the fifth initializer is a
// call site, which only a call site in that place would accept.

#include <iris/error.hpp>

#include <optional>
#include <source_location>
#include <utility>
#include <vector>

#if defined(__GNUC__)
// The initializer leaves the later members to their defaults on purpose
#pragma GCC diagnostic ignored "-Wmissing-field-initializers"
#endif

iris::Error positional_error() {
#ifndef IRIS_EXPECT_FAILURE
  iris::ErrorDetails details{std::nullopt, std::nullopt, std::nullopt,
                             std::nullopt, std::vector<iris::Witness>{}};
#else
  iris::ErrorDetails details{std::nullopt, std::nullopt, std::nullopt,
                             std::nullopt, std::source_location::current()};
#endif
  return {iris::ErrorCode::SourceSyntax, "unexpected token",
          std::move(details)};
}
