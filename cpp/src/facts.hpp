#pragma once

#include "memory.hpp"
#include "plan.hpp"

#include <compare>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <span>
#include <utility>

namespace iris::detail {

/*
 * Presence, tag and literal facts (spec/1.0/values.md, what a successful
 * check establishes): the paths that a boolean guarantees present when it
 * is true and when it is false, the variants it guarantees to have a tag
 * and the scalars it guarantees to equal or differ from a literal. A passed
 * check makes the fields of its record that it guarantees present required
 * in the schema of the data, and a variant with a known tag that arm alone.
 * A `required when` field is required where the facts decide its condition
 * true. Presence facts change only that schema: expressions keep the
 * declared one, so every use of an optional value still demands it while
 * reading. A known tag also selects the arm whose fields an expression
 * sees.
 */

/// The kind of a step of a fact path
enum class FactStepKind {
  Field,   ///< The field `field` of a record
  Each,    ///< Every element of an array
  Member,  ///< The field `name` of whichever arm of a variant has it
  Tag,     ///< The variant has the arm `field`; only the last step
  Equal,   ///< The scalar equals `literal`; only the last step
  Unequal, ///< The scalar differs from `literal`; only the last step
};

/// A literal that a scalar is compared with for equality: an int, the
/// canonical text of a bigint, the text of a string, or a boolean
struct FactLiteral {
  Operand operand = Operand::Int;
  std::int64_t integer = 0;
  String text{};
  bool truth = false;

  friend auto operator<=>(const FactLiteral &, const FactLiteral &) = default;
};

/// A step of a fact path
struct FactStep {
  FactStepKind kind = FactStepKind::Field;
  /// The field of a record, or the arm of a tag
  std::size_t field = 0;
  /// The name of a member
  String name{};
  /// The literal of an equality fact
  FactLiteral literal{};

  friend auto operator<=>(const FactStep &, const FactStep &) = default;
};

/// A path from a binding through record fields and variant members and,
/// for a fact that an unfiltered `all` lifts, through every element of an
/// array. A tag fact ends in the tag that a variant there has. The binding
/// is the number of its value, which a field keeps after its line block.
struct FactPath {
  std::size_t value = 0;
  Seq<FactStep> steps{};

  friend auto operator<=>(const FactPath &, const FactPath &) = default;

  /// Return whether it is a tag fact
  [[nodiscard]] bool is_tag() const {
    return !steps.empty() && (steps.back().kind == FactStepKind::Tag);
  }
  /// Return whether it is a tag or literal fact, which later expressions
  /// in its scope assume, rather than a presence fact
  [[nodiscard]] bool is_assumed() const {
    return !steps.empty() && (steps.back().kind != FactStepKind::Field) &&
           (steps.back().kind != FactStepKind::Member) &&
           (steps.back().kind != FactStepKind::Each);
  }
  /// Return this path followed by `step`
  [[nodiscard]] FactPath with(FactStep step) const {
    FactPath path = *this;
    path.steps.push_back(std::move(step));
    return path;
  }
  /// Return what an index files this fact under: a tag or an equality under
  /// a step of its kind alone, since the first of either decides every test
  /// of its value, and any other fact under itself
  [[nodiscard]] FactPath key() const;
};

/// Facts in the order they were established, with the first of each key, so
/// that a lookup does not scan them
class FactList {
public:
  [[nodiscard]] std::size_t size() const { return facts_.size(); }
  [[nodiscard]] std::span<const FactPath> facts() const { return facts_; }
  void add(FactPath fact);
  /// Drop the facts after the first `kept`
  void truncate(std::size_t kept);
  /// Return the position of the first fact with `key` among the first
  /// `visible`, if there is one
  [[nodiscard]] std::optional<std::size_t> find(const FactPath &key,
                                                std::size_t visible) const;

private:
  Seq<FactPath> facts_;
  Map<FactPath, std::size_t> first_;
};

/// Fact lists, each as far as it is visible, whose facts hold in the order
/// of the lists
class KnownFacts {
public:
  void add(const FactList &facts, std::size_t visible) {
    lists_.emplace_back(&facts, visible);
  }
  struct Found {
    /// The place of the fact in the order: its list and its position there
    std::pair<std::size_t, std::size_t> place{};
    const FactPath *fact = nullptr;
  };
  /// Return the first fact with `key`, if there is one
  [[nodiscard]] std::optional<Found> find(const FactPath &key) const;

private:
  Seq<std::pair<const FactList *, std::size_t>> lists_;
};

/// The paths that a boolean guarantees present when it is true and when it
/// is false
struct Facts {
  Seq<FactPath> when_true{};
  Seq<FactPath> when_false{};
};

/// Return the facts of `!b` from the facts of `b`
Facts negated(Facts facts);
/// Return the facts of `a && b`, which tests b only when a holds
Facts conjunction(const Facts &a, const Facts &b);
/// Return the facts of `a || b`, which tests b only when a fails
Facts disjunction(const Facts &a, const Facts &b);
/// Return the facts of `all(x in source: body)` without a filter, with x
/// bound at scope level `level`: what the body guarantees of x holds for
/// every element of the source
Facts lifted(const FactPath &source, const Facts &body, std::size_t binder);

/// Return the tag and literal facts among the paths of `facts` when the
/// boolean has the value `holds`
Seq<FactPath> assumed_facts(const Facts &facts, bool holds);

/// The kind of a Decision
enum class DecisionKind {
  Constant, ///< The literal `truth`
  Not,      ///< The negation of `left`
  And,      ///< `left && right`
  Or,       ///< `left || right`
  Present,  ///< Whether the value at `path` is present
  Tag,      ///< Whether the variant at `path` has the arm `arm`
  Equal,    ///< Whether the scalar at `path` equals `literal`, or differs
            ///< from it unless `truth`
};

/**
 * The value of a boolean as far as facts can decide it: through presence,
 * tags, equality with a literal, negation, conjunction, disjunction and
 * named tests. A boolean that facts cannot decide has no Decision. The
 * Preparer owns every Decision, and they are freed together, as a chain of
 * named tests would take a stack frame each if it freed itself.
 */
struct Decision {
  DecisionKind kind = DecisionKind::Constant;
  bool truth = false;
  FactPath path{};
  std::size_t arm = 0;
  FactLiteral literal{};
  const Decision *left = nullptr;
  const Decision *right = nullptr;
};

/// Decides booleans wherever the facts `known` hold, which must outlive it.
/// Named tests share their decisions, however long a chain they make, so it
/// decides each once.
class Decider {
public:
  explicit Decider(const KnownFacts &known) : known_(known) {}
  /// Return the value of `decision` when the facts decide it, or nothing for
  /// a null `decision`
  std::optional<bool> decide(const Decision *decision);

private:
  /// Return the value of `decision`, whose operands are decided
  [[nodiscard]] std::optional<bool> value(const Decision &decision) const;

  const KnownFacts &known_;
  Map<const Decision *, std::optional<bool>> values_;
};

/// Return the keys of the facts that Decider looks up for `decision`
Set<FactPath> deciding(const Decision *decision);

} // namespace iris::detail
