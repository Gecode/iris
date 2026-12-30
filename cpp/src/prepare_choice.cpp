#include "preparer.hpp"

#include <algorithm>
#include <string_view>
#include <utility>

namespace iris::detail {

// Choices (spec/1.0/reading.md, alternatives): ordered branches, each
// reading the record of one arm of a variant after its pattern matches the
// next token or line by spelling. The variant node has the tags as its
// names and the arm records as its children.

namespace {

/// The most branches that reading tests one by one
constexpr std::size_t few_branches = 8;

/// What a capture matches by its spelling alone
enum class Spelled {
  Integer, ///< A signed run of digits, as int and bigint readers read
  Decimal, ///< A signed decimal, with an optional fraction
  Float,   ///< A signed decimal with an optional exponent
  Word,    ///< Any nonempty token
  Words,   ///< One of the listed words, of a vocabulary or of layouts
  Rest,    ///< The rest of the line
};

/// A part of the spelling of a pattern: normalized literal text, or what a
/// capture matches, as `spells` in pattern.cpp decides it. Two patterns of
/// equal spellings match the same items; broader overlaps are legal.
struct Spelling {
  bool capture = false;
  String text{};
  Spelled spelled = Spelled::Word;
  /// The words of a vocabulary or of layouts, sorted
  Seq<String> words{};

