#include "cursor.hpp"

#include "text.hpp"

#include <algorithm>
#include <bit>
#include <cstdint>
#include <cstring>

namespace iris::detail {

namespace {

/// The byte order mark of UTF-8
constexpr std::string_view bom = "\xef\xbb\xbf";

/// Test whether `c` is padding: a space or tab
constexpr bool is_padding(char c) { return (c == ' ') || (c == '\t'); }

/// Return the bytes of the UTF-8 sequence that the valid leading byte `c`
/// starts
constexpr std::size_t scalar_size(char c) {
  const auto byte = static_cast<unsigned char>(c);
  if (byte >= 0xf0)
    return 4;
  if (byte >= 0xe0)
    return 3;
  if (byte >= 0xc0)
    return 2;
  return 1;
}

/// Test whether `c` is not a byte of ASCII
constexpr bool beyond_ascii(char c) {
  return (static_cast<unsigned char>(c) & 0x80U) != 0;
}

/// The first line of a text
struct FirstLine {
  /// Its length with its line feed
  std::size_t length;
  /// Whether it is ASCII
  bool ascii;
};

/// Return the first line of `text`, looking at eight bytes at a time
FirstLine first_line(std::string_view text) {
  constexpr std::uint64_t ones = 0x0101010101010101;
  constexpr std::uint64_t high = ones << 7;
  std::uint64_t seen = 0;
  std::size_t at = 0;
  for (; at + sizeof(seen) <= text.size(); at += sizeof(seen)) {
    std::uint64_t word = 0;
    std::memcpy(&word, text.data() + at, sizeof(word));
    if constexpr (std::endian::native == std::endian::big)
      word = std::byteswap(word);
    const std::uint64_t differs = word ^ (ones * '\n');
    // The lowest high bit set is that of the first line feed
    const std::uint64_t found = (differs - ones) & ~differs & high;
    if (found != 0) {
      seen |= word & (found ^ (found - 1));
      const auto byte = static_cast<std::size_t>(std::countr_zero(found)) / 8;
      return {.length = at + byte + 1, .ascii = (seen & high) == 0};
    }
    seen |= word;
  }
  bool ascii = (seen & high) == 0;
  while (at < text.size()) {
    const char c = text[at++];
    ascii = ascii && !beyond_ascii(c);
    if (c == '\n')
      break;
  }
  return {.length = at, .ascii = ascii};
}

} // namespace

Cursor::Cursor(const Text &input, const Text &spec,
               const InputSettings &settings, Work &work)
    : input_(input), spec_(spec), settings_(settings), bytes_(input.bytes),
      work_(work), offset_(bytes_.starts_with(bom) ? bom.size() : 0),
      first_(offset_), end_(bytes_.size()) {}

bool Cursor::at_line_start() const {
  return (offset_ == first_) || (bytes_[offset_ - 1] == '\n');
}

const Cursor::Line &Cursor::line_at(std::size_t at) {
  if ((line_.start <= at) && (at < line_.next))
    return line_;
  const std::size_t lf = bytes_.rfind('\n', (at == 0) ? 0 : at - 1);
  const std::size_t start =
      ((at == 0) || (lf == std::string_view::npos)) ? 0 : lf + 1;
  const FirstLine rest = first_line(bytes_.substr(at));
  const std::size_t next = at + rest.length;
  const std::size_t break_start =
      ((next > start) && (bytes_[next - 1] == '\n')) ? next - 1 : next;
  const std::size_t content_end =
      ((break_start < next) && (break_start > start) &&
       (bytes_[break_start - 1] == '\r'))
          ? break_start - 1
          : break_start;
  if (start >= validated_) {
    const std::string_view text = bytes_.substr(start, break_start - start);
    const bool ascii = rest.ascii && (start == at);
    if (const std::optional<std::size_t> bad =
            ascii ? std::nullopt : find_invalid_utf8(text)) {
      const std::size_t size = decode_character(text.substr(*bad)).size;
      throw make_error(
          ErrorCode::InputUtf8, "invalid UTF-8 in the input",
          {.input_span = span_in(input_, {start + *bad, start + *bad + size})},
          spec_, &input_);
    }
    validated_ = std::max(next, start + 1);
  }
  line_ = {.start = start, .content_end = content_end, .next = next};
  return line_;
}

Cursor::Run Cursor::run(Bytes bytes, bool separators) const {
  Run run{.end = bytes.start, .scalars = 0};
  if (settings_.separators.empty()) {
    if (separators) {
      run.end = skip_padding(bytes.start, bytes.end);
      run.scalars = run.end - bytes.start;
      return run;
    }
    unsigned char seen = 0;
    while ((run.end < bytes.end) && !is_padding(bytes_[run.end]))
      seen |= static_cast<unsigned char>(bytes_[run.end++]);
    run.scalars = run.end - bytes.start;
    // Continuation bytes belong to the scalar before them
    if (seen >= 0x80)
      run.scalars -= static_cast<std::size_t>(std::ranges::count_if(
          bytes_.substr(bytes.start, run.scalars), [](char c) {
            return (static_cast<unsigned char>(c) & 0xC0U) == 0x80U;
          }));
    return run;
  }
  while ((run.end < bytes.end) && ((separator(run.end) > 0) == separators)) {
    run.end += scalar_size(bytes_[run.end]);
    ++run.scalars;
  }
  return run;
}

std::size_t Cursor::separator(std::size_t at) const {
  const char c = bytes_[at];
  if (is_padding(c))
    return 1;
  if (settings_.separators.empty() || (c == '\r'))
    return 0;
  const std::string_view scalar = bytes_.substr(at, scalar_size(c));
  return std::ranges::any_of(settings_.separators,
                             [&](const String &listed) {
                               return std::string_view(listed) == scalar;
                             })
             ? scalar.size()
             : 0;
}

std::size_t Cursor::skip_padding(std::size_t at, std::size_t limit) const {
  while ((at < limit) && is_padding(bytes_[at]))
    at++;
  return at;
}

void Cursor::settle() {
  while (!bound_ && (offset_ < end_) && at_line_start()) {
    work_.charge();
    const Line line = line_at(offset_);
    const std::size_t first = skip_padding(offset_, line.content_end);
    const std::string_view text =
        bytes_.substr(first, line.content_end - first);
    if (settings_.stop && text.starts_with(*settings_.stop)) {
      end_ = offset_;
      break;
    }
    const bool comment =
        std::ranges::any_of(settings_.comments, [&](const String &prefix) {
          return text.starts_with(prefix);
        });
    if (!comment && !(settings_.ignore_blank_lines && text.empty()))
      break;
    offset_ = line.next;
  }
}

std::optional<Bytes> Cursor::next_token() {
  if ((offset_ == token_.start) && (token_.end > token_.start))
    return token_;
  while (true) {
    settle();
    std::size_t limit = 0;
    if (bound_) {
      limit = *bound_;
    } else {
      if (at_end())
        return std::nullopt;
      limit = line_at(offset_).content_end;
    }
    const Run separators = run({.start = offset_, .end = limit}, true);
    const Run token = run({.start = separators.end, .end = limit}, false);
    work_.charge(separators.scalars + token.scalars);
    offset_ = separators.end;
    if (token.scalars > 0) {
      token_ = {.start = offset_, .end = token.end};
      return token_;
    }
    if (bound_)
      return std::nullopt;
    const std::size_t next = line_.next;
    if (next == offset_)
      return std::nullopt;
    work_.charge();
    offset_ = next;
  }
}

std::optional<Bytes> Cursor::finish_line() {
  if (at_line_start() || (offset_ >= bytes_.size()))
    return std::nullopt;
  const Line line = line_at(offset_);
  const std::optional<std::size_t> outer = bound_;
  bound_ = line.content_end;
  const std::optional<Bytes> extra = next_token();
  bound_ = outer;
  if (!extra)
    offset_ = line.next;
  return extra;
}

bool Cursor::enter_line() {
  settle();
  if (at_end())
    return false;
  bound_ = line_at(offset_).content_end;
  return true;
}

std::optional<Bytes> Cursor::leave_line() {
  const std::optional<Bytes> extra = next_token();
  if (!extra) {
    offset_ =
        (offset_ >= bytes_.size()) ? bytes_.size() : line_at(offset_).next;
    bound_.reset();
  }
  return extra;
}

Bytes Cursor::trimmed_rest() const {
  const Bytes rest = rest_of_line();
  const std::size_t start = skip_padding(rest.start, rest.end);
  std::size_t end = rest.end;
  while ((end > start) && is_padding(bytes_[end - 1]))
    end--;
  return {.start = start, .end = end};
}

Bytes Cursor::trimmed_line() {
  const Line &line = line_at(offset_);
  const std::size_t start = skip_padding(offset_, line.content_end);
  std::size_t end = line.content_end;
  while ((end > start) && is_padding(bytes_[end - 1]))
    end--;
  return {.start = start, .end = end};
}

std::size_t Cursor::token_end(std::size_t at, std::size_t limit) const {
  while (!boundary(at, limit))
    at += scalar_size(bytes_[at]);
  return at;
}

bool Cursor::blank_line() {
  const Line &line = line_at(offset_);
  return skip_padding(offset_, line.content_end) == line.content_end;
}

void Cursor::skip_blank_lines() {
  while (true) {
    settle();
    if (at_end() || !blank_line())
      return;
    skip_line();
  }
}

void Cursor::validate_rest() {
  std::size_t at = std::max(validated_, offset_);
  while (at < bytes_.size()) {
    work_.charge();
    at = line_at(at).next;
  }
}

} // namespace iris::detail
