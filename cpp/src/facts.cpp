#include "facts.hpp"

#include <algorithm>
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
    each.steps.push_back({.each = true});
    each.steps.insert(each.steps.end(), path.steps.begin(), path.steps.end());
    facts.when_true.push_back(std::move(each));
  }
  return facts;
}

void require_present(SchemaTable &schema, std::size_t node,
                     const Seq<FactStep> &steps) {
  for (const FactStep &step : steps) {
    SchemaNode &at = schema.nodes[node];
    at.optional = false;
    if (step.each ? (at.kind != Kind::Array) : (at.kind != Kind::Record))
      return;
    node = at.children[step.each ? 0 : step.field];
  }
  schema.nodes[node].optional = false;
}

} // namespace iris::detail
