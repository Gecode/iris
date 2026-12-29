#include "pattern.hpp"

#include "lexer.hpp"
#include "text.hpp"

#include <algorithm>
#include <cstdint>
#include <optional>
#include <string>
#include <utility>

namespace iris::detail {

namespace {

/// The decoded text of a pattern string, and for each of its bytes and its
/// end the offset in the reader spec of the source that gave it
struct Decoded {
  String text;
  Seq<std::size_t> offsets;
};

/// Return the value of the hexadecimal digit `c`, which is one
std::uint32_t hex_value(char c) {
  if (is_digit(c))
    return static_cast<std::uint32_t>(c - '0');
  if ((c >= 'a') && (c <= 'f'))
    return static_cast<std::uint32_t>(c - 'a' + 10);
  return static_cast<std::uint32_t>(c - 'A' + 10);
}

/// Decode the string at `literal` of `spec`, which the lexer has checked
Decoded decode(const Text &spec, Bytes literal) {
  Decoded decoded;
  std::size_t at = literal.start + 1;
  const std::size_t end = literal.end - 1;
  while (at < end) {
    const std::size_t start = at;
    const char c = spec.bytes[at];
    const std::size_t before = decoded.text.size();
    if (c != '\\') {
      decoded.text += c;
      at++;
    } else {
      const char e = spec.bytes[at + 1];
      at += 2;
      switch (e) {
      case 'n':
        decoded.text += '\n';
        break;
      case 'r':
        decoded.text += '\r';
        break;
      case 't':
        decoded.text += '\t';
        break;
      case 'u': {
        std::uint32_t value = 0;
        for (at++; spec.bytes[at] != '}'; at++)
          value = (value * 16) + hex_value(spec.bytes[at]);
        at++;
        append_utf8(decoded.text, value);
        break;
      }
      default:
        decoded.text += e;
        break;
      }
    }
    decoded.offsets.insert(decoded.offsets.end(), decoded.text.size() - before,
                           start);
  }
  decoded.offsets.push_back(end);
  return decoded;
}

/// Return whether `c` is a blank of a pattern or line
constexpr bool is_pattern_blank(char c) { return (c == ' ') || (c == '\t'); }

/// Whether a capture can take a reader of `kind`: a built-in token reader,
/// a numeric range, `rest` or a named reader
bool capture_form(ReaderKind kind) {
  switch (kind) {
  case ReaderKind::Int:
  case ReaderKind::BigInt:
  case ReaderKind::Float:
  case ReaderKind::Decimal:
  case ReaderKind::Layouts:
  case ReaderKind::Word:
  case ReaderKind::Rest:
  case ReaderKind::Named:
  case ReaderKind::Vocabulary:
    return true;
  default:
    return false;
  }
}

/// Splits a pattern into its parts
class Scanner {
public:
  Scanner(const Text &spec, Bytes literal, std::size_t depth,
          std::optional<Error> &number)
      : number_(number), spec_(spec), literal_(literal),
        decoded_(decode(spec, literal)), text_(decoded_.text), depth_(depth) {}

  Seq<PatternPart> parts() {
    Seq<PatternPart> parts;
    while (at_ < text_.size()) {
      const std::string_view rest = text_.substr(at_);
      if (is_pattern_blank(rest.front())) {
        while ((at_ < text_.size()) && is_pattern_blank(text_[at_]))
          at_++;
        if (parts.empty() || (parts.back().kind != PatternPartKind::Blank))
          parts.push_back({.kind = PatternPartKind::Blank});
      } else if (rest.starts_with('{') && !rest.starts_with("{{")) {
        if (!parts.empty() && (parts.back().kind == PatternPartKind::Capture))
          invalid("two captures are adjacent");
        parts.push_back(capture());
      } else {
        parts.push_back(literal());
      }
    }
    while (!parts.empty() && (parts.front().kind == PatternPartKind::Blank))
      parts.erase(parts.begin());
    while (!parts.empty() && (parts.back().kind == PatternPartKind::Blank))
      parts.pop_back();
    for (std::size_t i = 0; i + 1 < parts.size(); i++)
      if ((parts[i].kind == PatternPartKind::Capture) &&
          (parts[i].reader->kind == ReaderKind::Rest))
        invalid("a capture before the last reads the rest of the line");
    for (std::size_t i = 0; i < parts.size(); i++) {
      const bool before = (i > 0) &&
                          (parts[i - 1].kind == PatternPartKind::Literal) &&
                          parts[i - 1].text.ends_with(':');
      const bool after = (i + 1 < parts.size()) &&
                         (parts[i + 1].kind == PatternPartKind::Literal) &&
                         parts[i + 1].text.starts_with(':');
      if (parts[i].kind == PatternPartKind::Blank)
        parts[i].optional = before || after;
    }
    return parts;
  }

private:
  [[noreturn]] void invalid(std::string_view problem) const {
    throw source_error(ErrorCode::SourcePattern,
                       std::string(problem) + " in the pattern", spec_,
                       literal_);
  }
  /// Return the bytes of the reader spec that give the decoded bytes from
  /// `start` to before `end`
  [[nodiscard]] Bytes source(std::size_t start, std::size_t end) const {
    return {decoded_.offsets[start], decoded_.offsets[end]};
  }

