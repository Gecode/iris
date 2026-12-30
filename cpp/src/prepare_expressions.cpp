#include "preparer.hpp"

#include <algorithm>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <iterator>
#include <limits>
#include <memory>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <variant>

namespace iris::detail {

namespace {

/// The message of a `flatten` of another value
constexpr const char *flatten_needs =
    "flatten needs a matrix, or an array of optional values or of arrays";

/// Return `type` without its outer optional layer: the type of the value
/// that a use demands
Type demanded(Type type) {
  if (!type.layers.empty() && (type.layers.front() == Layer::Optional))
    type.layers.erase(type.layers.begin());
  return type;
}

/// Append `layer` to `layers`; an optional optional value is one optional
/// value
void add_layer(Seq<Layer> &layers, Layer layer) {
  if ((layer != Layer::Optional) || layers.empty() ||
      (layers.back() != Layer::Optional))
    layers.push_back(layer);
}

/// Return the literal that `expr` is, if it is an int, bigint, string or
/// boolean literal, also an int or bigint after any unary minus
std::optional<FactLiteral> literal_of(const PlanExpr &expr) {
  const PlanExpr *literal = &expr;
  std::size_t negations = 0;
  for (; literal->kind == PlanExprKind::Negate; literal = literal->left.get())
    negations++;
  const bool negative = negations % 2 == 1;
  switch (literal->kind) {
  case PlanExprKind::Int:
    // Negating the least int fails
    if ((negations > 0) &&
        (literal->value == std::numeric_limits<std::int64_t>::min()))
      return std::nullopt;
    return FactLiteral{.operand = Operand::Int,
                       .integer = negative ? -literal->value : literal->value};
  case PlanExprKind::BigInt:
    return FactLiteral{.operand = Operand::BigInt,
                       .text = negative ? negate_bigint(literal->text)
                                        : String(literal->text)};
  case PlanExprKind::String:
    return FactLiteral{.operand = Operand::String,
                       .text = String(literal->text)};
  case PlanExprKind::Bool:
    return FactLiteral{.operand = Operand::Bool, .truth = literal->truth};
  default:
    return std::nullopt;
  }
}

/// Return the path that `typed` names directly, or that of the size of one
const std::optional<FactPath> &measured(const Typed &typed) {
  return typed.measured ? typed.measured : typed.direct;
}

/// Return the fact that the integer or size at `path` has the bound `value`
/// on the side `kind`
FactPath bounded(const FactPath &path, FactStepKind kind, String value) {
  return path.with(
      {.kind = kind,
       .literal = {.operand = Operand::BigInt, .text = std::move(value)}});
}

/// Return the facts of the comparison `left comparison right`, which
/// demands its operands, and how facts decide it. A comparison of a direct
/// path, or of the size of one, with a literal tells the value or its bounds
/// on each outcome.
std::pair<Facts, std::optional<Decision>>
compared(Comparison comparison, const Typed &left, const Typed &right) {
  Facts facts;
  for (const Typed *operand : {&left, &right})
    if (operand->direct)
      std::ranges::move(presence(*operand->direct),
                        std::back_inserter(facts.when_true));
  facts.when_false = facts.when_true;
  // The path and the literal it is compared with, in either order
  std::optional<FactLiteral> literal = literal_of(*right.expr);
  const std::optional<FactLiteral> other = literal_of(*left.expr);
  if (literal.has_value() == other.has_value())
    return {std::move(facts), std::nullopt};
  const bool flipped = !literal;
  const std::optional<FactPath> &path = measured(flipped ? right : left);
  if (!path)
    return {std::move(facts), std::nullopt};
  if (flipped)
    literal = other;
  const std::optional<String> value = integer_of(*literal);

  if ((comparison == Comparison::Equal) ||
      (comparison == Comparison::NotEqual)) {
    if (value) {
      facts.when_true.push_back(bounded(*path, FactStepKind::AtLeast, *value));
      facts.when_true.push_back(bounded(*path, FactStepKind::AtMost, *value));
    }
    facts.when_true.push_back(
        path->with({.kind = FactStepKind::Equal, .literal = *literal}));
    facts.when_false.push_back(
        path->with({.kind = FactStepKind::Unequal, .literal = *literal}));
    const bool equal = comparison == Comparison::Equal;
    return {equal ? std::move(facts) : negated(std::move(facts)),
            Decision{.kind = DecisionKind::Equal,
                     .truth = equal,
                     .path = *path,
                     .literal = *literal}};
  }

  if (!value)
    return {std::move(facts), std::nullopt};
  // Every order comparison says that the value is at least some integer, or
  // that it is less. `n > 3` and `n <= 3` speak of 4, and `3 > n` and
  // `3 <= n` of 3.
  const bool greater = (comparison == Comparison::Greater) ||
                       (comparison == Comparison::GreaterEqual);
  const bool holds = greater != flipped;
  const bool strict =
      (comparison == Comparison::Greater) || (comparison == Comparison::Less);
  const String least = (strict == holds) ? add_bigint(*value, "1") : *value;
  facts.when_true.push_back(bounded(*path, FactStepKind::AtLeast, least));
  facts.when_false.push_back(
      bounded(*path, FactStepKind::AtMost, subtract_bigint(least, "1")));
  return {holds ? std::move(facts) : negated(std::move(facts)),
          Decision{.kind = DecisionKind::AtLeast,
                   .truth = holds,
                   .path = *path,
                   .literal = {.operand = Operand::BigInt, .text = least}}};
}

} // namespace

/*
 * Types
 */

Type Preparer::node_type(std::size_t node) const {
  Type type{.node = node};
  if (this->node(node).may_be_absent)
    type.layers.push_back(Layer::Optional);
  return type;
}

bool Preparer::is_kind(const Type &type, Kind kind) const {
  const Type value = demanded(type);
  return !value.boolean && !value.string && !value.floating && !value.bigint &&
         value.layers.empty() && (value.node != no_node) &&
         (node(value.node).kind == kind);
}

bool Preparer::is_integer(const Type &type) const {
  const Type value = demanded(type);
  return !value.boolean && !value.string && !value.floating && !value.bigint &&
         value.layers.empty() &&
         ((value.node == no_node) || (node(value.node).kind == Kind::Int));
}

bool Preparer::is_float(const Type &type) const {
  return type.floating || is_kind(type, Kind::Float);
}

bool Preparer::is_bigint(const Type &type) const {
  return type.bigint || is_kind(type, Kind::BigInt);
}

bool Preparer::is_boolean(const Type &type) const {
  return type.boolean || is_kind(type, Kind::Bool);
}

bool Preparer::is_string(const Type &type) const {
  return type.string || is_kind(type, Kind::String);
}

std::optional<Operand> Preparer::operand_of(const Type &type) const {
  if (is_boolean(type))
    return Operand::Bool;
  if (is_integer(type))
    return Operand::Int;
  if (is_bigint(type))
    return Operand::BigInt;
  if (is_float(type))
    return Operand::Float;
  if (is_string(type))
    return Operand::String;
  return std::nullopt;
}

std::optional<Type> Preparer::element_type(const Type &type) const {
  Type value = demanded(type);
  if (value.boolean || value.string || value.floating || value.bigint ||
      (value.node == no_node))
    return std::nullopt;
  if (!value.layers.empty()) {
    value.layers.erase(value.layers.begin());
    return value;
  }
  if (node(value.node).kind != Kind::Array)
    return std::nullopt;
  return node_type(node(value.node).children.front());
}

std::optional<Type> Preparer::rows_or_elements(const Type &type) const {
  if (is_kind(type, Kind::Matrix))
    return Type{.layers = {Layer::Array},
                .node = node(demanded(type).node).children.front()};
  return element_type(type);
}

Node<PlanExpr> Preparer::integer(const Expr &expr, Bytes range,
                                 std::string_view needs) {
  Typed typed = expression(expr);
  if (!is_integer(typed.type))
    fail(ErrorCode::SourceType, needs, range);
  return std::move(typed.expr);
}

const Decision *Preparer::decided(Decision decision) {
  return &decisions_.emplace_back(std::move(decision));
}

Typed Preparer::condition(const Expr &expr) {
  Typed typed = expression(expr);
  if (!is_boolean(typed.type))
    fail(ErrorCode::SourceType, "a condition must be a boolean", expr.range);
  return typed;
}

void Preparer::assume(const Facts &facts, bool holds) {
  const Seq<FactPath> &paths = holds ? facts.when_true : facts.when_false;
  if (paths.empty())
    return;
  // Both see the facts that this adds
  const KnownFacts always = visible_facts(false);
  const KnownFacts accepted = visible_facts(true);
  Scope &scope = scopes_.back();
  for (const FactPath &fact : paths) {
    if (!contradicts(always, fact))
      scope.always.add(fact);
    if (!contradicts(accepted, fact))
      scope.accepted.add(fact);
  }
}

void Preparer::establish(const Facts &facts, const Target &target) {
  FactList guaranteed;
  const KnownFacts visible = visible_facts(true);
  KnownFacts known = visible;
  known.add(guaranteed, std::numeric_limits<std::size_t>::max());
  for (const FactPath &fact : facts.when_true)
    if (!contradicts(known, fact))
      guaranteed.add(fact);
  for (const FactPath &fact : guaranteed.facts())
    narrow(fact, target);
  require_guaranteed(guaranteed, visible, known, target);
  // Outside an instance both lists hold the same facts
  Scope &scope = scopes_.back();
  for (const FactPath &fact : guaranteed.facts()) {
    if (!in_instance_)
      scope.always.add(fact);
    scope.accepted.add(fact);
  }
}

KnownFacts Preparer::visible_facts(bool accepted) const {
  KnownFacts known;
  for (const Scope &scope : scopes_)
    if (accepted)
      known.add(scope.accepted, scope.visible_accepted);
    else
      known.add(scope.always, scope.visible_always);
  return known;
}

std::optional<std::size_t> Preparer::known_tag(const FactPath &path,
                                               bool accepted) const {
  const FactPath key = path.with({.kind = FactStepKind::Tag});
  for (const Scope &scope : scopes_) {
    const FactList &facts = accepted ? scope.accepted : scope.always;
    const std::size_t visible =
        accepted ? scope.visible_accepted : scope.visible_always;
    if (const auto at = facts.find(key, visible))
      return facts.facts()[*at].steps.back().field;
  }
  return std::nullopt;
}

void Preparer::narrow(const FactPath &fact, const Target &target) {
  // A fact about a value tells nothing of presence. The presence of a compared
  // scalar is a fact of its own.
  if (fact.tells_value())
    return;
  const auto [record, field] = owners_[fact.value];
  if ((record == target.record) &&
      narrowed_.emplace(record, field, fact.steps).second)
    require_present(node(record).children[field], fact.steps);
  const std::optional<std::size_t> element = fact.first_element();
  if (!element)
    return;
  const std::span<const FactStep> steps = fact.steps;
  for (std::size_t kept = *element; kept <= steps.size(); kept++) {
    const auto it = copies_.find({target.record, fact.prefix(kept)});
    if (it == copies_.end())
      continue;
    const Seq<std::size_t> &nodes = it->second;
    std::size_t &copied = copied_[{target.record, fact, kept}];
    for (; copied < nodes.size(); copied++)
      require_present(nodes[copied], steps.subspan(kept));
  }
}

void Preparer::require_present(std::size_t node,
                               std::span<const FactStep> steps) {
  SchemaNode &at = schema_.nodes[node];
  at.optional = false;
  if (steps.empty())
    return;
  const FactStep &step = steps.front();
  const std::span<const FactStep> rest = steps.subspan(1);
  switch (step.kind) {
  case FactStepKind::Field:
    if (at.kind == Kind::Record)
      require_present(at.children[step.field], rest);
    break;
  case FactStepKind::Each:
    if (at.kind == Kind::Array)
      require_present(at.children.front(), rest);
    break;
  case FactStepKind::Member: {
    if (at.kind != Kind::Variant)
      break;
    // The field of each arm that has it; the schema does not grow here
    const Map<String, Member> &members = this->members(node);
    if (const auto it = members.find(step.name); it != members.end())
      for (const auto &[arm, field] : *it->second.arms)
        require_present(this->node(at.children[arm]).children[field], rest);
    break;
  }
  case FactStepKind::Tag:
    // The first of two tags stays
    if ((at.kind == Kind::Variant) && !at.known_arm)
      at.known_arm = step.field;
    break;
  case FactStepKind::Index:
    // The schema of the array is that of all its elements
  case FactStepKind::Equal:
  case FactStepKind::Unequal:
  case FactStepKind::Size:
  case FactStepKind::AtLeast:
  case FactStepKind::AtMost:
    // No other fact narrows a schema
    break;
  }
}

void Preparer::require(Requirement requirement) {
  const Deciding found = deciding(requirement.condition);
  for (const FactPath &key : found.keys)
    decided_by_[{requirement.record, key}].push_back(requirements_.size());
  for (const auto &[path, value] : found.compared)
    compared_[{requirement.record, path}][value].push_back(
        requirements_.size());
  requirements_.push_back(requirement);
}

void Preparer::require_decided(std::size_t first, const Target &target) {
  if (first == requirements_.size())
    return;
  // These see the facts that this adds
  const KnownFacts known = visible_facts(true);
  Decider decider(known);
  Scope &scope = scopes_.back();
  for (; first < requirements_.size(); first++) {
    if (requirements_[first].record != target.record)
      continue;
    const std::optional<FactPath> present = require_if_decided(first, decider);
    if (!present)
      continue;
    if (!in_instance_)
      scope.always.add(*present);
    scope.accepted.add(*present);
  }
}

void Preparer::require_guaranteed(FactList &guaranteed,
                                  const KnownFacts &visible,
                                  const KnownFacts &known,
                                  const Target &target) {
  if (requirements_.empty())
    return;
  Decider decider(known);
  for (std::size_t at = 0; at < guaranteed.size(); at++)
    for (const std::size_t requirement :
         decided_by(guaranteed.facts()[at], visible, target.record))
      if (std::optional<FactPath> present =
              require_if_decided(requirement, decider))
        guaranteed.add(std::move(*present));
}

Seq<std::size_t> Preparer::decided_by(const FactPath &fact,
                                      const KnownFacts &visible,
                                      std::size_t record) const {
  const FactPath key = fact.key();
  if (fact.is_bound()) {
    const Set<std::size_t> found =
        newly_compared(fact, visible.bound(key), record);
    return {found.begin(), found.end()};
  }
  const auto it = decided_by_.find({record, key});
  // An earlier fact of the same path decides already
  if ((it == decided_by_.end()) || visible.find(key))
    return {};
  return it->second;
}

Set<std::size_t> Preparer::newly_compared(const FactPath &fact,
                                          const FactPath *known,
                                          std::size_t record) const {
  Set<std::size_t> found;
  if ((known != nullptr) && !fact.tighter(*known))
    return found;
  FactPath path = fact;
  path.steps.pop_back();
  const auto it = compared_.find({record, std::move(path)});
  if (it == compared_.end())
    return found;
  const auto &values = it->second;
  const String &bound = fact.steps.back().literal.text;
  const String *before =
      (known != nullptr) ? &known->steps.back().literal.text : nullptr;
  const bool lower = fact.steps.back().kind == FactStepKind::AtLeast;
  const String *least = lower ? before : &bound;
  const String *greatest = lower ? &bound : before;
  const auto end =
      (greatest != nullptr) ? values.upper_bound(*greatest) : values.end();
  for (auto at = (least != nullptr) ? values.lower_bound(*least)
                                    : values.begin();
       at != end; ++at)
    found.insert(at->second.begin(), at->second.end());
  return found;
}

std::optional<FactPath> Preparer::require_if_decided(std::size_t index,
                                                     Decider &decider) {
  const Requirement &requirement = requirements_[index];
  if (!node(requirement.node).optional ||
      (decider.decide(requirement.condition) != true))
    return std::nullopt;
  require_present(requirement.node, {});
  decider.reopen();
  return FactPath{.value = requirement.value};
}

/*
 * Expressions
 */

// `expression`, `unary`, `binary`, `call`, `quantifier` and `path` call one
// another once per level of an expression, so their frames hold no more
// than the operands. Other functions, which do not recurse, do the rest.

Typed Preparer::expression(const Expr &expr) {
  // The parser counts the levels inside the expression, and `depth_` those
  // around it with named readers expanded
  bound_nesting(depth_, expr.height);
  size_++;
  switch (expr.kind) {
  case ExprKind::Path:
    return path(expr);
  case ExprKind::Negate:
  case ExprKind::Not:
  case ExprKind::TagTest:
    return unary(expr);
  case ExprKind::Arithmetic:
  case ExprKind::Compare:
  case ExprKind::Logical:
    return binary(expr);
  case ExprKind::Call:
    return call(expr);
  default:
    return literal(expr);
  }
}

Typed Preparer::literal(const Expr &expr) {
  auto plan = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.range = expr.range;
    made.op = expr.op;
  });
  switch (expr.kind) {
  case ExprKind::BigInt:
    plan->kind = PlanExprKind::BigInt;
    plan->text = expr.text;
    return {.expr = std::move(plan), .type = {.bigint = true}};
  case ExprKind::Float:
    plan->kind = PlanExprKind::Float;
    plan->number = expr.number;
    return {.expr = std::move(plan), .type = {.floating = true}};
  case ExprKind::String:
    plan->kind = PlanExprKind::String;
    plan->text = expr.text;
    return {.expr = std::move(plan), .type = {.string = true}};
  case ExprKind::Bool:
    plan->kind = PlanExprKind::Bool;
    plan->truth = expr.truth;
    return {.expr = std::move(plan),
            .type = {.boolean = true},
            .decision = decided(
                Decision{.kind = DecisionKind::Constant, .truth = expr.truth})};
  default:
    plan->kind = PlanExprKind::Int;
    plan->value = expr.value;
    return {.expr = std::move(plan)};
  }
}