  friend auto operator<=>(const Spelling &, const Spelling &) = default;
};

/// Return `text` with each run of spaces and tabs as one space and none
/// beside a colon, where a blank may match nothing
String normalized(std::string_view text) {
  String runs;
  for (const char c : text) {
    const bool blank = (c == ' ') || (c == '\t');
    if (!blank)
      runs += c;
    else if (!runs.ends_with(' '))
      runs += ' ';
  }
  String result;
  for (std::size_t at = 0; at < runs.size(); at++) {
    const bool before =
        (runs[at] == ' ') && (at + 1 < runs.size()) && (runs[at + 1] == ':');
    const bool after =
        (runs[at] == ' ') && !result.empty() && result.ends_with(':');
    if (!before && !after)
      result += runs[at];
  }
  return result;
}

/// Return the spelling of the prepared pattern `parts`
Seq<Spelling> spelling(const Seq<PlanPatternPart> &parts) {
  Seq<Spelling> spelling;
  String text;
  const auto flush = [&] {
    if (!text.empty())
      spelling.push_back({.text = normalized(text)});
    text.clear();
  };
  for (const PlanPatternPart &part : parts) {
    switch (part.kind) {
    case PatternPartKind::Literal:
      text += part.text;
      break;
    case PatternPartKind::Blank:
      text += ' ';
      break;
    case PatternPartKind::Capture: {
      flush();
      Spelling capture{.capture = true};
      switch (part.reader->scalar) {
      case ScalarKind::Int:
      case ScalarKind::BigInt:
        capture.spelled = Spelled::Integer;
        break;
      case ScalarKind::Decimal:
        capture.spelled = Spelled::Decimal;
        break;
      case ScalarKind::Float:
        capture.spelled = Spelled::Float;
        break;
      case ScalarKind::Vocabulary:
        capture.spelled = Spelled::Words;
        capture.words = part.reader->words;
        std::ranges::sort(capture.words);
        break;
      case ScalarKind::Layouts:
        capture.spelled = Spelled::Words;
        for (const LayoutEntry &layout : part.reader->layouts)
          capture.words.push_back(layout.word);
        std::ranges::sort(capture.words);
        break;
      case ScalarKind::Rest:
        capture.spelled = Spelled::Rest;
        break;
      case ScalarKind::Word:
      case ScalarKind::Raw: // A capture never reads raw; it would take a token
        capture.spelled = Spelled::Word;
        break;
      }
      spelling.push_back(std::move(capture));
      break;
    }
    }
  }
  flush();
  return spelling;
}

/// Return the literal text of the prepared pattern `parts` before its first
/// capture, as a text of Prefixes: every item that matches the pattern
/// starts with it, though not only those. It leaves out a final blank, which
/// matches nothing before an empty `rest`.
String leading_text(const Seq<PlanPatternPart> &parts) {
  String leading;
  bool blank = false;
  for (const PlanPatternPart &part : parts) {
    switch (part.kind) {
    case PatternPartKind::Literal:
      if (std::exchange(blank, false))
        leading += ' ';
      leading += part.text;
      break;
    case PatternPartKind::Blank:
      blank = !part.optional;
      break;
    case PatternPartKind::Capture:
      return leading;
    }
  }
  return leading;
}

} // namespace

/// Prepare `choice { BRANCH ... }`, a variant with one arm for each
/// branch, whose patterns all match tokens or all match whole lines
Node<PlanReader> Preparer::choice(const Reader &reader, LineContext context) {
  auto plan = make_filled<PlanReader>([&](PlanReader &made) {
    made.kind = PlanReaderKind::Choice;
    made.range = reader.range;
  });
  plan->keyword = reader.keyword;
  if (reader.branches.empty())
    fail(ErrorCode::SourceSyntax, "a choice needs at least one branch",
         reader.keyword);
  plan->column = add_node(Kind::Variant);
  Set<Seq<Spelling>> spellings;
  for (const Branch &branch : reader.branches) {
    size_++;
    start_branch(reader, branch, *plan, context);
    this->branch(branch, *plan, context);
    if (branch.fallback)
      continue;
    if (!branch.line)
      token_pattern(branch, plan->branches.back().parts);
    if (!spellings.insert(spelling(plan->branches.back().parts)).second)
      fail(ErrorCode::SourceDuplicate,
           "an earlier pattern matches the same items", branch.literal);
  }
  if (plan->branches.size() > few_branches) {
    for (std::size_t i = 0; i < plan->branches.size(); i++)
      plan->leading.add(leading_text(plan->branches[i].parts), i);
    plan->leading.sort();
  }
  return plan;
}

/// Check the branch `branch` of the choice `reader` against the earlier
/// branches in `plan`
void Preparer::start_branch(const Reader &reader, const Branch &branch,
                            PlanReader &plan, LineContext context) {
  if (branch.fallback && (&branch != &reader.branches.back()))
    fail(ErrorCode::SourceContext, "only the last branch can be the fallback",
         *branch.fallback);
  if (branch.tag.text == "_")
    fail(ErrorCode::SourceName,
         "a branch needs a tag, and `_` only discards a read",
         branch.tag.range);
  if (find_name(plan.column, branch.tag.text))
    fail(ErrorCode::SourceDuplicate, "this tag already names a branch",
         branch.tag.range);
  if (branch.fallback)
    return;
  const bool line = branch.line.has_value();
  if (line)
    line_boundary(*branch.line, context);
  if (!plan.branches.empty() && (plan.whole_line != line))
    fail(ErrorCode::SourceContext,
         "every pattern of a choice needs the same scope", branch.literal);
  plan.whole_line = line;
}

/// Check the parts of the pattern of `branch`, which matches a token
void Preparer::token_pattern(const Branch &branch,
                             const Seq<PlanPatternPart> &parts) const {
  for (const PlanPatternPart &part : parts) {
    if (part.kind == PatternPartKind::Blank)
      fail(ErrorCode::SourcePattern, "a token pattern cannot contain blanks",
           branch.literal);
    if ((part.kind == PatternPartKind::Capture) &&
        (part.reader->scalar == ScalarKind::Rest))
      fail(ErrorCode::SourceContext,
           "a token pattern cannot read the rest of the line",
           part.reader->range);
  }
}

/// Prepare the branch `branch` as the next one of `choice`, in a scope of its
/// own: the arm record of its tag, whose first fields are the captures of its
/// pattern and the rest those of its block
void Preparer::branch(const Branch &branch, PlanReader &choice,
                      LineContext context) {
  const Depth depth(depth_);
  PlanBranch &plan = choice.branches.emplace_back();
  plan.fallback = branch.fallback.has_value();
  plan.literal = branch.literal;
  plan.column = add_node(Kind::Record);
  add_field(choice.column, branch.tag.text, plan.column);
  const Target target{.record = plan.column};
  push_scope();
  if (!plan.fallback)
    plan.parts = pattern(branch.parts, branch.literal, target);
  plan.body = statements(branch.body, target, context);
  settle(plan.column);
  pop_scope();
}

} // namespace iris::detail
