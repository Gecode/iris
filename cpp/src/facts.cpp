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

namespace {

/// Return the last step of the fact `fact` about the value at `path`, if
/// it is one
const FactStep *fact_about(const FactPath &fact, const FactPath &path) {
  if ((fact.level != path.level) || (fact.slot != path.slot) ||
      (fact.steps.size() != path.steps.size() + 1) ||
      !std::ranges::equal(std::span(fact.steps).first(path.steps.size()),
                          path.steps))
    return nullptr;
  return &fact.steps.back();
}

} // namespace

std::optional<bool> decided(const Decision *decision,
                            std::span<const FactPath> known) {
  if (decision == nullptr)
    return std::nullopt;
  switch (decision->kind) {
  case DecisionKind::Constant:
    return decision->truth;
  case DecisionKind::Not: {
    const std::optional<bool> operand = decided(decision->left.get(), known);
    return operand ? std::optional<bool>(!*operand) : std::nullopt;
  }
  case DecisionKind::And:
  case DecisionKind::Or: {
    const std::optional<bool> left = decided(decision->left.get(), known);
    const std::optional<bool> right = decided(decision->right.get(), known);
    const bool decisive = decision->kind == DecisionKind::Or;
    if ((left == decisive) || (right == decisive))
      return decisive;
    if (left && right)
      return !decisive;
    return std::nullopt;
  }
  case DecisionKind::Present:
    if (std::ranges::find(known, decision->path) != known.end())
      return true;
    return std::nullopt;
  case DecisionKind::Tag:
    for (const FactPath &fact : known)
      if (const FactStep *step = fact_about(fact, decision->path);
          (step != nullptr) && (step->kind == FactStepKind::Tag))
        return step->field == decision->arm;
    return std::nullopt;
  case DecisionKind::Equal:
    for (const FactPath &fact : known) {
      const FactStep *step = fact_about(fact, decision->path);
      if (step == nullptr)
        continue;
      if (step->kind == FactStepKind::Equal)
        return (step->literal == decision->literal) == decision->truth;
      if ((step->kind == FactStepKind::Unequal) &&
          (step->literal == decision->literal))
        return !decision->truth;
    }
    return std::nullopt;
  }
  return std::nullopt;
}

void require_present(SchemaTable &schema, std::size_t node,
                     std::span<const FactStep> steps) {
  SchemaNode &at = schema.nodes[node];
  at.optional = false;
  if (steps.empty())
    return;
  const FactStep &step = steps.front();
  const std::span<const FactStep> rest = steps.subspan(1);
  switch (step.kind) {
  case FactStepKind::Field:
    if (at.kind == Kind::Record)
      require_present(schema, at.children[step.field], rest);
    break;
  case FactStepKind::Each:
    if (at.kind == Kind::Array)
      require_present(schema, at.children.front(), rest);
    break;
  case FactStepKind::Member:
    if (at.kind != Kind::Variant)
      break;
    // The field of each arm that has it; the schema does not grow here
    for (std::size_t arm = 0; arm < schema.nodes[node].children.size(); arm++) {
      const SchemaNode &record = schema.nodes[schema.nodes[node].children[arm]];
      const auto it = std::ranges::find(record.names, step.name);
      if (it != record.names.end())
        require_present(
            schema,
            record
                .children[static_cast<std::size_t>(it - record.names.begin())],
            rest);
    }
    break;
  case FactStepKind::Tag:
    if (at.kind == Kind::Variant)
      at.known_arm = step.field;
    break;
  case FactStepKind::Equal:
  case FactStepKind::Unequal:
    // A literal fact guarantees the scalar present, nothing more
    break;
  }
}

} // namespace iris::detail
