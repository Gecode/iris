#pragma once

#include "diagnostics.hpp"

#include <iris/error.hpp>
#include <iris/library.hpp>

#include <cstddef>
#include <string_view>

namespace iris::detail {

/// The parts of a Library that preparation checks and locates errors in
struct LibraryAccess {
  /// Return the declaration of `library` as the text its errors point into
  static Text text(const Library &library) {
    return {.origin = library.origin(), .bytes = library.declaration()};
  }

  /// Return the source error `code` at the namespace of `library`
  static Error namespace_error(const Library &library, ErrorCode code,
                               std::string_view message) {
    return source_error(
        code, message, text(library),
        {library.name_start_, library.name_start_ + library.name_.size()});
  }

  /// Return `E-LIBRARY-CONSTANT` at the name of constant `i` of `library`
  static Error name_error(const Library &library, std::size_t i,
                          std::string_view message) {
    const Library::Location &at = library.locations_[i];
    return source_error(ErrorCode::LibraryConstant, message, text(library),
                        {at.name_start, at.name_end});
  }

  /// Return `E-LIBRARY-CONSTANT` at the value of constant `i` of `library`
  static Error value_error(const Library &library, std::size_t i,
                           std::string_view message) {
    const Library::Location &at = library.locations_[i];
    return source_error(ErrorCode::LibraryConstant, message, text(library),
                        {at.value_start, at.value_end});
  }

  /**
   * Throw `E-LIBRARY-CONSTANT` at the first constant of the typed builder
   * of `library` that parse() would not read back: a name that is not an
   * identifier or that an earlier constant has, a float that is not finite
   * or is subnormal, a string that is not UTF-8, or an integer that is not
   * representable. A parsed library passed these checks already.
   */
  static void check_constants(const Library &library);
};

} // namespace iris::detail
