#include "cursor.hpp"

#include "text.hpp"

namespace iris::detail {

namespace {

/// The byte order mark of UTF-8
constexpr std::string_view bom = "\xef\xbb\xbf";

/// Test whether `c` separates tokens
constexpr bool is_separator(char c) { return (c == ' ') || (c == '\t'); }

} // namespace

Cursor::Cursor(const Text &input, const Text &spec, Work &work)
    : input_(input), spec_(spec), bytes_(input.bytes), work_(work),
      offset_(bytes_.starts_with(bom) ? bom.size() : 0), first_(offset_) {}

bool Cursor::at_line_start() const {
  return (offset_ == first_) || (bytes_[offset_ - 1] == '\n');
}

const Cursor::Line &Cursor::line_at(std::size_t at) {
  if ((line_.start <= at) && (at < line_.next))
    return line_;
  const std::size_t lf = bytes_.rfind('\n', (at == 0) ? 0 : at - 1);
  const std::size_t start =
      ((at == 0) || (lf == std::string_view::npos)) ? 0 : lf + 1;
  const std::size_t found = bytes_.find('\n', at);
  const std::size_t next =
      (found == std::string_view::npos) ? bytes_.size() : found + 1;
  const std::size_t break_start =
      ((next > start) && (bytes_[next - 1] == '\n')) ? next - 1 : next;
  const std::size_t content_end =
      ((break_start < next) && (break_start > start) &&
       (bytes_[break_start - 1] == '\r'))
          ? break_start - 1
          : break_start;
  if (start >= validated_) {
    const std::string_view text = bytes_.substr(start, break_start - start);
    if (const std::optional<std::size_t> bad = find_invalid_utf8(text)) {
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

std::optional<Bytes> Cursor::next_token() {
  while (true) {
    std::size_t limit = 0;
    if (bound_) {
      limit = *bound_;
    } else {
      if (at_end())
        return std::nullopt;
      limit = line_at(offset_).content_end;
    }
    while ((offset_ < limit) && is_separator(bytes_[offset_])) {
      work_.charge();
      offset_++;
    }
    if (offset_ < limit) {
      std::size_t end = offset_;
      while ((end < limit) && !is_separator(bytes_[end])) {
        work_.charge();
        end++;
      }
      return Bytes{offset_, end};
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
  if (at_line_start() || at_end())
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
  if (at_end())
    return false;
  bound_ = line_at(offset_).content_end;
  return true;
}

std::optional<Bytes> Cursor::leave_line() {
  const std::optional<Bytes> extra = next_token();
  if (!extra) {
    offset_ = at_end() ? bytes_.size() : line_at(offset_).next;
    bound_.reset();
  }
  return extra;
}

void Cursor::validate_rest() {
  std::size_t at = std::max(validated_, offset_);
  while (at < bytes_.size()) {
    work_.charge();
    at = line_at(at).next;
  }
}

} // namespace iris::detail