Typed Preparer::unary(const Expr &expr) {
  Typed operand = expression(*expr.left);
  if (expr.kind == ExprKind::Negate)
    return negation(expr, operand);
  if (expr.kind == ExprKind::Not)
    return complement(expr, operand);
  return tag_test(expr, operand);
}

Typed Preparer::binary(const Expr &expr) {
  Typed left = expression(*expr.left);
  // The right operand of `a && b` is evaluated only where a holds, and of
  // `a || b` only where it fails, so it sees the tags that establishes
  const Assumptions kept = assumptions();
  if (expr.kind == ExprKind::Logical)
    assume(left.facts, expr.logical == Logical::And);
  Typed right = expression(*expr.right);
  forget(kept);
  if (expr.kind == ExprKind::Arithmetic)
    return arithmetic(expr, left, right);
  if (expr.kind == ExprKind::Compare)
    return comparison(expr, left, right);
  return logical(expr, left, right);
}

/// Prepare `!e` on a boolean
Typed Preparer::complement(const Expr &expr, Typed &operand) {
  if (!is_boolean(operand.type))
    fail(ErrorCode::SourceType, "`!` needs a boolean", expr.left->range);
  auto plan = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.kind = PlanExprKind::Not;
    made.range = expr.range;
    made.op = expr.op;
  });
  plan->left = std::move(operand.expr);
  const Decision *decision = nullptr;
  if (operand.decision != nullptr)
    decision =
        decided(Decision{.kind = DecisionKind::Not, .left = operand.decision});
  return {.expr = std::move(plan),
          .type = {.boolean = true},
          .facts = negated(std::move(operand.facts)),
          .decision = decision};
}

