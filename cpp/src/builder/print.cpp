// Printing: tokens to text with call sites, and expressions with the
// fewest parentheses their precedence needs

#include "state.hpp"

#include <algorithm>
#include <array>
#include <charconv>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <system_error>
#include <utility>
#include <vector>

namespace iris::build::detail {

namespace {

constexpr std::string_view indent = "  ";

/// The names a printed builder gives its binders and indices
class Names {
public:
  Names(const State &state, const Tokens &tokens) {
    for (const Definition &definition : state.definitions)
      if (definition.name)
        taken_.emplace(*definition.name);
    for (const Token &token : tokens) {
      if (token.kind != Token::Kind::Expr)
        continue;
      for (const Op &op : token.ops) {
        switch (op.kind) {
        case OpKind::Path:
        case OpKind::Member:
          for (std::size_t start = 0;;) {
            const std::size_t dot = op.text.find('.', start);
            taken_.emplace(op.text.substr(start, dot - start));
            if (dot == std::string::npos)
              break;
            start = dot + 1;
          }
          break;
        case OpKind::Name:
          taken_.emplace(op.text);
          break;
        case OpKind::Comprehension:
          if (op.name) {
            taken_.emplace(*op.name);
            binders_.emplace(op.binder, *op.name);
          }
          break;
        default:
          break;
        }
      }
    }
  }

  std::string binder(std::uint32_t id) { return named(binders_, id, "x"); }
  std::string index(std::uint32_t definition) {
    return named(indices_, definition, "i");
  }

private:
  std::string named(std::map<std::uint32_t, std::string> &names,
                    std::uint32_t id, std::string_view base) {
    if (const auto found = names.find(id); found != names.end())
      return found->second;
    std::string name(base);
    for (int count = 2; taken_.contains(name); count++)
      name = std::string(base) + std::to_string(count);
    taken_.insert(name);
    names.emplace(id, name);
    return name;
  }

