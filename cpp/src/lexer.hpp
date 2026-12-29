#pragma once

#include "diagnostics.hpp"
#include "memory.hpp"

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <string_view>

namespace iris::detail {

/// Names that a declaration may not bind and a library may not use
/// (spec/1.0/reading.md, source)
inline constexpr std::array<std::string_view, 31> reserved_names{
    "true",       "false",  "until",     "line",    "int",     "float",
    "word",       "rest",   "format",    "comment", "stop",    "ignore",
    "separators", "param",  "instances", "let",     "type",    "check",
    "expect",     "skip",   "sections",  "if",      "raw",     "chars",
    "keyed",      "matrix", "choice",    "bigint",  "decimal", "one",
    "layouts"};

/// Test whether Source reserves `name`
constexpr bool is_reserved(std::string_view name) {
  return std::ranges::find(reserved_names, name) != reserved_names.end();
}

/// The kind of a token of a reader spec (spec/1.0/grammar.lark)
enum class TokenKind {
  Name,   ///< An identifier or keyword
  Int,    ///< Decimal digits
  Big,    ///< Decimal digits with the suffix `n`
  Float,  ///< A decimal float literal
  String, ///< A quoted string, decoded
  Punct,  ///< One or more punctuation characters, such as `..<`
  Break,  ///< One or more line breaks outside `(...)` and `[...]`
  End,    ///< The end of the reader spec
};

/// A token of a reader spec
struct Token {
  TokenKind kind{};
  /// The bytes of the token, quotes included. A Break is empty, at the end
  /// of the first line that it ends.
  Bytes range{};
  /// The decoded text of a string
  String text{};
};

/**
 * Return the tokens of the reader spec `spec`, which is valid UTF-8 without
 * NUL, ending with an End token at its end
 *
 * Space, tab, comments and the line breaks inside parentheses and brackets
 * separate tokens and are not tokens themselves. Throws Error for a forbidden
 * or unrecognized character and for a malformed string.
 */
Seq<Token> tokenize(const Text &spec);

/// Return the tokens of the bytes at `range` of `spec`, with their offsets in
/// `spec`, ending with an End token at the end of `range`
Seq<Token> tokenize(const Text &spec, Bytes range);

/// Append the UTF-8 encoding of the Unicode scalar value `scalar` to `text`
void append_utf8(String &text, std::uint32_t scalar);

} // namespace iris::detail
