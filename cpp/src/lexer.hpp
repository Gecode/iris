#pragma once

#include "diagnostics.hpp"
#include "memory.hpp"

#include <cstddef>
#include <cstdint>
#include <string_view>

namespace iris::detail {

/// The kind of a token of a reader spec (spec/1.0/grammar.lark)
enum class TokenKind {
  Name,   ///< An identifier or keyword
  Int,    ///< Decimal digits
  Big,    ///< Decimal digits with the suffix `n`
  Float,  ///< A decimal float literal
  String, ///< A quoted string, decoded
  Punct,  ///< One or more punctuation characters, such as `..<`
  End,    ///< The end of the reader spec
};

/// A token of a reader spec
struct Token {
  TokenKind kind{};
  /// The bytes of the token, quotes included
  Bytes range{};
  /// Whether a line break separates it from the token before it
  bool after_break = false;
  /// The decoded text of a string
  String text{};
};

/**
 * Return the tokens of the reader spec `spec`, which is valid UTF-8 without
 * NUL, ending with an End token at its end
 *
 * Space, tab, comments and line breaks separate tokens and are not tokens
 * themselves. Throws Error for a forbidden or unrecognized character and
 * for a malformed string.
 */
Seq<Token> tokenize(const Text &spec);

/// Return the tokens of the bytes at `range` of `spec`, with their offsets in
/// `spec`, ending with an End token at the end of `range`
Seq<Token> tokenize(const Text &spec, Bytes range);

/// Append the UTF-8 encoding of the Unicode scalar value `scalar` to `text`
void append_utf8(String &text, std::uint32_t scalar);

} // namespace iris::detail
