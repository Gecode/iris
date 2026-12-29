#include "excerpt.hpp"

#include "text.hpp"
#include "wide.hpp"

#include <algorithm>
#include <array>
#include <charconv>
#include <cstddef>
#include <functional>
#include <optional>
#include <span>
#include <string>
#include <string_view>

namespace iris::detail {

namespace {

/// The cells between tab stops
constexpr std::size_t tab_width = 8;

/// Test whether `c` is a control character (Unicode category Cc)
bool is_control(char32_t c) {
  return (c < 0x20) || ((c >= 0x7f) && (c <= 0x9f));
}

/// Return the cells the printable character `c` takes in a terminal: two
/// for a character whose East_Asian_Width is W or F, one for any other
std::size_t cell_width(char32_t c) {
  // An array's iterators are pointers in some standard libraries only
  const std::span<const CodeRange> ranges(wide_ranges);
  const auto range = std::ranges::lower_bound(
      ranges, c, std::less{}, [](const CodeRange &r) { return r.last; });
  const bool is_wide = (range != ranges.end()) && (range->first <= c);
  return is_wide ? 2 : 1;
}

/// Append `c` to `text` in UTF-8
void append_utf8(std::string &text, char32_t c) {
  const auto byte = [](char32_t bits) { return static_cast<char>(bits); };
  if (c < 0x80) {
    text += byte(c);
  } else if (c < 0x800) {
    text += byte(0xc0 | (c >> 6));
    text += byte(0x80 | (c & 0x3f));
  } else if (c < 0x10000) {
    text += byte(0xe0 | (c >> 12));
    text += byte(0x80 | ((c >> 6) & 0x3f));
    text += byte(0x80 | (c & 0x3f));
  } else {
    text += byte(0xf0 | (c >> 18));
    text += byte(0x80 | ((c >> 12) & 0x3f));
    text += byte(0x80 | ((c >> 6) & 0x3f));
    text += byte(0x80 | (c & 0x3f));
  }
}

/// Append the control character `c`, which is neither a tab nor a newline,
/// to `text` as Rust's `char::escape_default` writes it
void append_escaped(std::string &text, char32_t c) {
  if (c == U'\r') {
    text += "\\r";
    return;
  }
  // Six hexadecimal digits hold any code point
  std::array<char, 6> digits{};
  const std::to_chars_result hex =
      std::to_chars(digits.data(), digits.data() + digits.size(),
                    static_cast<unsigned long>(c), 16);
  text += "\\u{";
  text.append(digits.data(), hex.ptr);
  text += '}';
}

/// Append `c` to `text` as an excerpt shows it after `cells` cells, and
/// return the cells it takes
std::size_t append_shown(std::string &text, char32_t c, std::size_t cells) {
  if (c == U'\t') {
    const std::size_t width = tab_width - (cells % tab_width);
    text.append(width, ' ');
    return width;
  }
  if (is_control(c)) {
    const std::size_t start = text.size();
    append_escaped(text, c);
    return text.size() - start;
  }
  append_utf8(text, c);
  return cell_width(c);
}

/// Whether `byte` continues a UTF-8 character rather than starting one
bool continues_character(char byte) {
  return (static_cast<unsigned char>(byte) & 0xc0U) == 0x80;
}

} // namespace

Excerpt Excerpt::of(std::string_view line, std::size_t offset) {
  // The line ends at its newline, which is sought no further than the
  // window can reach past the offset
  line = line.substr(0, offset + shown_bytes + 1);
  line = line.substr(0, line.find('\n'));
  // A longer line shows the window of shown_bytes whose middle is the
  // offset's byte, moved to lie within the line, without the bytes of the
  // characters it cuts
  std::size_t start = 0;
  std::size_t end = line.size();
  if (line.size() > shown_bytes) {
    const std::size_t at = std::min(offset, line.size());
    start =
        std::min(at - std::min(at, shown_bytes / 2), line.size() - shown_bytes);
    end = start + shown_bytes;
    while ((start < end) && continues_character(line[start]))
      start++;
    while ((end > start) && (end < line.size()) &&
           continues_character(line[end]))
      end--;
  }
  Excerpt result;
  std::size_t cells = 0;
  if (start > 0) {
    result.text = "...";
    cells = result.text.size();
  }
  std::size_t shown = start;
  std::optional<std::size_t> caret;
  const std::string_view window = line.substr(0, end);
  while (shown < window.size()) {
    const Character c = decode_character(window.substr(shown));
    // The caret goes under the character that holds the offset's byte
    if (!caret && (offset < shown + c.size))
      caret = cells;
    cells += append_shown(result.text, c.code, cells);
    shown += c.size;
  }
  if (end < line.size())
    result.text += "...";
  result.caret = caret.value_or(cells);
  return result;
}

std::size_t shown_length(std::string_view text) {
  if (text.size() <= shown_bytes)
    return text.size();
  std::size_t end = shown_bytes;
  // Step back from continuation bytes to the start of a character
  while ((end > 0) && continues_character(text[end]))
    end--;
  return end;
}

String shown_text(std::string_view text) {
  const std::size_t end = shown_length(text);
  String shown(text.substr(0, end));
  if (end < text.size())
    shown += "...";
  return shown;
}

} // namespace iris::detail
