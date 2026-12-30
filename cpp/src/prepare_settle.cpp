#include "preparer.hpp"

#include <algorithm>
#include <cstddef>
#include <optional>
#include <utility>

namespace iris::detail {

// The schema of the data (spec/1.0/values.md, what a successful check
// establishes). A record ends with the facts of all its checks, which then
// narrow the schema of its fields. A field that a path computes has the type
// of the values there, whether a check on them comes before or after it.

namespace {

/// Return the paths that name the values that `step` selects from those at
/// `paths`, as far as facts tell them present
Seq<FactPath> selected(const Seq<FactPath> &paths, const FactStep &step,
                       const KnownFacts &known) {
  Seq<FactPath> found;
  for (const FactPath &path : paths)
    if (FactPath inner = path.with(step); known.present(inner))
      found.push_back(std::move(inner));
  return found;
}

/// Return the arm that the first of `paths` with a tag fact gives a variant
std::optional<std::size_t> tag_at(const Seq<FactPath> &paths,
                                  const KnownFacts &known) {
  for (const FactPath &path : paths)
    if (const std::optional<std::size_t> tag = known.tag(path))
      return tag;
  return std::nullopt;
}

} // namespace

void Preparer::settle(std::size_t record) {
  const auto it = fields_.find(record);
  if (it == fields_.end())
    return;
  const Seq<std::size_t> fields = std::move(it->second);
  fields_.erase(it);
  settled_++;
  const KnownFacts known = visible_facts(true);
  for (const std::size_t field : fields)
    if (const std::optional<FactPath> &origin = values_[field].origin)
      deliver(values_[field].type.node, *origin, known);
  for (const std::size_t field : fields) {
    FactPath path{.value = field};
    narrow(values_[field].type.node, path, known);
  }
}

void Preparer::deliver(std::size_t column, const FactPath &origin,
                       const KnownFacts &known) {
  const std::optional<View> view = this->view(origin, known);
  if (!view)
    return;
  Seq<std::size_t> arrays;
  for (std::size_t i = 0; i < view->levels.size(); i++) {
    if (node(column).kind != Kind::Array)
      return;
    arrays.push_back(column);
    column = node(column).children.front();
  }
  // The field keeps its declared schema where a contradicting check names an
  // arm whose member has another type
  if (!same_shape(view->node, column))
    return;
  for (std::size_t i = 0; i < arrays.size(); i++)
    schema_.nodes[arrays[i]].optional = view->levels[i];
  show(column, view->node, view->declared);
  schema_.nodes[column].optional = view->optional;
  for (FactPath path : view->paths)
    narrow(column, path, known);
}

std::optional<View> Preparer::view(const FactPath &place,
                                   const KnownFacts &known) {
  const Value &root = values_[place.value];
  View view;
  if (root.origin) {
    // Each value on the way is a projection of the one before it, so there
    // are no more of them than the schema has levels
    std::optional<View> from = this->view(*root.origin, known);
    if (!from)
      return std::nullopt;
    view = std::move(*from);
  } else {
    view.node = root.type.node;
    view.declared = !root.field;
    view.optional = root.field && node(view.node).optional;
    for (const Layer layer : root.type.layers)
      if (layer == Layer::Array)
        view.levels.push_back(std::exchange(view.optional, false));
      else
        view.optional = true;
  }
  FactPath at{.value = place.value};
  // Whether the values so far, or one on the way to them, may be absent
  bool optional = view.levels.empty() ? view.optional : view.levels.front();
  bool absent = optional && !known.present(at);
  Seq<bool> projected;
  for (const FactStep &step : place.steps) {
    // An index needs the array, and reading ends without it
    if (step.kind == FactStepKind::Index)
      absent = false;
    const std::optional<bool> selected = select(view, step, at, known);
    if (!selected)
      return std::nullopt;
    optional = *selected;
    if (step.kind == FactStepKind::Open) {
      projected.push_back(std::exchange(absent, false));
      at.steps.push_back({.kind = FactStepKind::Each});
    } else {
      at.steps.push_back(step);
    }
    absent = absent || (optional && !known.present(at));
  }
  // The arrays inside the value
  for (std::size_t i = 0; i < view.levels.size(); i++) {
    projected.push_back(absent);
    at.steps.push_back({.kind = FactStepKind::Each});
    const bool inner =
        (i + 1 == view.levels.size()) ? view.optional : view.levels[i + 1];
    absent = inner && !known.present(at);
  }
  view.levels = std::move(projected);
  view.optional = absent;
  if (known.present(at))
    view.paths.push_back(std::move(at));
  return view;
}

std::optional<bool> Preparer::select(View &view, const FactStep &step,
                                     const FactPath &at,
                                     const KnownFacts &known) {
  const bool element =
      (step.kind == FactStepKind::Index) || (step.kind == FactStepKind::Open);
  if (!view.levels.empty()) {
    if (!element)
      return std::nullopt;
    view.levels.erase(view.levels.begin());
    return view.levels.empty() ? view.optional : view.levels.front();
  }
  const SchemaNode &from = node(view.node);
  switch (from.kind) {
  case Kind::Record:
    if ((step.kind != FactStepKind::Field) ||
        (step.field >= from.children.size()))
      return std::nullopt;
    return enter(view, from.children[step.field], step, known);
  case Kind::Array:
    if (!element)
      return std::nullopt;
    return enter(view, from.children.front(), {.kind = FactStepKind::Each},
                 known);
  case Kind::Matrix:
    // A row is an array of cells
    if (!element)
      return std::nullopt;
    view = {.levels = {false},
            .node = from.children.front(),
            .declared = view.declared};
    return false;
  case Kind::Variant:
    if (step.kind != FactStepKind::Member)
      return std::nullopt;
    return select_member(view, step, known.tag(at), known);
  default:
    return std::nullopt;
  }
}

bool Preparer::enter(View &view, std::size_t child, const FactStep &step,
                     const KnownFacts &known) const {
  view.paths = selected(view.paths, step, known);
  view.node = child;
  const SchemaNode &at = node(child);
  view.optional =
      (view.declared ? at.may_be_absent : at.optional) && view.paths.empty();
  return view.optional;
}

std::optional<bool> Preparer::select_member(View &view, const FactStep &step,
                                            std::optional<std::size_t> tag,
                                            const KnownFacts &known) {
  const std::size_t variant = view.node;
  const Seq<std::size_t> &arms = node(variant).children;
  const auto field_of = [&](std::size_t arm) -> std::optional<std::size_t> {
    const std::optional<std::size_t> field = find_name(arms[arm], step.name);
    return field ? std::optional(node(arms[arm]).children[*field])
                 : std::nullopt;
  };
  // The arm that the data show alone. A tag that contradicts it adds nothing.
  std::optional<std::size_t> arm =
      view.declared ? std::nullopt : node(variant).known_arm;
  if (!arm)
    arm = tag_at(view.paths, known);
  if (!arm)
    arm = tag;
  if (arm)
    if (const std::optional<std::size_t> child = field_of(*arm))
      return enter(view, *child, step, known);
  // Without a known arm, or where it lacks the member, the declared schema
  // holds unless every arm shows the same one
  Map<String, Member> &members = this->members(variant);
  const auto it = members.find(step.name);
  if (it == members.end())
    return std::nullopt;
  Member &member = it->second;
  const std::size_t first = node(arms[member.arms->front().first])
                                .children[member.arms->front().second];
  if (!arm && !view.declared) {
    const Member::Shown &shown =
        this->shown(member, variant, view.paths, step, known);
    if (shown.agree)
      enter(view, first, step, known);
    else
      view = {.node = first, .declared = true};
    view.optional = shown.lacking;
    return view.optional;
  }
  if (tag) {
    const std::optional<std::size_t> child = field_of(*tag);
    if (!child)
      return std::nullopt;
    view = {.node = *child,
            .optional = node(*child).may_be_absent,
            .declared = true};
    return view.optional;
  }
  // The first use of the member has checked its arms, unless it was of a copy
  // of this variant
  const bool required =
      (member.node != no_node)
          ? member.required
          : (member.arms->size() == arms.size()) &&
                std::ranges::none_of(*member.arms, [&](const auto &at) {
                  const auto &[having, field] = at;
                  return node(node(arms[having]).children[field]).may_be_absent;
                });
  view = {.node = first, .optional = !required, .declared = true};
  return view.optional;
}

const Member::Shown &Preparer::shown(Member &member, std::size_t variant,
                                     const Seq<FactPath> &paths,
                                     const FactStep &step,
                                     const KnownFacts &known) const {
  if (member.shown && (member.shown->paths == paths) &&
      (paths.empty() || (member.shown->settled == settled_)))
    return *member.shown;
  const Seq<std::size_t> &arms = node(variant).children;
  const Seq<FactPath> inner = selected(paths, step, known);
  Member::Shown &shown = member.shown.emplace(
      Member::Shown{.paths = paths,
                    .settled = settled_,
                    .lacking = member.arms->size() < arms.size()});
  std::optional<std::size_t> first;
  for (const auto &[arm, field] : *member.arms) {
    const std::size_t child = node(arms[arm]).children[field];
    shown.lacking = shown.lacking || (node(child).optional && inner.empty());
    if (!first)
      first = child;
    else
      shown.agree = shown.agree && same_shown(*first, child, inner, known);
  }
  return shown;
}

bool Preparer::same_shown(std::size_t a, std::size_t b,
                          const Seq<FactPath> &paths,
                          const KnownFacts &known) const {
  const SchemaNode &x = node(a);
  const SchemaNode &y = node(b);
  if ((x.kind != y.kind) || (x.places != y.places))
    return false;
  if (x.kind != Kind::Variant) {
    if ((x.names != y.names) || (x.children.size() != y.children.size()))
      return false;
    for (std::size_t i = 0; i < x.children.size(); i++) {
      const FactStep step =
          (x.kind == Kind::Record)
              ? FactStep{.kind = FactStepKind::Field, .field = i}
              : FactStep{.kind = FactStepKind::Each};
      if (!same_field(x.children[i], y.children[i], paths, step, known))
        return false;
    }
    return true;
  }
  // The arms that each shows, and the fields of those
  const std::optional<std::size_t> tag = tag_at(paths, known);
  const auto shown = [&](const SchemaNode &variant) {
    const std::optional<std::size_t> arm =
        variant.known_arm ? variant.known_arm : tag;
    return arm ? std::pair(*arm, std::size_t{1})
               : std::pair(std::size_t{0}, variant.children.size());
  };
  const auto [left, count] = shown(x);
  const auto [right, others] = shown(y);
  if (count != others)
    return false;
  for (std::size_t i = 0; i < count; i++) {
    const SchemaNode &p = node(x.children[left + i]);
    const SchemaNode &q = node(y.children[right + i]);
    if ((x.names[left + i] != y.names[right + i]) || (p.names != q.names))
      return false;
    for (std::size_t field = 0; field < p.names.size(); field++)
      if (!same_field(p.children[field], q.children[field], paths,
                      {.kind = FactStepKind::Member, .name = p.names[field]},
                      known))
        return false;
  }
  return true;
}

bool Preparer::same_field(std::size_t a, std::size_t b,
                          const Seq<FactPath> &paths, const FactStep &step,
                          const KnownFacts &known) const {
  const Seq<FactPath> inner = selected(paths, step, known);
  return (!inner.empty() || (node(a).optional == node(b).optional)) &&
         same_shown(a, b, inner, known);
}

bool Preparer::same_shape(std::size_t node, std::size_t column) const {
  const SchemaNode &x = this->node(node);
  const SchemaNode &y = this->node(column);
  return (x.kind == y.kind) && (x.names == y.names) &&
         std::ranges::equal(
             x.children, y.children,
             [this](std::size_t a, std::size_t b) { return same_shape(a, b); });
}

void Preparer::show(std::size_t column, std::size_t node, bool declared) {
  const SchemaNode &from = this->node(node);
  SchemaNode &to = schema_.nodes[column];
  to.optional = declared ? from.may_be_absent : from.optional;
  to.known_arm = declared ? std::nullopt : from.known_arm;
  if (to.kind == Kind::Variant)
    forget_shown(column);
  for (std::size_t i = 0; i < to.children.size(); i++)
    show(to.children[i], from.children[i], declared);
}

void Preparer::narrow(std::size_t node, FactPath &path,
                      const KnownFacts &known) {
  // A fact about a value inside comes with the presence of this one
  if (!known.present(path))
    return;
  SchemaNode &at = schema_.nodes[node];
  at.optional = false;
  const auto inside = [&](std::size_t child, FactStep step) {
    path.steps.push_back(std::move(step));
    narrow(child, path, known);
    path.steps.pop_back();
  };
  switch (at.kind) {
  case Kind::Record:
    for (std::size_t i = 0; i < at.children.size(); i++)
      inside(at.children[i], {.kind = FactStepKind::Field, .field = i});
    break;
  case Kind::Array:
    inside(at.children.front(), {.kind = FactStepKind::Each});
    break;
  case Kind::Variant: {
    forget_shown(node);
    // The first of two tags stays
    if (!at.known_arm)
      at.known_arm = known.tag(path);
    for (std::size_t arm = 0; arm < at.children.size(); arm++) {
      if (at.known_arm && (*at.known_arm != arm))
        continue;
      const SchemaNode &record = this->node(at.children[arm]);
      for (std::size_t i = 0; i < record.children.size(); i++)
        inside(record.children[i],
               {.kind = FactStepKind::Member, .name = record.names[i]});
    }
    break;
  }
  default:
    break;
  }
}

void Preparer::forget_shown(std::size_t variant) {
  if (const auto it = members_.find(variant); it != members_.end())
    for (auto &[name, member] : it->second)
      member.shown.reset();
}

} // namespace iris::detail