  std::set<std::string, std::less<>> taken_;
  std::map<std::uint32_t, std::string> binders_;
  std::map<std::uint32_t, std::string> indices_;
};

Tokens flatten(const State &state) {
  Tokens tokens;
  tokens.reserve(state.tokens.size());
  for (const Token &token : state.tokens) {
    if (token.kind != Token::Kind::Slot) {
      tokens.push_back(token);
      continue;
    }
    if (token.slot >= state.slots.size())
      continue;
    if (const std::optional<Tokens> &slot = state.slots[token.slot])
      tokens.insert(tokens.end(), slot->begin(), slot->end());
  }
  return tokens;
}

constexpr int or_level = 1;
constexpr int comparison = 3;
constexpr int sum_level = 4;
constexpr int unary = 6;
constexpr int atom = 7;

int minimum(Level level) {
  switch (level) {
  case Level::Expr:
    return or_level;
  case Level::Sum:
    return sum_level;
  case Level::Atom:
  case Level::Count:
    return atom;
  }
  return or_level;
}

/// Whether `text` is a path whose first name is `key`
bool starts_with_key(std::string_view text) {
  if (!text.starts_with("key"))
    return false;
  const std::string_view rest = text.substr(3);
  return rest.empty() || rest.starts_with('.') || rest.starts_with('[');
}

struct Item {
  std::string text;
  int precedence = atom;
};

std::string wrap(Item item, int least) {
  if (item.precedence < least)
    return '(' + item.text + ')';
  return std::move(item.text);
}

Item signed_item(bool negative, std::string magnitude) {
  if (negative)
    return {.text = '-' + magnitude, .precedence = unary};
  return {.text = std::move(magnitude), .precedence = atom};
}

std::string_view spelling(BinaryOp op) {
  switch (op) {
  case BinaryOp::Or:
    return "||";
  case BinaryOp::And:
    return "&&";
  case BinaryOp::Eq:
    return "==";
  case BinaryOp::Ne:
    return "!=";
  case BinaryOp::Lt:
    return "<";
  case BinaryOp::Le:
    return "<=";
  case BinaryOp::Gt:
    return ">";
  case BinaryOp::Ge:
    return ">=";
  case BinaryOp::Add:
    return "+";
  case BinaryOp::Sub:
    return "-";
  case BinaryOp::Mul:
    return "*";
  case BinaryOp::Div:
    return "/";
  case BinaryOp::Rem:
    return "%";
  }
  return "?";
}

int precedence(BinaryOp op) {
  switch (op) {
  case BinaryOp::Or:
    return 1;
  case BinaryOp::And:
    return 2;
  case BinaryOp::Add:
  case BinaryOp::Sub:
    return 4;
  case BinaryOp::Mul:
  case BinaryOp::Div:
  case BinaryOp::Rem:
    return 5;
  default:
    return comparison;
  }
}

std::string_view function_name(Function function) {
  switch (function) {
  case Function::Size:
    return "size";
  case Function::Distinct:
    return "distinct";
  case Function::Sum:
    return "sum";
  case Function::Min:
    return "min";
  case Function::Max:
    return "max";
  case Function::Flatten:
    return "flatten";
  case Function::Present:
    return "present";
  case Function::Floor:
    return "floor";
  case Function::Ceil:
    return "ceil";
  case Function::Round:
    return "round";
  }
  return "?";
}

/// The magnitude of a finite float as Iris writes it: the shortest text
/// that reads back the same, with a point or an exponent
std::string float_magnitude(double value) {
  const double magnitude = std::fabs(value);
  std::array<char, 64> buffer{};
  const bool exponent =
      (magnitude != 0.0) && ((magnitude < 1e-4) || (magnitude >= 1e16));
  const std::to_chars_result result = std::to_chars(
      buffer.data(), buffer.data() + buffer.size(), magnitude,
      exponent ? std::chars_format::scientific : std::chars_format::fixed);
  std::string text(buffer.data(), result.ptr);
  if (!exponent) {
    if (!text.contains('.'))
      text += ".0";
    return text;
  }
  // `1.5e-07` and `1e+300` as `1.5e-7` and `1e300`
  const std::size_t e = text.find('e');
  std::string mantissa = text.substr(0, e);
  std::string power = text.substr(e + 1);
  bool negative = false;
  if (!power.empty() && ((power.front() == '+') || (power.front() == '-'))) {
    negative = power.front() == '-';
    power.erase(0, 1);
  }
  while ((power.size() > 1) && (power.front() == '0'))
    power.erase(0, 1);
  return mantissa + 'e' + (negative ? "-" : "") + power;
}

struct Printed {
  std::string text;
  std::vector<std::string> problems;
};

Printed expression(const Ops &ops, Level level, Names &names) {
  std::vector<Item> stack;
  std::vector<std::string> problems;
  const auto pop = [&] {
    Item item = std::move(stack.back());
    stack.pop_back();
    return item;
  };
  // Report the first problem of the names that dots separate in `text`,
  // and other numbers of names than `count` unless it is 0.
  const auto check_names = [&](std::string_view text, std::size_t count = 0) {
    if ((count != 0) &&
        (static_cast<std::size_t>(std::ranges::count(text, '.')) + 1 !=
         count)) {
      problems.push_back(*name_problem(text));
      return;
    }
    while (true) {
      const std::size_t dot = text.find('.');
      if (std::optional<std::string> problem =
              name_problem(text.substr(0, dot))) {
        problems.push_back(*std::move(problem));
        return;
      }
      if (dot == std::string_view::npos)
        return;
      text.remove_prefix(dot + 1);
    }
  };
  for (const Op &op : ops) {
    Item item;
    switch (op.kind) {
    case OpKind::Int: {
      const std::uint64_t magnitude =
          (op.integer < 0) ? (0 - static_cast<std::uint64_t>(op.integer))
                           : static_cast<std::uint64_t>(op.integer);
      item = signed_item(op.integer < 0, std::to_string(magnitude));
      break;
    }
    case OpKind::BigInt: {
      std::string_view digits = op.text;
      const bool negative = digits.starts_with('-');
      if (negative)
        digits.remove_prefix(1);
      const bool valid =
          !digits.empty() &&
          (digits.find_first_not_of("0123456789") == std::string_view::npos);
      if (!valid)
        problems.push_back(string_literal(op.text) +
                           " is not a bigint; give decimal digits");
      item = signed_item(negative, std::string(digits) + 'n');
      break;
    }
    case OpKind::Float:
      if (std::isfinite(op.number)) {
        item = signed_item(std::signbit(op.number), float_magnitude(op.number));
      } else {
        const std::string name =
            std::isnan(op.number) ? "NaN" : (op.number < 0 ? "-inf" : "inf");
        problems.push_back(name + " has no spelling; floats must be finite");
        item = {.text = "0.0", .precedence = atom};
      }
      break;
    case OpKind::Str:
      item = {.text = string_literal(op.text), .precedence = atom};
      break;
    case OpKind::Bool:
      item = {.text = (op.integer != 0) ? "true" : "false", .precedence = atom};
      break;
    case OpKind::Ref:
      item = {.text = "_", .precedence = atom};
      break;
    case OpKind::Binder:
      item = {.text = names.binder(op.binder), .precedence = atom};
      break;
    case OpKind::Name:
      check_names(op.text, 1);
      item = {.text = op.text, .precedence = atom};
      break;
    case OpKind::Library:
      check_names(op.text, 2);
      item = {.text = op.text, .precedence = atom};
      break;
    case OpKind::Path:
      item = {.text = op.text, .precedence = atom};
      break;
    case OpKind::Index:
      item = {.text = names.index(op.binder), .precedence = atom};
      break;
    case OpKind::Neg:
    case OpKind::Not: {
      const std::string operand = wrap(pop(), unary);
      item = {.text = (op.kind == OpKind::Neg ? "-" : "!") + operand,
              .precedence = unary};
      break;
    }
    case OpKind::Binary: {
      Item right = pop();
      Item left = pop();
      const int own = precedence(op.binary);
      const int left_least = (own == comparison) ? sum_level : own;
      const int right_least = (own == comparison) ? sum_level : own + 1;
      item = {.text = wrap(std::move(left), left_least) + ' ' +
                      std::string(spelling(op.binary)) + ' ' +
                      wrap(std::move(right), right_least),
              .precedence = own};
      break;
    }
    case OpKind::Is:
      check_names(op.text, 1);
      item = {.text = wrap(pop(), sum_level) + " is " + op.text,
              .precedence = comparison};
      break;
    case OpKind::Member:
      // A path of names, such as the one from a handle's member.
      check_names(op.text);
      item = {.text = wrap(pop(), atom) + '.' + op.text, .precedence = atom};
      break;
    case OpKind::MemberOf:
      item = {.text = wrap(pop(), atom) + "._", .precedence = atom};
      break;
    case OpKind::At: {
      const std::string index = wrap(pop(), or_level);
      item = {.text = wrap(pop(), atom) + '[' + index + ']',
              .precedence = atom};
      break;
    }
    case OpKind::Call:
      item = {.text = std::string(function_name(op.function)) + '(' +
                      wrap(pop(), or_level) + ')',
              .precedence = atom};
      break;
    case OpKind::Comprehension: {
      const std::string body = wrap(pop(), or_level);
      std::string condition;
      if (op.flag)
        condition = " where " + wrap(pop(), or_level);
      const std::string domain = wrap(pop(), or_level);
      const std::string_view function =
          (op.quantifier == Quantifier::All)
              ? "all"
              : ((op.quantifier == Quantifier::Any) ? "any" : "sum");
      const std::string binder = names.binder(op.binder);
      check_names(binder, 1);
      std::string text(function);
      text += '(';
      text += binder;
      text += " in ";
      text += domain;
      text += condition;
      text += ": ";
      text += body;
      text += ')';
      item = {.text = std::move(text), .precedence = atom};
      break;
    }
    }
    stack.push_back(std::move(item));
  }
  Printed printed;
  if (!stack.empty())
    printed.text = wrap(pop(), minimum(level));
  if ((level == Level::Count) && starts_with_key(printed.text))
    printed.text = '(' + printed.text + ')';
  printed.problems = std::move(problems);
  return printed;
}

/// `source` as it is written inside a string literal
std::string escaped(std::string_view source) {
  const std::string literal = string_literal(source);
  return literal.substr(1, literal.size() - 2);
}

void new_line(std::string &text, std::size_t depth) {
  text += '\n';
  for (std::size_t i = 0; i < depth; i++)
    text += indent;
}

} // namespace

std::string string_literal(std::string_view text) {
  std::string literal = "\"";
  for (const char c : text) {
    switch (c) {
    case '"':
      literal += "\\\"";
      break;
    case '\\':
      literal += "\\\\";
      break;
    case '\n':
      literal += "\\n";
      break;
    case '\r':
      literal += "\\r";
      break;
    case '\t':
      literal += "\\t";
      break;
    default:
      if (static_cast<unsigned char>(c) < 0x20) {
        std::array<char, 8> hex{};
        const std::to_chars_result result = std::to_chars(
            hex.data(), hex.data() + hex.size(),
            static_cast<unsigned>(static_cast<unsigned char>(c)), 16);
        literal += "\\u{" + std::string(hex.data(), result.ptr) + '}';
      } else {
        literal += c;
      }
    }
  }
  literal += '"';
  return literal;
}

bool is_name(std::string_view name) {
  const auto letter = [](char c) {
    return ((c >= 'a') && (c <= 'z')) || ((c >= 'A') && (c <= 'Z')) ||
           (c == '_');
  };
  if (name.empty() || !letter(name.front()))
    return false;
  return std::ranges::all_of(name.substr(1), [&](char c) {
    return letter(c) || ((c >= '0') && (c <= '9'));
  });
}

std::optional<std::string> name_problem(std::string_view name) {
  if (is_name(name) && (name != "_"))
    return std::nullopt;
  return string_literal(name) +
         " is not a name; names are identifiers other than `_`";
}

Rendered render(const State &state) {
  const Tokens tokens = flatten(state);
  Names names(state, tokens);
  Rendered rendered;
  std::string &text = rendered.text;
  std::size_t depth = 0;
  std::optional<std::source_location> site;
  bool in_string = false;
  for (std::size_t index = 0; index < tokens.size(); index++) {
    const Token &token = tokens[index];
    switch (token.kind) {
    case Token::Kind::Statement:
      if (!text.empty()) {
        new_line(text, depth);
      }
      rendered.sites.push_back({.start = text.size(), .site = token.site});
      site = token.site;
      break;
    case Token::Kind::Text:
      text += in_string ? escaped(token.text) : token.text;
      break;
    case Token::Kind::Expr: {
      Printed printed = expression(token.ops, token.level, names);
      for (std::string &message : printed.problems)
        if (site)
          rendered.issues.push_back({.kind = BuildErrorKind::Printable,
                                     .message = std::move(message),
                                     .site = *site});
      text += in_string ? escaped(printed.text) : printed.text;
      break;
    }
    case Token::Kind::Open:
      if (!text.ends_with(' '))
        text += ' ';
      if ((index + 1 < tokens.size()) &&
          (tokens[index + 1].kind == Token::Kind::Close)) {
        text += "{}";
        index++;
      } else {
        text += '{';
        depth++;
      }
      break;
    case Token::Kind::Close:
      depth = (depth > 0) ? depth - 1 : 0;
      new_line(text, depth);
      text += '}';
      break;
    case Token::Kind::Slot:
      break;
    case Token::Kind::InString:
      in_string = token.inside;
      break;
    }
  }
  if (!text.empty())
    text += '\n';
  return rendered;
}

} // namespace iris::build::detail