/// Prepare `-e` on an int, a bigint or a float
Typed Preparer::negation(const Expr &expr, Typed &operand) const {
  auto plan = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.kind = PlanExprKind::Negate;
    made.range = expr.range;
    made.op = expr.op;
  });
  const std::optional<Operand> type = operand_of(operand.type);
  if ((type != Operand::Int) && (type != Operand::BigInt) &&
      (type != Operand::Float))
    fail(ErrorCode::SourceType, "`-` needs an int, a bigint or a float",
         expr.left->range);
  plan->operand = *type;
  plan->left = std::move(operand.expr);
  return {.expr = std::move(plan),
          .type = {.floating = type == Operand::Float,
                   .bigint = type == Operand::BigInt}};
}

/// Prepare an arithmetic operation on two ints or two floats, or the sum
/// or difference of two bigints; the remainder takes ints only
Typed Preparer::arithmetic(const Expr &expr, Typed &left, Typed &right) const {
  auto plan = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.kind = PlanExprKind::Arithmetic;
    made.range = expr.range;
    made.arithmetic = expr.arithmetic;
    made.op = expr.op;
  });
  const std::optional<Operand> operand = operand_of(left.type);
  const bool floating = operand == Operand::Float;
  const bool bigint = operand == Operand::BigInt;
  const bool additive = (expr.arithmetic == Arithmetic::Add) ||
                        (expr.arithmetic == Arithmetic::Subtract);
  const bool numeric =
      (operand == Operand::Int) ||
      (floating && (expr.arithmetic != Arithmetic::Remainder)) ||
      (bigint && additive);
  if (!numeric || (operand_of(right.type) != operand))
    fail(ErrorCode::SourceType,
         (floating && (expr.arithmetic == Arithmetic::Remainder))
             ? "the remainder needs two ints"
         : bigint ? "bigints take only `+` and `-` with another bigint"
                  : "arithmetic needs two ints or two floats",
         expr.op);
  plan->operand = *operand;
  plan->left = std::move(left.expr);
  plan->right = std::move(right.expr);
  return {.expr = std::move(plan),
          .type = {.floating = floating, .bigint = bigint}};
}

