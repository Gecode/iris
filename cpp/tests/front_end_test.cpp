// Tests of the front end through the library's internal headers: the tokens
// of the lexer and the parser's limit on nesting, which the conformance
// cases do not reach. A shared library hides these functions, so there this
// test fails to link, which proves that they are hidden.

#include "lexer.hpp"
#include "syntax.hpp"

#include <iris/error.hpp>

#include <cstddef>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <source_location>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace {

int failures = 0;

void check(bool condition, std::string_view what,
           std::source_location where = std::source_location::current()) {
  if (condition)
    return;
  failures++;
  std::cerr << where.file_name() << ':' << where.line()
            << ": check failed: " << what << '\n';
}

using iris::detail::TokenKind;

/// The kinds and texts of the tokens of `spec`, and where they start
struct Lexed {
  std::vector<TokenKind> kinds;
  std::vector<std::string> texts;
  std::vector<std::size_t> starts;
};

Lexed lex(std::string_view spec) {
  const iris::detail::Text text{.origin = "spec.iris", .bytes = spec};
  Lexed lexed;
  for (const iris::detail::Token &token : iris::detail::tokenize(text)) {
    lexed.kinds.push_back(token.kind);
    lexed.texts.emplace_back(
        token.kind == TokenKind::String
            ? std::string_view(token.text)
            : spec.substr(token.range.start,
                          token.range.end - token.range.start));
    lexed.starts.push_back(token.range.start);
  }
  return lexed;
}

/// Return the code of the error that lexing `spec` throws, and its span
iris::Error lex_error(std::string_view spec) {
  try {
    lex(spec);
  } catch (const iris::Error &error) {
    return error;
  }
  failures++;
  std::cerr << "lexing succeeded unexpectedly: " << spec << '\n';
  return {iris::ErrorCode::SourceSyntax, "no error"};
}

void tokenizes_statements() {
  const Lexed lexed = lex("n: 1..<m # comment\r\nx = -3, y\n\"a\\tb\\u{41}\"");
  const std::vector<TokenKind> kinds{
      TokenKind::Name,  TokenKind::Punct,  TokenKind::Int,   TokenKind::Punct,
      TokenKind::Name,  TokenKind::Break,  TokenKind::Name,  TokenKind::Punct,
      TokenKind::Punct, TokenKind::Int,    TokenKind::Punct, TokenKind::Name,
      TokenKind::Break, TokenKind::String, TokenKind::End};
  check(lexed.kinds == kinds, "token kinds");
  const std::vector<std::string> texts{"n", ":", "1", "..<",   "m",
                                       "",  "x", "=", "-",     "3",
                                       ",", "y", "",  "a\tbA", ""};
  check(lexed.texts == texts, "token texts");
  // A break is at the end of its line, after a comment
  check(lexed.starts[5] == 18, "the break after a comment");
}

void breaks_lines_outside_brackets() {
  const Lexed lexed = lex("\n\nx = (1\n+ a[\n0]) # c\n\n");
  const std::vector<std::string> texts{"",  "x", "=", "(", "1", "+", "a",
                                       "[", "0", "]", ")", "",  ""};
  check(lexed.texts == texts, "the breaks inside brackets are blanks");
  check(lexed.kinds.front() == TokenKind::Break, "a leading break");
  check(lexed.kinds[lexed.kinds.size() - 2] == TokenKind::Break,
        "one break for two line ends");
  check(lexed.starts[lexed.starts.size() - 2] == 21, "the final break");
}

void classifies_numbers() {
  const Lexed lexed = lex("12 12n 1.5 1e3");
  const std::vector<TokenKind> kinds{TokenKind::Int, TokenKind::Big,
                                     TokenKind::Float, TokenKind::Float,
                                     TokenKind::End};
  check(lexed.kinds == kinds, "number kinds");
}

void rejects_characters_and_strings() {
  const iris::Error character = lex_error("n: int\r@");
  check(character.code() == iris::ErrorCode::SourceCharacter, "lone CR");
  check(character.spec_span() && character.spec_span()->start == 6,
        "lone CR span");
  // Only a line break ends a comment, and other controls are errors there
  for (const std::string_view control : {"\v", "\f", "\r"}) {
    const iris::Error in_comment =
        lex_error("n: int # a" + std::string(control) + "b\n");
    check(in_comment.code() == iris::ErrorCode::SourceCharacter,
          "a control in a comment");
    check(in_comment.spec_span() && in_comment.spec_span()->start == 10,
          "the control's span");
  }
  // The first forbidden character wins, NUL included, also within a string
  using namespace std::string_view_literals;
  for (const auto &[source, start] :
       {std::pair{"n: int # a\v\0\n"sv, 10U}, std::pair{"@ \0"sv, 0U},
        std::pair{"check n \"a\0\\q\""sv, 10U},
        std::pair{"check n \"a\vb\""sv, 10U}}) {
    const iris::Error first = lex_error(std::string(source));
    check(first.code() == iris::ErrorCode::SourceCharacter &&
              first.spec_span() && first.spec_span()->start == start,
          "the first forbidden character");
  }
  const iris::Error unclosed = lex_error("check 1 == 1 \"open\nx: int");
  check(unclosed.code() == iris::ErrorCode::SourceString, "unclosed string");
  check(unclosed.spec_span() && unclosed.spec_span()->start == 13,
        "unclosed string starts at its quote");
  const iris::Error escape = lex_error(R"(check 1 == 1 "\q")");
  check(escape.code() == iris::ErrorCode::SourceString, "unknown escape");
}

/// `depth` nested repetitions around an int reader
std::string nested(std::size_t depth) {
  std::string spec = "x: ";
  for (std::size_t i = 0; i < depth; i++)
    spec += "[1] ";
  return spec + "int\n";
}

void limits_nesting() {
  // Each repetition nests its element and its count
  const std::string shallow = nested(iris::detail::max_nesting / 4);
  const iris::detail::Text deep_enough{.origin = "spec.iris", .bytes = shallow};
  check(iris::detail::parse_spec(deep_enough).body.size() == 1,
        "nesting below the limit");
  const std::string deep = nested(iris::detail::max_nesting);
  const iris::detail::Text too_deep{.origin = "spec.iris", .bytes = deep};
  bool stopped = false;
  try {
    static_cast<void>(iris::detail::parse_spec(too_deep));
  } catch (const iris::ResourceStop &) {
    stopped = true;
  }
  check(stopped, "nesting beyond the limit is a resource stop");
}

} // namespace

int main() {
  try {
    tokenizes_statements();
    breaks_lines_outside_brackets();
    classifies_numbers();
    rejects_characters_and_strings();
    limits_nesting();
  } catch (const std::exception &error) {
    std::cerr << "unexpected exception: " << error.what() << '\n';
    return EXIT_FAILURE;
  }
  if (failures > 0) {
    std::cerr << failures << " checks failed\n";
    return EXIT_FAILURE;
  }
  std::cout << "all checks passed\n";
  return EXIT_SUCCESS;
}
