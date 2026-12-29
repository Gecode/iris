#include "facts.hpp"

#include <algorithm>
#include <optional>
#include <span>
#include <utility>

namespace iris::detail {

namespace {

/// Return the paths of `a`, then those of `b` that `a` lacks
Seq<FactPath> union_of(const Seq<FactPath> &a, const Seq<FactPath> &b) {
  Seq<FactPath> paths = a;
  for (const FactPath &path : b)
    if (std::ranges::find(a, path) == a.end())
      paths.push_back(path);
  return paths;
}

/// Return the paths of `a` that `b` has too
Seq<FactPath> common_of(const Seq<FactPath> &a, const Seq<FactPath> &b) {
  Seq<FactPath> paths;
  for (const FactPath &path : a)
    if (std::ranges::find(b, path) != b.end())
      paths.push_back(path);
  return paths;
}

} // namespace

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

Facts lifted(const FactPath &source, const Facts &body, std::size_t level) {
  Facts facts;
  for (const FactPath &path : body.when_true) {
    // The binder is the only value of its scope level
    if ((path.level != level) || (path.slot != 0))
      continue;
    FactPath each = source;
    each.steps.push_back({.kind = FactStepKind::Each});
    each.steps.insert(each.steps.end(), path.steps.begin(), path.steps.end());
    facts.when_true.push_back(std::move(each));
  }
  return facts;
}

Seq<FactPath> assumed_facts(const Facts &facts, bool holds) {
  Seq<FactPath> assumed;
  for (const FactPath &path : holds ? facts.when_true : facts.when_false)
    if (path.is_assumed())
      assumed.push_back(path);
  return assumed;
}

FactPath FactPath::key() const {
  FactPath key = *this;
  if (!key.steps.empty() && ((key.steps.back().kind == FactStepKind::Tag) ||
                             (key.steps.back().kind == FactStepKind::Equal)))
    key.steps.back() = {.kind = key.steps.back().kind};
  return key;
}

void FactList::add(FactPath fact) {
  first_.try_emplace(fact.key(), facts_.size());
  facts_.push_back(std::move(fact));
}

void FactList::truncate(std::size_t kept) {
  while (facts_.size() > kept) {
    const auto it = first_.find(facts_.back().key());
    if (it->second == facts_.size() - 1)
      first_.erase(it);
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

std::optional<KnownFacts::Found> KnownFacts::find(const FactPath &key) const {
  for (std::size_t i = 0; i < lists_.size(); i++) {
    const auto [list, visible] = lists_[i];
    if (const std::optional<std::size_t> at = list->find(key, visible))
      return Found{.place = {i, *at}, .fact = &list->facts()[*at]};
  }
  return std::nullopt;
}

std::optional<bool> Decider::decide(const Decision *decision) {
  if (decision == nullptr)
    return std::nullopt;
  Seq<const Decision *> pending{decision};
  while (!pending.empty()) {
    const Decision &at = *pending.back();
    // The operands come first
    bool ready = true;
    for (const Decision *operand : {at.left.get(), at.right.get()})
      if ((operand != nullptr) && !values_.contains(operand)) {
        pending.push_back(operand);
        ready = false;
      }
    if (!ready)
      continue;
    pending.pop_back();
    values_.try_emplace(&at, value(at));
  }
  return values_.find(decision)->second;
}

std::optional<bool> Decider::value(const Decision &decision) const {
  const auto operand = [this](const std::shared_ptr<const Decision> &of) {
    return of ? values_.find(of.get())->second : std::nullopt;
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
    if (known_.find(decision.path))
      return true;
    return std::nullopt;
  case DecisionKind::Tag:
    if (const auto found =
            known_.find(decision.path.with({.kind = FactStepKind::Tag})))
      return found->fact->steps.back().field == decision.arm;
    return std::nullopt;
  case DecisionKind::Equal: {
    const auto equal =
        known_.find(decision.path.with({.kind = FactStepKind::Equal}));
    const auto unequal = known_.find(decision.path.with(
        {.kind = FactStepKind::Unequal, .literal = decision.literal}));
    if (!equal && !unequal)
      return std::nullopt;
    // The earlier of the two decides
    if (!equal || (unequal && (unequal->place < equal->place)))
      return !decision.truth;
    return (equal->fact->steps.back().literal == decision.literal) ==
           decision.truth;
  }
  }
  return std::nullopt;
}

Set<FactPath> deciding(const Decision *decision) {
  Set<FactPath> keys;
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
      pending.push_back(at->left.get());
      pending.push_back(at->right.get());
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
      break;
    }
  }
  return keys;
}

} // namespace iris::detail