/// Prepare a comparison. Booleans have equality, and the other scalars an
/// order too.
Typed Preparer::comparison(const Expr &expr, Typed &left, Typed &right) {
  const std::optional<Operand> operand = operand_of(left.type);
  const bool equality = (expr.comparison == Comparison::Equal) ||
                        (expr.comparison == Comparison::NotEqual);
  if (!operand || (operand_of(right.type) != operand) ||
      ((*operand == Operand::Bool) && !equality))
    fail(ErrorCode::SourceType, "a comparison needs two scalars of one type",
         expr.op);
  auto plan = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.kind = PlanExprKind::Compare;
    made.range = expr.range;
    made.comparison = expr.comparison;
    made.operand = *operand;
    made.op = expr.op;
  });
  auto [facts, equality_test] = compared(expr.comparison, left, right);
  const Decision *decision =
      equality_test ? decided(std::move(*equality_test)) : nullptr;
  plan->left = std::move(left.expr);
  plan->right = std::move(right.expr);
  return {.expr = std::move(plan),
          .type = {.boolean = true},
          .facts = std::move(facts),
          .decision = decision};
}

Typed Preparer::logical(const Expr &expr, Typed &left, Typed &right) {
  if (!is_boolean(left.type) || !is_boolean(right.type))
    fail(ErrorCode::SourceType, "a logical operator needs two booleans",
         expr.op);
  auto plan = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.kind = PlanExprKind::Logical;
    made.range = expr.range;
    made.logical = expr.logical;
    made.op = expr.op;
  });
  const bool both = expr.logical == Logical::And;
  const Decision *decision =
      decided(Decision{.kind = both ? DecisionKind::And : DecisionKind::Or,
                       .left = left.decision,
                       .right = right.decision});
  plan->left = std::move(left.expr);
  plan->right = std::move(right.expr);
  return {.expr = std::move(plan),
          .type = {.boolean = true},
          .facts = both ? conjunction(left.facts, right.facts)
                        : disjunction(left.facts, right.facts),
          .decision = decision};
}