  /// Scan the capture `{name:reader}` at the cursor
  PatternPart capture() {
    const std::size_t open = at_;
    const std::size_t close = text_.find('}', open);
    if (close == std::string_view::npos)
      invalid("a capture is not closed");
    const std::size_t colon = text_.substr(open, close - open).find(':');
    if (colon == std::string_view::npos)
      invalid("a capture needs a reader after `:`");
    const std::string_view name = text_.substr(open + 1, colon - 1);
    if (name.empty() || (!is_letter(name.front()) && (name.front() != '_')) ||
        !std::ranges::all_of(name, is_alnum))
      invalid("the name of a capture is not a name");
    at_ = close + 1;
    const std::size_t reader_start = open + colon + 1;
    const Bytes reader = source(reader_start, close);
    if (reader_start == close)
      invalid("a capture needs a reader after `:`");
    // The reader is read from the decoded pattern; an escape, such as the
    // quotes of a vocabulary word, makes its bytes differ from the source
    const bool escaped = reader.end - reader.start != close - reader_start;
    // A malformed capture reader is invalid capture syntax, which selects
    // the entire quoted string. An unrepresentable numeric literal is no
    // syntax error: it keeps its own code and span inside the string.
    Node<Reader> parsed;
    try {
      parsed =
          escaped ? parse_capture_reader(
                        spec_, text_.substr(reader_start, close - reader_start),
                        std::span<const std::size_t>(decoded_.offsets)
                            .subspan(reader_start, close - reader_start + 1),
                        depth_, number_)
                  : parse_capture_reader(spec_, reader, depth_, number_);
    } catch (const Error &) {
      invalid("the reader of a capture is malformed");
    }
    if (!capture_form(parsed->kind))
      invalid("a capture reads more than one token or the rest of the line");
    return {
        .kind = PatternPartKind::Capture,
        .name = {.text = String(name), .range = source(open + 1, open + colon)},
        .reader = std::move(parsed)};
  }

  /// Scan the literal text at the cursor, up to a blank or a capture
  PatternPart literal() {
    String text;
    while ((at_ < text_.size()) && !is_pattern_blank(text_[at_])) {
      const std::string_view rest = text_.substr(at_);
      if (rest.starts_with("{{") || rest.starts_with("}}")) {
        text += rest.front();
        at_ += 2;
      } else if (rest.starts_with('{')) {
        break;
      } else if (rest.starts_with('}')) {
        invalid("a literal `}` must be written `}}`");
      } else {
        text += rest.front();
        at_++;
      }
    }
    return {.kind = PatternPartKind::Literal, .text = std::move(text)};
  }

