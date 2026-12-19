#pragma once

#include "memory.hpp"
#include "plan.hpp"

#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <span>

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

  friend bool operator==(const FactLiteral &, const FactLiteral &) = default;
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

  friend bool operator==(const FactStep &, const FactStep &) = default;
};

/// A path from a binding through record fields and variant members and,
/// for a fact that an unfiltered `all` lifts, through every element of an
/// array. A tag fact ends in the tag that a variant there has.
struct FactPath {
  std::size_t level = 0;
  std::size_t slot = 0;
  Seq<FactStep> steps{};

  friend bool operator==(const FactPath &, const FactPath &) = default;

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
Facts lifted(const FactPath &source, const Facts &body, std::size_t level);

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
 * named tests. A boolean that facts cannot decide has no Decision.
 */
struct Decision {
  DecisionKind kind = DecisionKind::Constant;
  bool truth = false;
  FactPath path{};
  std::size_t arm = 0;
  FactLiteral literal{};
  std::shared_ptr<const Decision> left{};
  std::shared_ptr<const Decision> right{};
};

/// Return the value of `decision` wherever the facts `known` hold, when
/// they decide it, or nothing for a null `decision`
std::optional<bool> decided(const Decision *decision,
                            std::span<const FactPath> known);

/// Make the value at `steps` below `node` required in the schema of the
/// data, with every optional layer on the way, and a variant with a known
/// tag show that arm alone
void require_present(SchemaTable &schema, std::size_t node,
                     std::span<const FactStep> steps);

} // namespace iris::detail