/// Prepare a call: a function of an array or string, `present`, `flatten`
/// or a quantifier
Typed Preparer::call(const Expr &expr) {
  if (expr.rejected)
    throw Error(*deferred_);
  // The parser gives every quantifier its binder
  if (expr.binder)
    return quantifier(expr, *expr.binder);
  Typed arg = expression(*expr.left);
  switch (expr.function) {
  case Function::Present:
    return present(expr, arg);
  case Function::Flatten:
    return flatten(expr, arg);
  case Function::Floor:
  case Function::Ceil:
  case Function::Round:
    return rounding(expr, arg);
  default:
    return aggregate(expr, arg);
  }
}

Typed Preparer::present(const Expr &expr, Typed &arg) {
  auto plan = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.kind = PlanExprKind::Present;
    made.range = expr.range;
    made.op = expr.op;
  });
  plan->left = std::move(arg.expr);
  Typed typed{.expr = std::move(plan), .type = {.boolean = true}};
  if (arg.direct) {
    typed.decision =
        decided(Decision{.kind = DecisionKind::Present, .path = *arg.direct});
    typed.facts.when_true = presence(*arg.direct);
  }
  return typed;
}

/// Prepare `floor`, `ceil` or `round` of a float, an int
Typed Preparer::rounding(const Expr &expr, Typed &arg) const {
  if (!is_float(arg.type))
    fail(ErrorCode::SourceType, "rounding needs a float", expr.left->range);
  auto plan = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.kind = PlanExprKind::Round;
    made.range = expr.range;
    made.function = expr.function;
    made.op = expr.op;
  });
  plan->left = std::move(arg.expr);
  return {.expr = std::move(plan)};
}

/// Prepare `size`, `sum`, `min`, `max` or `distinct`. Each but `size` of a
/// string takes the elements of one array level.
Typed Preparer::aggregate(const Expr &expr, Typed &arg) const {
  std::optional<FactPath> measured;
  if ((expr.function == Function::Size) && arg.direct) {
    measured = std::move(arg.direct);
    measured->steps.push_back({.kind = FactStepKind::Size});
  }
  auto plan = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.kind = PlanExprKind::Aggregate;
    made.range = expr.range;
    made.function = expr.function;
    made.op = expr.op;
  });
  if ((expr.function == Function::Size) && is_string(arg.type)) {
    plan->kind = PlanExprKind::Length;
    plan->left = std::move(arg.expr);
    return {.expr = std::move(plan), .measured = std::move(measured)};
  }
  // A matrix is its rows: `size` counts them
  if ((expr.function == Function::Size) && is_kind(arg.type, Kind::Matrix)) {
    plan->left = std::move(arg.expr);
    return {.expr = std::move(plan), .measured = std::move(measured)};
  }
  const std::optional<Type> element = element_type(arg.type);
  if (!element)
    fail(ErrorCode::SourceType, "the function needs an array", expr.op);
  // A sum takes numbers, `min` and `max` scalars of an order, and
  // `distinct` any scalars
  const std::optional<Operand> operand = operand_of(*element);
  if (expr.function != Function::Size) {
    const bool numeric = (operand == Operand::Int) ||
                         (operand == Operand::BigInt) ||
                         (operand == Operand::Float);
    const bool ordered = numeric || (operand == Operand::String);
    const bool takes = (expr.function == Function::Sum) ? numeric
                       : (expr.function == Function::Distinct)
                           ? operand.has_value()
                           : ordered;
    if (!takes)
      fail(ErrorCode::SourceType,
           (expr.function == Function::Sum)
               ? "the function needs an array of numbers"
               : "the function needs an array of scalars",
           expr.op);
    plan->operand = *operand;
  }
  plan->left = std::move(arg.expr);
  switch (expr.function) {
  case Function::Min:
  case Function::Max:
    // The value is the first least or greatest element
    return {.expr = std::move(plan), .type = demanded(*element)};
  case Function::Distinct:
    return {.expr = std::move(plan), .type = {.boolean = true}};
  case Function::Sum:
    // A sum is computed, so a decimal sum has no places
    return {.expr = std::move(plan),
            .type = {.floating = operand == Operand::Float,
                     .bigint = operand == Operand::BigInt}};
  default:
    return {.expr = std::move(plan), .measured = std::move(measured)};
  }
}