  /// The error of the first unrepresentable number, if there is one
  std::optional<Error> &number_;
  const Text &spec_;
  Bytes literal_;
  Decoded decoded_;
  std::string_view text_;
  std::size_t at_ = 0;
  /// The nesting of the reader that the pattern belongs to
  std::size_t depth_;
};

/// Return whether `text` is one or more ASCII digits
bool digits(std::string_view text) {
  return !text.empty() && std::ranges::all_of(text, is_digit);
}

/// Return whether `text` is digits, optionally followed by a point and
/// digits
bool decimal_spelling(std::string_view text) {
  const std::size_t point = text.find('.');
  if (point == std::string_view::npos)
    return digits(text);
  return digits(text.substr(0, point)) && digits(text.substr(point + 1));
}

/// Return whether `text` is a decimal spelling, optionally followed by an
/// exponent
bool float_spelling(std::string_view text) {
  const std::size_t e = text.find_first_of("eE");
  if (e == std::string_view::npos)
    return decimal_spelling(text);
  std::string_view exponent = text.substr(e + 1);
  if (!exponent.empty() && is_sign(exponent.front()))
    exponent.remove_prefix(1);
  return decimal_spelling(text.substr(0, e)) && digits(exponent);
}

/// Return whether `text` spells a value of the capture reader `reader`
bool spells(const PlanReader &reader, std::string_view text) {
  const std::string_view unsigned_text =
      (!text.empty() && is_sign(text.front())) ? text.substr(1) : text;
  switch (reader.scalar) {
  case ScalarKind::Int:
  case ScalarKind::BigInt:
    return digits(unsigned_text);
  case ScalarKind::Decimal:
    return decimal_spelling(unsigned_text);
  case ScalarKind::Float:
    return float_spelling(unsigned_text);
  case ScalarKind::Vocabulary:
  case ScalarKind::Layouts:
    return reader.word_index.find(text).has_value();
  default:
    return true;
  }
}

} // namespace

Seq<PatternPart> parse_pattern(const Text &spec, Bytes literal,
                               std::size_t depth,
                               std::optional<Error> &number) {
  return Scanner(spec, literal, depth, number).parts();
}

bool match_pattern(std::string_view input, Bytes line,
                   std::span<const PlanPatternPart> parts,
                   Seq<Bytes> &captures) {
  const auto blanks = [&](std::size_t at) {
    while ((at < line.end) && is_pattern_blank(input[at]))
      at++;
    return at;
  };
  const auto rest = [&](std::size_t at) {
    return input.substr(at, line.end - at);
  };
  std::size_t at = line.start;
  for (std::size_t i = 0; i < parts.size(); i++) {
    const PlanPatternPart &part = parts[i];
    switch (part.kind) {
    case PatternPartKind::Literal: {
      // A colon may have blanks on both sides
      const std::string_view text = part.text;
      std::size_t from = 0;
      while (from < text.size()) {
        const std::size_t colon = text.find(':', from);
        const std::size_t piece =
            ((colon == std::string_view::npos) ? text.size() : colon) - from;
        if (!rest(at).starts_with(text.substr(from, piece)))
          return false;
        at += piece;
        if (colon == std::string_view::npos)
          break;
        at = blanks(at);
        if (!rest(at).starts_with(':'))
          return false;
        at = blanks(at + 1);
        from = colon + 1;
      }
      break;
    }
    case PatternPartKind::Blank: {
      const std::size_t end = blanks(at);
      // A final `rest` may be empty, and then needs no blanks before it
      const bool empty_rest = (at == line.end) && (i + 1 < parts.size()) &&
                              (parts[i + 1].kind == PatternPartKind::Capture) &&
                              (parts[i + 1].reader->scalar == ScalarKind::Rest);
      if ((end == at) && !part.optional && !empty_rest)
        return false;
      at = end;
      break;
    }
    case PatternPartKind::Capture: {
      if (part.reader->scalar == ScalarKind::Rest) {
        captures.push_back({at, line.end});
        at = line.end;
        break;
      }
      // The scan stops at the delimiter, so that the captures of a pattern
      // scan the bytes of the line once
      std::string_view delimiter;
      const bool adjacent = (i + 1 < parts.size()) &&
                            (parts[i + 1].kind == PatternPartKind::Literal);
      if (adjacent) {
        delimiter = first_character(parts[i + 1].text);
      } else if ((i + 2 < parts.size()) &&
                 (parts[i + 1].kind == PatternPartKind::Blank) &&
                 parts[i + 1].optional &&
                 (parts[i + 2].kind == PatternPartKind::Literal) &&
                 parts[i + 2].text.starts_with(':')) {
        // Before optional blanks and a literal colon, the token ends at its
        // first colon, so that `{k:word} : {v:int}` reads `x:5`
        // (spec/1.0/reading.md, patterns)
        delimiter = ":";
      }
      const auto delimited = [&](std::size_t end) {
        return !delimiter.empty() && (input[end] == delimiter.front()) &&
               rest(end).starts_with(delimiter);
      };
      std::size_t end = at;
      while ((end < line.end) && !is_pattern_blank(input[end]) &&
             !delimited(end))
        end++;
      if ((end == at) || (adjacent && ((end == line.end) || !delimited(end))))
        return false;
      captures.push_back({at, end});
      at = end;
      break;
    }
    }
  }
  return at == line.end;
}

bool spelled_match(std::string_view input, Bytes item,
                   std::span<const PlanPatternPart> parts,
                   Seq<Bytes> &captures) {
  const std::size_t first = captures.size();
  if (!match_pattern(input, item, parts, captures))
    return false;
  std::size_t capture = first;
  for (const PlanPatternPart &part : parts) {
    if (part.kind != PatternPartKind::Capture)
      continue;
    const Bytes bytes = captures[capture++];
    if (!spells(*part.reader,
                input.substr(bytes.start, bytes.end - bytes.start)))
      return false;
  }
  return true;
}

} // namespace iris::detail
