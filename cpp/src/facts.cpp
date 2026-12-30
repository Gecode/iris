#include "facts.hpp"

#include <algorithm>
#include <compare>
#include <cstddef>
#include <iterator>
#include <optional>
#include <span>
#include <utility>

namespace iris::detail {

namespace {

/// Return the fact of `facts` that tells about the same as `fact`, or null:
/// an equal fact, or the last bound on the same side of the same value,
/// which is the tightest one in a list of `union_of`
const FactPath *like(const Seq<FactPath> &facts, const FactPath &fact) {
  if (!fact.is_bound()) {
    const auto it = std::ranges::find(facts, fact);
    return (it != facts.end()) ? &*it : nullptr;
  }
  for (std::size_t i = facts.size(); i-- > 0;)
    if (facts[i].bounds_like(fact))
      return &facts[i];
  return nullptr;
}

/// Return the facts of `a`, then those of `b` that add something to them,
/// which hold together. A bound stays beside a tighter one after it, since
/// that one can contradict a fact recorded earlier.
Seq<FactPath> union_of(const Seq<FactPath> &a, const Seq<FactPath> &b) {
  Seq<FactPath> paths = a;
  for (const FactPath &path : b) {
    const FactPath *known = like(path.is_bound() ? paths : a, path);
    if ((known == nullptr) || (path.is_bound() && path.tighter(*known)))
      paths.push_back(path);
  }
  return paths;
}

/// Return the facts of `a` that hold where those of `b` do too: of the
/// tightest bounds on one side the weaker one
Seq<FactPath> common_of(const Seq<FactPath> &a, const Seq<FactPath> &b) {
  Seq<FactPath> paths;
  for (const FactPath &path : a) {
    const FactPath *other = like(b, path);
    if ((other == nullptr) ||
        (path.is_bound() && (like(paths, path) != nullptr)))
      continue;
    const FactPath &own = path.is_bound() ? *like(a, path) : path;
    paths.push_back((path.is_bound() && own.tighter(*other)) ? *other : own);
  }
  return paths;
}

/// Return the bigint that the bound `fact` names
const String &bound_of(const FactPath &fact) {
  return fact.steps.back().literal.text;
}

} // namespace

Seq<FactPath> presence(const FactPath &path) {
  Seq<FactPath> facts;
  for (std::size_t kept = 0; kept <= path.steps.size(); kept++)
    facts.push_back(path.prefix(kept));
  return facts;
}

Facts negated(Facts facts) {
  std::swap(facts.when_true, facts.when_false);
  return facts;
}

Facts conjunction(const Facts &a, const Facts &b) {
  return {.when_true = union_of(a.when_true, b.when_true),
          .when_false =
              common_of(a.when_false, union_of(a.when_true, b.when_false))};
}

Facts disjunction(const Facts &a, const Facts &b) {
  return {.when_true =
              common_of(a.when_true, union_of(a.when_false, b.when_true)),
          .when_false = union_of(a.when_false, b.when_false)};
}

Facts lifted(const FactPath &source, const Facts &body, std::size_t binder) {
  Facts facts;
  for (const FactPath &path : body.when_true) {
    if (path.value != binder)
      continue;
    if (facts.when_true.empty())
      facts.when_true = presence(source);
    FactPath each = source;
    each.steps.push_back({.kind = FactStepKind::Each});
    each.steps.insert(each.steps.end(), path.steps.begin(), path.steps.end());
    facts.when_true.push_back(std::move(each));
  }
  return facts;
}

FactPath FactPath::generic() const {
  FactPath path = *this;
  std::ranges::replace(path.steps, FactStepKind::Index,
                       FactStep{.kind = FactStepKind::Each}, &FactStep::kind);
  return path;
}

FactPath FactPath::prefix(std::size_t kept) const {
  FactPath path{.value = value};
  path.steps.assign(steps.begin(),
                    steps.begin() + static_cast<std::ptrdiff_t>(kept));
  return path;
}

FactPath FactPath::key() const {
  FactPath key = *this;
  if (is_tag() || is_bound() ||
      (!key.steps.empty() && (key.steps.back().kind == FactStepKind::Equal)))
    key.steps.back() = {.kind = key.steps.back().kind};
  return key;
}

bool FactPath::bounds_like(const FactPath &other) const {
  return is_bound() && other.is_bound() && (value == other.value) &&
         (steps.size() == other.steps.size()) &&
         (steps.back().kind == other.steps.back().kind) &&
         std::equal(steps.begin(), steps.end() - 1, other.steps.begin());
}

bool FactPath::tighter(const FactPath &other) const {
  const std::strong_ordering order =
      compare_bigint(bound_of(*this), bound_of(other));
  return (steps.back().kind == FactStepKind::AtLeast) ? (order > 0)
                                                      : (order < 0);
}

void FactList::add(FactPath fact) {
  if (fact.is_bound()) {
    Seq<std::size_t> &tightest = bounds_[fact.key()];
    if (tightest.empty() || fact.tighter(facts_[tightest.back()]))
      tightest.push_back(facts_.size());
  } else {
    first_.try_emplace(fact.key(), facts_.size());
  }
  facts_.push_back(std::move(fact));
}

void FactList::truncate(std::size_t kept) {
  while (facts_.size() > kept) {
    const FactPath key = facts_.back().key();
    if (facts_.back().is_bound()) {
      Seq<std::size_t> &tightest = bounds_.find(key)->second;
      if (!tightest.empty() && (tightest.back() == facts_.size() - 1))
        tightest.pop_back();
    } else if (const auto it = first_.find(key);
               it->second == facts_.size() - 1) {
      first_.erase(it);
    }
    facts_.pop_back();
  }
}

std::optional<std::size_t> FactList::find(const FactPath &key,
                                          std::size_t visible) const {
  const auto it = first_.find(key);
  if ((it == first_.end()) || (it->second >= visible))
    return std::nullopt;
  return it->second;
}

const FactPath *FactList::bound(const FactPath &key,
                                std::size_t visible) const {
  const auto it = bounds_.find(key);
  if (it == bounds_.end())
    return nullptr;
  const auto after = std::ranges::lower_bound(it->second, visible);
  return (after == it->second.begin()) ? nullptr : &facts_[*(after - 1)];
}

const FactPath *KnownFacts::bound(const FactPath &key) const {
  const FactPath *tightest = nullptr;
  for (const auto &[list, visible] : lists_)
    if (const FactPath *bound = list->bound(key, visible);
        (bound != nullptr) &&
        ((tightest == nullptr) || bound->tighter(*tightest)))
      tightest = bound;
  return tightest;
}

std::optional<KnownFacts::Found> KnownFacts::find(const FactPath &key) const {
  for (std::size_t i = 0; i < lists_.size(); i++) {
    const auto [list, visible] = lists_[i];
    if (const std::optional<std::size_t> at = list->find(key, visible))
      return Found{.place = {i, *at}, .fact = &list->facts()[*at]};
  }
  return std::nullopt;
}

Seq<FactPath> KnownFacts::covering(const FactPath &path) const {
  if (!path.has(FactStepKind::Index))
    return {path};
  // The path itself comes first
  Seq<FactPath> covering{{.value = path.value}};
  for (const FactStep &step : path.steps) {
    Seq<FactPath> every;
    if (step.kind == FactStepKind::Index)
      for (const FactPath &known : covering)
        every.push_back(known.with({.kind = FactStepKind::Each}));
    for (FactPath &known : covering)
      known.steps.push_back(step);
    std::ranges::move(every, std::back_inserter(covering));
    // What is known of a value comes with the presence of each value on the
    // way to it, but a size has no presence
    if (step.kind != FactStepKind::Size)
      covering.erase(
          std::remove_if(covering.begin() + 1, covering.end(),
                         [this](const FactPath &at) { return !find(at); }),
          covering.end());
  }
  return covering;
}

bool KnownFacts::present(const FactPath &path) const {
  return find(path) ||
         (path.has(FactStepKind::Index) &&
          std::ranges::any_of(covering(path), [this](const FactPath &at) {
            return find(at).has_value();
          }));
}

std::optional<KnownFacts::Found> KnownFacts::about(const FactPath &path,
                                                   const FactStep &step) const {
  std::optional<Found> first;
  for (const FactPath &at : covering(path))
    if (const std::optional<Found> found = find(at.with(step));
        found && (!first || (found->place < first->place)))
      first = found;
  return first;
}

std::optional<std::size_t> KnownFacts::tag(const FactPath &path) const {
  const std::optional<Found> found = about(path, {.kind = FactStepKind::Tag});
  if (!found)
    return std::nullopt;
  return found->fact->steps.back().field;
}

const FactPath *KnownFacts::bound(const FactPath &path,
                                  FactStepKind side) const {
  const FactPath *tightest = nullptr;
  for (const FactPath &at : covering(path))
    if (const FactPath *bound = this->bound(at.with({.kind = side}));
        (bound != nullptr) &&
        ((tightest == nullptr) || bound->tighter(*tightest)))
      tightest = bound;
  return tightest;
}

std::optional<bool> Decider::decide(const Decision *decision) {
  if (decision == nullptr)
    return std::nullopt;
  Seq<const Decision *> pending{decision};
  while (!pending.empty()) {
    const Decision &at = *pending.back();
    // The operands come first
    bool ready = true;
    for (const Decision *operand : {at.left, at.right})
      if ((operand != nullptr) && !values_.contains(operand)) {
        pending.push_back(operand);
        ready = false;
      }
    if (!ready)
      continue;
    pending.pop_back();
    const auto [it, added] = values_.try_emplace(&at, value(at));
    if (added && !it->second)
      open_.push_back(&at);
  }
  return values_.find(decision)->second;
}

void Decider::reopen() {
  for (const Decision *decision : open_)
    values_.erase(decision);
  open_.clear();
}

std::optional<bool> Decider::value(const Decision &decision) const {
  const auto operand = [this](const Decision *of) {
    return (of != nullptr) ? values_.find(of)->second : std::nullopt;
  };
  switch (decision.kind) {
  case DecisionKind::Constant:
    return decision.truth;
  case DecisionKind::Not: {
    const std::optional<bool> value = operand(decision.left);
    return value ? std::optional<bool>(!*value) : std::nullopt;
  }
  case DecisionKind::And:
  case DecisionKind::Or: {
    const std::optional<bool> left = operand(decision.left);
    const std::optional<bool> right = operand(decision.right);
    const bool decisive = decision.kind == DecisionKind::Or;
    if ((left == decisive) || (right == decisive))
      return decisive;
    if (left && right)
      return !decisive;
    return std::nullopt;
  }
  case DecisionKind::Present:
    if (known_.present(decision.path))
      return true;
    return std::nullopt;
  case DecisionKind::Tag:
    if (const std::optional<std::size_t> arm = known_.tag(decision.path))
      return *arm == decision.arm;
    return std::nullopt;
  case DecisionKind::Equal:
  case DecisionKind::AtLeast: {
    const std::optional<bool> holds = (decision.kind == DecisionKind::Equal)
                                          ? equal(decision)
                                          : at_least(decision);
    return holds ? std::optional<bool>(*holds == decision.truth) : std::nullopt;
  }
  }
  return std::nullopt;
}

std::optional<bool> Decider::equal(const Decision &decision) const {
  const auto equal = known_.about(decision.path, {.kind = FactStepKind::Equal});
  const auto unequal =
      known_.about(decision.path, {.kind = FactStepKind::Unequal,
                                   .literal = decision.literal});
  if (equal || unequal) {
    // The earlier of the two decides
    if (!equal || (unequal && (unequal->place < equal->place)))
      return false;
    return equal->fact->steps.back().literal == decision.literal;
  }
  const std::optional<String> value = integer_of(decision.literal);
  if (!value)
    return std::nullopt;
  const FactPath *least = known_.bound(decision.path, FactStepKind::AtLeast);
  const FactPath *greatest = known_.bound(decision.path, FactStepKind::AtMost);
  if (((least != nullptr) && (compare_bigint(*value, bound_of(*least)) < 0)) ||
      ((greatest != nullptr) &&
       (compare_bigint(*value, bound_of(*greatest)) > 0)))
    return false;
  // Both bounds are the literal
  if ((least != nullptr) && (greatest != nullptr) &&
      (bound_of(*least) == bound_of(*greatest)))
    return true;
  return std::nullopt;
}

std::optional<bool> Decider::at_least(const Decision &decision) const {
  const String &value = decision.literal.text;
  const FactPath *least = known_.bound(decision.path, FactStepKind::AtLeast);
  if ((least != nullptr) && (compare_bigint(bound_of(*least), value) >= 0))
    return true;
  const FactPath *greatest = known_.bound(decision.path, FactStepKind::AtMost);
  if ((greatest != nullptr) && (compare_bigint(bound_of(*greatest), value) < 0))
    return false;
  return std::nullopt;
}

bool contradicts(const KnownFacts &known, const FactPath &fact) {
  if (!fact.is_tag() && !fact.tells_value())
    return false;
  const FactStep &last = fact.steps.back();
  Decision told{.truth = true, .path = fact, .literal = last.literal};
  told.path.steps.pop_back();
  switch (last.kind) {
  case FactStepKind::Tag:
    told.kind = DecisionKind::Tag;
    told.arm = last.field;
    break;
  case FactStepKind::Equal:
  case FactStepKind::Unequal:
    told.kind = DecisionKind::Equal;
    told.truth = last.kind == FactStepKind::Equal;
    break;
  case FactStepKind::AtMost:
    // Less than the integer after it
    told.kind = DecisionKind::AtLeast;
    told.literal.text = add_bigint(last.literal.text, "1");
    told.truth = false;
    break;
  default:
    told.kind = DecisionKind::AtLeast;
    break;
  }
  return Decider(known).decide(&told) == false;
}

Deciding deciding(const Decision *decision) {
  Deciding found;
  Set<FactPath> &keys = found.keys;
  Set<const Decision *> seen;
  Seq<const Decision *> pending{decision};
  while (!pending.empty()) {
    const Decision *at = pending.back();
    pending.pop_back();
    if ((at == nullptr) || !seen.insert(at).second)
      continue;
    switch (at->kind) {
    case DecisionKind::Constant:
      break;
    case DecisionKind::Not:
    case DecisionKind::And:
    case DecisionKind::Or:
      pending.push_back(at->left);
      pending.push_back(at->right);
      break;
    case DecisionKind::Present:
      keys.insert(at->path);
      break;
    case DecisionKind::Tag:
      keys.insert(at->path.with({.kind = FactStepKind::Tag}));
      break;
    case DecisionKind::Equal:
      keys.insert(at->path.with({.kind = FactStepKind::Equal}));
      keys.insert(at->path.with(
          {.kind = FactStepKind::Unequal, .literal = at->literal}));
      if (std::optional<String> value = integer_of(at->literal))
        found.compared.emplace(at->path, std::move(*value));
      break;
    case DecisionKind::AtLeast:
      found.compared.emplace(at->path, at->literal.text);
      break;
    }
  }
  return found;
}

std::optional<String> integer_of(const FactLiteral &literal) {
  if (literal.operand == Operand::Int)
    return to_string(literal.integer);
  if (literal.operand == Operand::BigInt)
    return literal.text;
  return std::nullopt;
}

} // namespace iris::detail