/// Prepare `flatten(a)`, which removes one layer from the elements of `a`:
/// the absent ones of optional values, or the inner arrays. A matrix is
/// its rows, so its flattening is its cells in row order.
Typed Preparer::flatten(const Expr &expr, Typed &arg) const {
  const std::optional<Type> element = rows_or_elements(arg.type);
  if (!element)
    fail(ErrorCode::SourceType, flatten_needs, expr.op);
  auto plan = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.kind = PlanExprKind::Flatten;
    made.range = expr.range;
    made.op = expr.op;
  });
  Type type;
  if (!element->layers.empty() &&
      (element->layers.front() == Layer::Optional)) {
    plan->layer = Layer::Optional;
    type = demanded(*element);
  } else if (std::optional<Type> inner = element_type(*element)) {
    plan->layer = Layer::Array;
    type = std::move(*inner);
  } else {
    fail(ErrorCode::SourceType, flatten_needs, expr.op);
  }
  type.layers.insert(type.layers.begin(), Layer::Array);
  plan->left = std::move(arg.expr);
  return {.expr = std::move(plan), .type = std::move(type)};
}

/// Prepare `all(x in a [where p]: q)` or the same with `any`, or the sum
/// `sum(x in a [where p]: e)` of a number, which binds `binder` x to each
/// element of a in a scope of its own, or to each row of a matrix a as an
/// array of its cells. The condition or term sees the tags that the filter
/// establishes.
Typed Preparer::quantifier(const Expr &expr, const Name &binder) {
  bindable(binder);
  Typed source = expression(*expr.left);
  bind_elements(expr, binder, source.type);
  Node<PlanExpr> filter;
  if (expr.filter)
    filter = this->filter(*expr.filter);
  Typed body = expression(*expr.right);
  Typed typed = quantified(expr, source, body);
  typed.expr->filter = std::move(filter);
  pop_scope();
  return typed;
}

/// Bind `binder` to an element of the type `source`, or to a row of a
/// matrix, in a new scope
void Preparer::bind_elements(const Expr &expr, const Name &binder,
                             const Type &source) {
  std::optional<Type> element = rows_or_elements(source);
  if (!element)
    fail(ErrorCode::SourceType, "a quantifier needs an array", expr.op);
  push_scope();
  bind_value(binder.text, std::move(*element));
}

/// Prepare the filter `expr` of a quantifier, and assume its facts
Node<PlanExpr> Preparer::filter(const Expr &expr) {
  Typed typed = condition(expr);
  assume(typed.facts, true);
  return std::move(typed.expr);
}

/// Return the quantifier or sum `expr` of `body` over `source`, whose
/// scope is the innermost
Typed Preparer::quantified(const Expr &expr, Typed &source, Typed &body) const {
  // The function name requires the schema of the body
  const bool summation = expr.function == Function::Sum;
  if (!summation && !is_boolean(body.type))
    fail(ErrorCode::SourceType, "a quantifier needs a boolean body", expr.op);
  auto plan = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.kind = PlanExprKind::Quantifier;
    made.range = expr.range;
    made.level = level();
    made.function = expr.function;
    made.op = expr.op;
  });
  Type type{.boolean = true};
  if (summation) {
    const std::optional<Operand> operand = operand_of(body.type);
    if ((operand != Operand::Int) && (operand != Operand::BigInt) &&
        (operand != Operand::Float))
      fail(ErrorCode::SourceType, "a sum needs a number", expr.op);
    plan->operand = *operand;
    type = {.floating = operand == Operand::Float,
            .bigint = operand == Operand::BigInt};
  }
  Facts facts;
  if ((expr.function == Function::All) && !expr.filter && source.direct)
    facts =
        lifted(*source.direct, body.facts, scopes_.back().entries.back().value);
  plan->left = std::move(source.expr);
  plan->right = std::move(body.expr);
  return {.expr = std::move(plan),
          .type = std::move(type),
          .facts = std::move(facts)};
}

/// Prepare `v is tag`, which demands the variant v
Typed Preparer::tag_test(const Expr &expr, Typed &operand) {
  if (!is_kind(operand.type, Kind::Variant))
    fail(ErrorCode::SourceType, "a tag test needs a variant", expr.left->range);
  const std::size_t variant = demanded(operand.type).node;
  const std::optional<std::size_t> tag = find_name(variant, expr.head.text);
  if (!tag)
    fail(ErrorCode::SourceName, "the variant has no arm with this tag",
         expr.head.range);
  const std::size_t arm = *tag;
  auto plan = make_filled<PlanExpr>([&](PlanExpr &made) {
    made.kind = PlanExprKind::TagTest;
    made.range = expr.range;
    made.arm = arm;
    made.op = expr.op;
  });
  plan->left = std::move(operand.expr);
  Typed typed{.expr = std::move(plan), .type = {.boolean = true}};
  if (operand.direct) {
    typed.decision = decided(Decision{
        .kind = DecisionKind::Tag, .path = *operand.direct, .arm = arm});
    typed.facts.when_false = presence(*operand.direct);
    typed.facts.when_true = typed.facts.when_false;
    typed.facts.when_true.push_back(
        operand.direct->with({.kind = FactStepKind::Tag, .field = arm}));
  }
  return typed;
}

