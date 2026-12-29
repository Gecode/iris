#include "preparer.hpp"

#include <cstddef>
#include <utility>

namespace iris::detail {

// Conditional readers (spec/1.0/reading.md, conditional readers). Both
// readers are prepared and must give one schema. The else reader then
// writes the columns of the then reader, so the data has one tree whichever
// reader the condition selects.

/// Prepare `if c then R else R`. Both readers are prepared, each with the
/// tags that the condition establishes when it selects it, and must give
/// one schema; the else reader then writes the columns of the then reader.
Node<PlanReader> Preparer::conditional(const Reader &reader,
                                       LineContext context) {
  auto plan = make_filled<PlanReader>([&](PlanReader &made) {
    made.kind = PlanReaderKind::Conditional;
    made.range = reader.range;
    made.keyword = reader.keyword;
  });
  Typed typed = condition(*reader.condition);
  plan->condition = std::move(typed.expr);
  const std::size_t kept = assumptions();
  assume(assumed_facts(typed.facts, true));
  plan->element = this->reader(*reader.element, context);
  forget(kept);
  const std::size_t mark = schema_.nodes.size();
  assume(assumed_facts(typed.facts, false));
  plan->otherwise = this->reader(*reader.otherwise, context);
  forget(kept);
  share_columns(reader, *plan, mark);
  return plan;
}

/// Make the else reader of the conditional `plan`, whose nodes start at
/// `mark`, write the columns of its then reader
void Preparer::share_columns(const Reader &reader, PlanReader &plan,
                             std::size_t mark) {
  const std::size_t then = plan.element->column;
  const std::size_t otherwise = plan.otherwise->column;
  if (!same_schema(then, otherwise))
    fail(ErrorCode::SourceType,
         "the readers of a conditional give different schemas", reader.keyword);
  // Map each node of the else reader's tree to the node of the then
  // reader's tree in its place
  Seq<std::size_t> nodes(schema_.nodes.size() - mark, no_node);
  bool shown_differs = false;
  Seq<std::pair<std::size_t, std::size_t>> pending{{otherwise, then}};
  while (!pending.empty()) {
    const auto [from, to] = pending.back();
    pending.pop_back();
    nodes[from - mark] = to;
    kept_[to] = kept_[to] || kept_[from];
    // A word names a layout only when both readers give it one table
    const auto table = layout_columns_.find(to);
    const auto other = layout_columns_.find(from);
    if ((table != layout_columns_.end()) &&
        ((other == layout_columns_.end()) || (table->second != other->second)))
      layout_columns_.erase(table);
    shown_differs = shown_differs ||
                    (node(from).optional != node(to).optional) ||
                    (node(from).known_arm != node(to).known_arm);
    for (std::size_t i = 0; i < node(from).children.size(); i++)
      pending.emplace_back(node(from).children[i], node(to).children[i]);
  }
  // A node outside the tree, such as a discarded read, stays, under the
  // then reader's node
  for (std::size_t at = mark; at < schema_.nodes.size(); at++) {
    const std::size_t parent = node(at).parent;
    if ((nodes[at - mark] == no_node) && (parent != no_node) &&
        (parent >= mark) && (nodes[parent - mark] != no_node))
      schema_.nodes[at].parent = nodes[parent - mark];
  }
  // The data show a value as present only when both readers do
  if (shown_differs) {
    Seq<std::size_t> reset{then};
    while (!reset.empty()) {
      const std::size_t at = reset.back();
      reset.pop_back();
      schema_.nodes[at].optional = node(at).may_be_absent;
      schema_.nodes[at].known_arm.reset();
      reset.insert(reset.end(), node(at).children.begin(),
                   node(at).children.end());
    }
  }
  remap(*plan.otherwise, nodes, mark);
  plan.column = then;
}

void Preparer::remap(PlanReader &plan, const Seq<std::size_t> &nodes,
                     std::size_t mark) const {
  if ((plan.column != no_node) && (plan.column >= mark) &&
      (nodes[plan.column - mark] != no_node))
    plan.column = nodes[plan.column - mark];
  for (Node<PlanReader> *reader :
       {&plan.element, &plan.count_reader, &plan.otherwise})
    if (*reader)
      remap(**reader, nodes, mark);
  for (Node<PlanStmt> &stmt : plan.body)
    remap(*stmt, nodes, mark);
  for (PlanPatternPart &part : plan.parts)
    if (part.reader)
      remap(*part.reader, nodes, mark);
  for (PlanBranch &branch : plan.branches) {
    if ((branch.column != no_node) && (branch.column >= mark) &&
        (nodes[branch.column - mark] != no_node))
      branch.column = nodes[branch.column - mark];
    for (PlanPatternPart &part : branch.parts)
      if (part.reader)
        remap(*part.reader, nodes, mark);
    for (Node<PlanStmt> &stmt : branch.body)
      remap(*stmt, nodes, mark);
  }
}

void Preparer::remap(PlanStmt &plan, const Seq<std::size_t> &nodes,
                     std::size_t mark) const {
  const auto moved = [&](std::size_t &column) {
    if ((column != no_node) && (column >= mark) &&
        (nodes[column - mark] != no_node))
      column = nodes[column - mark];
  };
  moved(plan.column);
  if (plan.reader)
    remap(*plan.reader, nodes, mark);
  for (Node<PlanStmt> &stmt : plan.body)
    remap(*stmt, nodes, mark);
  if (plan.sections) {
    for (PlanArm &arm : plan.sections->arms) {
      moved(arm.column);
      if (arm.reader)
        remap(*arm.reader, nodes, mark);
    }
    if (plan.sections->terminator)
      remap(*plan.sections->terminator, nodes, mark);
  }
}

} // namespace iris::detail
