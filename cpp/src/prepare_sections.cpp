#include "preparer.hpp"

#include "numbers.hpp"

#include <algorithm>
#include <memory>
#include <string_view>
#include <utility>

namespace iris::detail {

// `sections` (spec/1.0/reading.md, sections): arms with labels,
// occurrences, defaults and prerequisites, and the terminator that closes
// them. The arms write fields of the enclosing record in declaration order
// and bind them in the enclosing scope, so a later arm can use an earlier
// one. Such a use makes the earlier arm a prerequisite of the later arm's
// header.

namespace {

/// Return `label` with runs of spaces and tabs as one space and none at
/// its ends or beside a colon, the padding a match allows
String normalized(std::string_view label) {
  String words;
  std::size_t at = 0;
  while (at < label.size()) {
    if ((label[at] == ' ') || (label[at] == '\t')) {
      at++;
      continue;
    }
    std::size_t end = at;
    while ((end < label.size()) && (label[end] != ' ') && (label[end] != '\t'))
      end++;
    if (!words.empty())
      words += ' ';
    words += label.substr(at, end - at);
    at = end;
  }
  String text;
  for (std::size_t i = 0; i < words.size(); i++) {
    const bool beside_colon =
        (words[i] == ' ') &&
        (((i > 0) && (words[i - 1] == ':')) ||
         ((i + 1 < words.size()) && (words[i + 1] == ':')));
    if (!beside_colon)
      text += words[i];
  }
  return text;
}

/// Return the first word of a normalized label or literal, up to a space
/// or colon
std::string_view first_word(std::string_view text) {
  return text.substr(0, std::min(text.find(' '), text.find(':')));
}

/// Return whether `text` is an integer: digits after an optional sign
bool is_integer_text(std::string_view text) {
  if (!text.empty() && ((text[0] == '+') || (text[0] == '-')))
    text.remove_prefix(1);
  return !text.empty() && std::ranges::all_of(text, [](char c) {
    return (c >= '0') && (c <= '9');
  });
}

/// Return the scalar reader under the lines of `reader`, if it is one
const PlanReader *base_scalar(const PlanReader &reader) {
  const PlanReader *at = &reader;
  while (at->kind == PlanReaderKind::Line)
    at = at->element.get();
  return (at->kind == PlanReaderKind::Scalar) ? at : nullptr;
}

} // namespace

Node<PlanStmt> Preparer::sections(const Stmt &stmt, const Target &target,
                                  LineContext context) {
  line_boundary(stmt.keyword, context);
  auto plan = make_filled<PlanSections>([&](PlanSections &made) {
    made.keyword = stmt.keyword;
    made.until = stmt.until;
    made.skip_other = stmt.skip_other;
  });
  Seq<Seq<Use>> uses;
  Seq<std::pair<std::size_t, std::size_t>> slots;
  const std::size_t requirements = requirements_.size();
  for (const Arm &arm : stmt.arms) {
    if (arm.name.text != "_")
      slots.emplace_back(scopes_.back().values.size(), plan->arms.size());
    uses.push_back(collect(arm, *plan, target, context));
    const Seq<PlanLabel> &labels = plan->arms.back().labels;
    for (std::size_t label = 0; label < labels.size(); label++)
      plan->labels.add(labels[label].text, {plan->arms.size() - 1, label});
  }
  plan->labels.sort();
  disjoint(*plan);
  prerequisites(plan->arms, uses, slots);
  // Facts that hold before the sections can decide a `required when`
  // condition, guaranteeing its field once the sections close
  require_decided(requirements, target);
  if (stmt.terminator)
    terminator(stmt, *plan, target);
  return make_filled<PlanStmt>([&](PlanStmt &made) {
    made.kind = PlanStmtKind::Sections;
    made.keyword = stmt.keyword;
    made.sections = std::move(plan);
  });
}

/// Prepare the terminator pattern of the sections `stmt`
void Preparer::terminator(const Stmt &stmt, PlanSections &plan,
                          const Target &target) {
  const Reader &line = *stmt.terminator;
  plan.terminator = make_filled<PlanReader>([&](PlanReader &made) {
    made.kind = PlanReaderKind::Pattern;
    made.range = stmt.until;
    made.literal = line.literal;
    made.parts = pattern(line.parts, line.literal, target);
    made.column = target.record;
  });
  commit(plan, line.literal);
}

/// Prepare `arm` as the next arm of `plan`, and return the uses of values
/// in it, which an enclosing arm that collects them has too
Seq<Use> Preparer::collect(const Arm &arm, PlanSections &plan,
                           const Target &target, LineContext context) {
  const Depth depth(depth_);
  // The condition of `required when` is evaluated as the sections close, so
  // the arms it uses are no prerequisites
  Node<PlanExpr> required;
  const Decision *decision = nullptr;
  if (arm.modifier == ArmModifier::RequiredWhen)
    required = requirement(*arm.condition, decision);
  Seq<Use> outer = std::exchange(uses_, {});
  collecting_++;
  PlanArm &prepared = plan.arms.emplace_back();
  this->arm(arm, prepared, target, context);
  collecting_--;
  prepared.condition = std::move(required);
  if ((decision != nullptr) && !prepared.name.empty())
    require({.condition = decision,
             .record = target.record,
             .node = prepared.column});
  Seq<Use> own = std::exchange(uses_, std::move(outer));
  if (collecting_ > 0)
    uses_.insert(uses_.end(), own.begin(), own.end());
  return own;
}

/// Prepare the condition `expr` of `required when`, and set how facts
/// decide it
Node<PlanExpr> Preparer::requirement(const Expr &expr,
                                     const Decision *&decision) {
  Typed typed = condition(expr);
  decision = typed.decision;
  return std::move(typed.expr);
}

/// Prepare an arm into `plan`, which declares its field in the record of
/// `target` unless it discards what it reads
void Preparer::arm(const Arm &arm, PlanArm &plan, const Target &target,
                   LineContext context) {
  plan.after = arm.after;
  for (const Label &label : arm.labels)
    add_label(plan, label);
  const bool discarded = arm.name.text == "_";
  if (!discarded)
    declarable(arm.name, target);
  if (arm.lower) {
    if (arm.modifier != ArmModifier::None)
      fail(ErrorCode::SourceContext,
           "a keyed arm occurs once per key and takes no modifier",
           arm.modifier_range);
    keyed(arm, plan);
  } else {
    // An inline arm reads the rest of its header line
    plan.reader =
        reader(*arm.reader, arm.after ? context : LineContext::Bounded);
    occurrence(arm, plan);
  }
  // Discarded payloads belong to the record without being a field of it, as
  // those of a keyed arm do
  if (arm.lower || discarded)
    schema_.nodes[plan.reader->column].parent = target.record;
  if (!discarded) {
    plan.name = arm.name.text;
    declare_field(arm.name.text, target.record, plan.column);
  }
}

void Preparer::add_label(PlanArm &plan, const Label &label) {
  plan.labels.push_back({.text = normalized(label.text), .range = label.range});
}

/// Set how often the arm `plan`, which is not keyed, occurs, and the column
/// of its value
void Preparer::occurrence(const Arm &arm, PlanArm &plan) {
  if (arm.default_value)
    plan.default_value = default_value(arm, *plan.reader);
  if ((arm.modifier != ArmModifier::None) && plan.default_value)
    fail(ErrorCode::SourceContext, "an arm with a default takes no modifier",
         plan.default_value->range);
  plan.column = plan.reader->column;
  switch (arm.modifier) {
  case ArmModifier::None:
    plan.occurrence =
        plan.default_value ? Occurrence::Default : Occurrence::Required;
    break;
  case ArmModifier::Optional:
    plan.occurrence = Occurrence::Optional;
    make_optional(plan.column);
    break;
  case ArmModifier::RequiredWhen:
    plan.occurrence = Occurrence::RequiredWhen;
    make_optional(plan.column);
    break;
  case ArmModifier::Many:
    plan.occurrence = Occurrence::Many;
    plan.column = add_node(Kind::Array);
    add_element(plan.column, plan.reader->column);
    break;
  }
}

/// Prepare `keyed LOWER..UPPER of PAYLOAD [default VALUE]`. The payloads
/// are read into columns of their own, which a missing key leaves out, and
/// moved into the array of the field in key order when the sections close.
void Preparer::keyed(const Arm &arm, PlanArm &plan) {
  plan.occurrence = Occurrence::Keyed;
  plan.keyed = arm.keyed;
  plan.lower = integer(*arm.lower, arm.lower->range);
  plan.upper = integer(*arm.upper, arm.upper->range);
  plan.reader = reader(*arm.reader, LineContext::Bounded);
  const std::size_t payload = plan.reader->column;
  if (arm.default_value)
    plan.default_value = default_value(arm, *plan.reader);
  // The payloads are moved with their inputs
  keep_tree(payload);
  if (arm.name.text == "_")
    return;
  plan.column = add_node(Kind::Array);
  const std::size_t element = copy_node(payload, false);
  if (!plan.default_value)
    make_optional(element);
  add_element(plan.column, element);
  kept_[plan.column] = true;
}

/// Return the literal `default VALUE` of `arm`, of the type of its scalar
/// `reader`. Its bounds are checked when the default is used.
DefaultValue Preparer::default_value(const Arm &arm,
                                     const PlanReader &reader) const {
  const Expr &literal = *arm.default_value;
  const PlanReader *scalar = base_scalar(reader);
  DefaultValue value{.range = arm.default_range};
  if ((scalar != nullptr) && ((scalar->scalar == ScalarKind::Float) ||
                              (scalar->scalar == ScalarKind::Decimal))) {
    // A number literal converts as the reader converts its text. A
    // parenthesised literal is no literal, and fails at its parentheses.
    const bool bare = arm.default_range.start == literal.range.start;
    bool fits = false;
    if (bare && ((literal.kind == ExprKind::Int) ||
                 (literal.kind == ExprKind::Float))) {
      const String spelling = number_spelling(literal.range);
      if (scalar->scalar == ScalarKind::Float) {
        fits = read_float(spelling, value.number) == NumberRead::Value;
        value.floating = true;
      } else {
        fits = read_decimal(spelling, scalar->places, value.value) ==
               NumberRead::Value;
        value.integer = true;
      }
    }
    if (!fits)
      fail(ErrorCode::SourceType,
           "the default does not fit the arm's scalar reader",
           bare ? literal.range : arm.default_range);
    return value;
  }
  // A parenthesised literal is no literal
  if (arm.default_range.start != literal.range.start) {
    fail(ErrorCode::SourceType, "expected an int, bigint or string literal",
         arm.default_range);
  } else if (literal.kind == ExprKind::Int) {
    value.integer = true;
    value.value = literal.value;
  } else if (literal.kind == ExprKind::BigInt) {
    value.bigint = true;
    value.text = literal.text;
  } else if (literal.kind == ExprKind::String) {
    value.text = literal.text;
  } else {
    fail(ErrorCode::SourceType, "expected an int, bigint or string literal",
         literal.range);
  }
  const bool word = !value.integer && !value.bigint;
  bool fits = false;
  if (scalar != nullptr) {
    switch (scalar->scalar) {
    case ScalarKind::Int:
      fits = value.integer;
      break;
    case ScalarKind::BigInt:
      fits = value.bigint;
      break;
    case ScalarKind::Vocabulary:
      if (scalar->index_base) {
        // An index of one of the words
        const std::optional<std::int64_t> at =
            checked_sub(value.value, *scalar->index_base);
        fits = value.integer && at && (*at >= 0) &&
               std::cmp_less(*at, scalar->words.size());
      } else {
        fits = word && (std::ranges::find(scalar->words, value.text) !=
                        scalar->words.end());
      }
      break;
    case ScalarKind::Layouts:
      fits = word &&
             (std::ranges::find(scalar->layouts, value.text,
                                &LayoutEntry::word) != scalar->layouts.end());
      break;
    default:
      fits = word;
      break;
    }
  }
  if (!fits)
    fail(ErrorCode::SourceType,
         "the default does not fit the arm's scalar reader", literal.range);
  return value;
}

String Preparer::number_spelling(Bytes range) const {
  const std::string_view text =
      spec_.bytes.substr(range.start, range.end - range.start);
  if (!text.starts_with('-'))
    return String(text);
  // The sign and the number, without the space between them
  String spelling("-");
  const std::size_t digits = text.find_first_not_of(" \t", 1);
  spelling += text.substr(digits);
  return spelling;
}

/// Fail at the first label that one line could match besides an earlier
/// one, except that an `after` label may equal an inline one: it wins on a
/// bare line
void Preparer::disjoint(const PlanSections &plan) const {
  using Place = std::pair<std::size_t, std::size_t>;
  std::optional<Place> first;
  // The inline labels that the current one starts with, shortest first,
  // each at its first place. They sort before it.
  Seq<std::pair<std::string_view, Place>> starts;
  std::optional<std::string_view> last_after;
  for (const auto &[label, place] : plan.labels.sorted()) {
    const std::string_view text = label;
    const bool after = plan.arms[place.first].after;
    while (!starts.empty() && !text.starts_with(starts.back().first))
      starts.pop_back();
    std::optional<Place> overlap;
    for (const auto &[start, other] : starts) {
      const std::string_view rest = text.substr(start.size());
      // A line that matches the longer label matches the shorter one when a
      // token boundary or a colon follows it
      const bool covers =
          rest.empty() ? !after
                       : (start.ends_with(':') || rest.starts_with(' ') ||
                          rest.starts_with(':'));
      if (covers && (!overlap || (other < *overlap)))
        overlap = other;
    }
    if (after) {
      if (last_after == text)
        overlap = place;
      last_after = text;
    } else if (starts.empty() || (starts.back().first != text)) {
      starts.emplace_back(text, place);
    }
    if (overlap) {
      const Place later = std::max(*overlap, place);
      first = first ? std::min(*first, later) : later;
    }
  }
  if (first)
    fail(ErrorCode::SourceDuplicate,
         "this label overlaps an earlier label of these sections",
         plan.arms[first->first].labels[first->second].range);
}

/// Record the earlier arms that each arm uses, which must occur exactly
/// once: required, or with a default
void Preparer::prerequisites(
    Seq<PlanArm> &arms, const Seq<Seq<Use>> &uses,
    const Seq<std::pair<std::size_t, std::size_t>> &slots) const {
  for (std::size_t index = 0; index < arms.size(); index++) {
    Seq<std::size_t> &prerequisites = arms[index].prerequisites;
    for (const Use &use : uses[index]) {
      if (use.level != level())
        continue;
      const auto bound = std::ranges::lower_bound(
          slots, use.slot, {}, &std::pair<std::size_t, std::size_t>::first);
      if ((bound == slots.end()) || (bound->first != use.slot))
        continue;
      const std::size_t earlier = bound->second;
      const Occurrence occurrence = arms[earlier].occurrence;
      if ((occurrence != Occurrence::Required) &&
          (occurrence != Occurrence::Default))
        fail(ErrorCode::SourceContext,
             "a section arm can only use an earlier arm that occurs exactly "
             "once",
             use.range);
      prerequisites.push_back(earlier);
    }
    std::ranges::sort(prerequisites);
    const auto repeated = std::ranges::unique(prerequisites);
    prerequisites.erase(repeated.begin(), repeated.end());
  }
}

/// Decide how a line commits to the terminator of `plan`, whose pattern is
/// the string `literal`: its leading literal word, or a leading int
/// capture. No label may start such a line.
void Preparer::commit(PlanSections &plan, Bytes literal) const {
  const Seq<PlanPatternPart> &parts = plan.terminator->parts;
  bool committed = false;
  if (!parts.empty() && (parts.front().kind == PatternPartKind::Literal)) {
    plan.commit = Commit::Word;
    plan.commit_word = first_word(normalized(parts.front().text));
    committed = !plan.commit_word.empty();
  } else if (!parts.empty() &&
             (parts.front().kind == PatternPartKind::Capture) &&
             (parts.front().reader->scalar == ScalarKind::Int)) {
    plan.commit = Commit::Integer;
    committed = true;
  }
  if (!committed)
    fail(ErrorCode::SourcePattern,
         "a section terminator starts with a literal word or an int capture",
         literal);
  for (const PlanArm &arm : plan.arms)
    for (const PlanLabel &label : arm.labels) {
      const std::string_view first = first_word(label.text);
      const bool closes = (plan.commit == Commit::Word)
                              ? (first == std::string_view(plan.commit_word))
                              : is_integer_text(first);
      if (closes)
        fail(ErrorCode::SourceDuplicate,
             "the section terminator closes on this label", label.range);
    }
}

} // namespace iris::detail