Typed Preparer::path(const Expr &expr) {
  std::size_t level = 0;
  const Entry *entry = lookup(expr.head.text, level);
  if (entry == nullptr)
    return qualified(expr);
  Typed typed = start(expr, *entry, level);
  std::size_t end = expr.head.range.end;
  for (const PathStep &step : expr.steps) {
    if (step.subscript) {
      select_element(typed, step);
      Node<PlanExpr> subscript = integer(*step.subscript, step.range);
      index_direct(typed, *subscript);
      add_subscript(*typed.expr, step, end, std::move(subscript));
    } else {
      select_field(typed, step);
    }
    end = step.range.end;
  }
  return typed;
}

/// Prepare the first name of the path `expr`, bound to `entry` of the
/// scope level `level`
Typed Preparer::start(const Expr &expr, const Entry &entry, std::size_t level) {
  if (entry.definition)
    fail(ErrorCode::SourceType, "a reader is not a value", expr.head.range);
  use_arm(entry, expr.head.range);
  Typed typed{.expr = make_filled<PlanExpr>([&](PlanExpr &made) {
                made.kind = PlanExprKind::Path;
                made.range = expr.range;
                made.level = level;
                made.slot = entry.slot;
              }),
              .type = entry.type,
              .direct = entry.alias.value_or(FactPath{.value = entry.value})};
  if (entry.test && expr.steps.empty()) {
    typed.facts = *entry.test;
    typed.decision = entry.decision;
  }
  typed.certain = entry.certain || known_present(typed);
  // The values a path selects can locate a failure
  if (typed.type.node != no_node)
    keep(typed.type.node);
  return typed;
}

/// Replace the type of the path `typed` by that of its elements, which the
/// subscript `step` selects
void Preparer::select_element(Typed &typed, const PathStep &step) const {
  // Both kinds of misuse select the complete bracketed subscript
  std::optional<Type> element = rows_or_elements(typed.type);
  if (!element)
    fail(ErrorCode::SourceType, "only an array can be indexed", step.range);
  typed.type = std::move(*element);
}

void Preparer::index_direct(Typed &typed, const PlanExpr &subscript) const {
  const std::optional<FactLiteral> literal = literal_of(subscript);
  if (!literal)
    typed.direct.reset();
  else if (typed.direct)
    typed.direct->steps.push_back(
        {.kind = FactStepKind::Index, .index = literal->integer});
  typed.certain = known_present(typed);
}

bool Preparer::known_present(const Typed &typed) const {
  if (!typed.type.may_be_absent())
    return true;
  if (!typed.direct)
    return false;
  return std::ranges::any_of(scopes_, [&](const Scope &scope) {
    return scope.accepted.find(*typed.direct, scope.visible_accepted)
        .has_value();
  });
}

/// Add the subscript `step`, prepared as `subscript`, to `path`, which
/// ends at `end`
void Preparer::add_subscript(PlanExpr &path, const PathStep &step,
                             std::size_t end, Node<PlanExpr> subscript) {
  path.steps.push_back({.kind = PathStepKind::Subscript,
                        .subscript = std::move(subscript),
                        .range = step.range,
                        .base = {.start = path.range.start, .end = end}});
}

/// Add the field `step` to the path `typed`
void Preparer::select_field(Typed &typed, const PathStep &step) {
  const std::optional<std::size_t> known =
      typed.direct ? known_tag(*typed.direct, checking_) : std::nullopt;
  typed.certain =
      typed.certain && certain_field(typed.type, step, typed.direct);
  PlanPathStep field = field_step(typed.type, step, known);
  // A projection through an array names no fixed field path
  if (std::ranges::find(typed.type.layers, Layer::Array) !=
      typed.type.layers.end())
    typed.direct.reset();
  else if (typed.direct && (field.kind == PathStepKind::Member))
    typed.direct->steps.push_back(
        {.kind = FactStepKind::Member, .name = field.name});
  else if (typed.direct)
    typed.direct->steps.push_back(
        {.kind = FactStepKind::Field, .field = field.field});
  typed.certain = typed.certain || known_present(typed);
  typed.expr->steps.push_back(std::move(field));
}

/// Return whether the field `step` of a present value of `type`, which
/// `direct` names, is present in every instance that the checks before it
/// accept
bool Preparer::certain_field(const Type &type, const PathStep &step,
                             const std::optional<FactPath> &direct) {
  if (type.node == no_node)
    return false;
  const SchemaNode &at = node(type.node);
  const auto required = [&](std::size_t record) {
    const std::optional<std::size_t> field = find_name(record, step.field.text);
    return field && !node(node(record).children[*field]).may_be_absent;
  };
  // A projection is present where its array is
  if ((at.kind == Kind::Array) ||
      (std::ranges::find(type.layers, Layer::Array) != type.layers.end()))
    return true;
  if (at.kind == Kind::Record)
    return required(type.node);
  if (at.kind != Kind::Variant)
    return false;
  if (const auto arm = direct ? known_tag(*direct, true) : std::nullopt)
    return required(at.children[*arm]);
  return std::ranges::all_of(at.children, required);
}

/// Replace `type` by the type of its field `step`: through optional values
/// an optional field, and through arrays an array of the field of each
/// element. Return the step that selects it.
PlanPathStep Preparer::field_step(Type &type, const PathStep &step,
                                  std::optional<std::size_t> known) {
  if (type.boolean || type.string || type.floating || type.bigint ||
      (type.node == no_node))
    fail(ErrorCode::SourceType, "a scalar has no fields", step.range);
  Seq<Layer> layers = type.layers;
  std::size_t at = type.node;
  while (node(at).kind == Kind::Array) {
    add_layer(layers, Layer::Array);
    at = node(at).children.front();
    if (node(at).may_be_absent)
      add_layer(layers, Layer::Optional);
    // A tag fact is about one variant, not the elements of an array
    known.reset();
  }
  if (node(at).kind == Kind::Variant)
    return member_step(std::move(layers), at, type, step, known);
  if (node(at).kind != Kind::Record)
    fail(ErrorCode::SourceType, "a scalar has no fields", step.range);
  const std::optional<std::size_t> field = find_name(at, step.field.text);
  if (!field)
    fail(ErrorCode::SourceName, "the record has no such field", step.range);
  const std::size_t child = node(at).children[*field];
  if (node(child).may_be_absent)
    add_layer(layers, Layer::Optional);
  type = {.layers = std::move(layers), .node = child};
  keep(child);
  return {.kind = PathStepKind::Field, .field = *field};
}

/// Replace `type` by the type of the member `step` of the variant
/// `variant` inside `layers`, the field of that name of its arms, or of the
/// arm `known` alone. It is optional unless every arm has it required, and
/// its arms must agree on its schema. Return the step that selects it.
PlanPathStep Preparer::member_step(Seq<Layer> layers, std::size_t variant,
                                   Type &type, const PathStep &step,
                                   std::optional<std::size_t> known) {
  Member one;
  const Member *found = nullptr;
  if (known) {
    const std::size_t record = node(variant).children[*known];
    if (const auto field = find_name(record, step.field.text)) {
      one.arms = detail::make_shared<MemberArms>();
      one.arms->emplace_back(*known, *field);
      one.node = node(record).children[*field];
      one.required = !node(one.node).may_be_absent;
      keep(one.node);
      found = &one;
    }
  } else {
    found = member(variant, step);
  }
  if (found == nullptr)
    fail(ErrorCode::SourceName, "no arm of the variant has this field",
         step.range);
  if (!found->required)
    add_layer(layers, Layer::Optional);
  type = {.layers = std::move(layers), .node = found->node};
  return {.kind = PathStepKind::Member,
          .arms = found->arms,
          .name = step.field.text};
}

Map<String, Member> &Preparer::members(std::size_t variant) {
  const auto [it, added] = members_.try_emplace(variant);
  Map<String, Member> &members = it->second;
  if (!added)
    return members;
  const Seq<std::size_t> &arms = node(variant).children;
  for (std::size_t arm = 0; arm < arms.size(); arm++) {
    const Seq<String> &names = node(arms[arm]).names;
    for (std::size_t field = 0; field < names.size(); field++) {
      Member &member = members[names[field]];
      if (!member.arms)
        member.arms = detail::make_shared<MemberArms>();
      member.arms->emplace_back(arm, field);
    }
  }
  return members;
}

const Member *Preparer::member(std::size_t variant, const PathStep &step) {
  Map<String, Member> &members = this->members(variant);
  const auto it = members.find(step.field.text);
  if (it == members.end())
    return nullptr;
  Member &member = it->second;
  if (member.node != no_node)
    return &member;
  member.required = member.arms->size() == node(variant).children.size();
  for (const auto &[arm, field] : *member.arms) {
    const std::size_t child = node(node(variant).children[arm]).children[field];
    if ((member.node != no_node) && !same_schema(member.node, child, false))
      fail(ErrorCode::SourceType,
           "the arms give this field different types; test the tag first",
           step.range);
    member.required = member.required && !node(child).may_be_absent;
    keep(child);
    if (member.node == no_node)
      member.node = child;
  }
  return &member;
}

/// Resolve the path `expr`, whose first name is no binding, as a library
/// constant
Typed Preparer::qualified(const Expr &expr) {
  const Seq<PathStep> &steps = expr.steps;
  const Namespace *library = find_namespace(expr.head.text);
  if (steps.empty() || steps.front().subscript) {
    if (library != nullptr)
      fail(ErrorCode::SourceType,
           "a library is not a value; name one of its constants",
           expr.head.range);
    fail(ErrorCode::SourceName, "no such name is declared before this",
         expr.head.range);
  }
  if (library == nullptr)
    fail(ErrorCode::SourceLibrary, "no library has this namespace",
         expr.head.range);
  const Name &member = steps.front().field;
  const auto it =
      std::ranges::find(library->constants, std::string_view(member.text),
                        &Library::Constant::name);
  if (it == library->constants.end())
    fail(ErrorCode::SourceLibrary, "the library has no such constant",
         member.range);
  if (steps.size() > 1)
    fail(ErrorCode::SourceType, "a constant has no fields", steps[1].range);
  auto plan =
      make_filled<PlanExpr>([&](PlanExpr &made) { made.range = expr.range; });
  Type type;
  std::visit(
      [&]<class T>(const T &value) {
        if constexpr (std::same_as<T, std::int64_t>) {
          plan->kind = PlanExprKind::Int;
          plan->value = value;
        } else if constexpr (std::same_as<T, Library::BigInt>) {
          plan->kind = PlanExprKind::BigInt;
          plan->text = std::string_view(value.digits);
          type.bigint = true;
        } else if constexpr (std::same_as<T, double>) {
          plan->kind = PlanExprKind::Float;
          plan->number = value;
          type.floating = true;
        } else if constexpr (std::same_as<T, std::string>) {
          plan->kind = PlanExprKind::String;
          plan->text = std::string_view(value);
          type.string = true;
        } else {
          plan->kind = PlanExprKind::Bool;
          plan->truth = value;
          type.boolean = true;
        }
      },
      it->value);
  return {.expr = std::move(plan), .type = std::move(type)};
}

} // namespace iris::detail
