#pragma once

#include "bigint.hpp"
#include "memory.hpp"
#include "plan.hpp"

#include <algorithm>
#include <compare>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <span>
#include <string_view>
#include <utility>

namespace iris::detail {

/*
 * Presence, tag and literal facts (spec/1.0/values.md, what a successful
 * check establishes): the paths that a boolean guarantees present when it
 * is true and when it is false, the variants it guarantees to have a tag,
 * the scalars it guarantees to equal or differ from a literal and the
 * integers and sizes it guarantees within bounds. Where a record ends, the
 * facts of its checks make its fields that they tell present required in the
 * schema of the data, and a variant with a known tag that arm alone. A
 * `required when` field is present where the facts decide its condition true,
 * which is a fact too. Presence facts change only that schema and decide later
 * conditions: expressions keep the declared schema, so every use of an optional
 * value still demands it while reading. A known tag also selects the arm whose
 * fields an expression sees.
 */

/// The kind of a step of a fact path
enum class FactStepKind {
  Field,   ///< The field `field` of a record
  Index,   ///< The element that the literal index `index` selects
  Each,    ///< Every element of an array
  Open,    ///< Every element of an array that a projection such as `rows.x`
           ///< goes through. A later index selects from the first such
           ///< array. No fact has one.
  Member,  ///< The field `name` of whichever arm of a variant has it
  Tag,     ///< The variant has the arm `field`; only the last step
  Equal,   ///< The scalar equals `literal`; only the last step
  Unequal, ///< The scalar differs from `literal`; only the last step
  Size,    ///< The size of the array, matrix or string, about which only
           ///< literal and bound facts tell
  AtLeast, ///< The integer is the bigint `literal` or greater; only the
           ///< last step
  AtMost,  ///< The integer is the bigint `literal` or less; only the last
           ///< step
};

/// A literal that a scalar is compared with: an int, the canonical text of
/// a bigint, the text of a string, or a boolean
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
  /// The literal of an index
  std::int64_t index = 0;
  /// The name of a member
  String name{};
  /// The literal of an equality fact, or the bigint of a bound, also of an
  /// int or a size
  FactLiteral literal{};

  friend auto operator<=>(const FactStep &, const FactStep &) = default;
};

/// A path from a binding through record fields, variant members, elements
/// that a literal index selects and, for a fact that an unfiltered `all` lifts,
/// every element of an array. A tag fact ends in the tag that a variant there
/// has. The path of a projection has open steps, which no fact has. The
/// binding is the number of its value, which a field keeps after its line
/// block.
struct FactPath {
  std::size_t value = 0;
  Seq<FactStep> steps{};

  friend auto operator<=>(const FactPath &, const FactPath &) = default;

  /// Return whether it is a tag fact
  [[nodiscard]] bool is_tag() const {
    return !steps.empty() && (steps.back().kind == FactStepKind::Tag);
  }
  /// Return whether it is a bound fact
  [[nodiscard]] bool is_bound() const {
    return !steps.empty() && ((steps.back().kind == FactStepKind::AtLeast) ||
                              (steps.back().kind == FactStepKind::AtMost));
  }
  /// Return whether it is a literal or bound fact, about the value of a
  /// scalar or a size
  [[nodiscard]] bool tells_value() const {
    return is_bound() ||
           (!steps.empty() && ((steps.back().kind == FactStepKind::Equal) ||
                               (steps.back().kind == FactStepKind::Unequal)));
  }
  /// Return whether it has a step of `kind`
  [[nodiscard]] bool has(FactStepKind kind) const {
    return std::ranges::contains(steps, kind, &FactStep::kind);
  }
  /// Return this path with every element in place of each that an index
  /// selects, under which a requirement also files a path, so that a fact
  /// about every element finds it
  [[nodiscard]] FactPath generic() const;
  /// Return whether `other` is a bound on the same side of the same value
  [[nodiscard]] bool bounds_like(const FactPath &other) const;
  /// Return whether this bound excludes more than `other`, a bound on the
  /// same side
  [[nodiscard]] bool tighter(const FactPath &other) const;
  /// Return this path followed by `step`
  [[nodiscard]] FactPath with(FactStep step) const {
    FactPath path = *this;
    path.steps.push_back(std::move(step));
    return path;
  }
  /// Return the path of the first `kept` steps
  [[nodiscard]] FactPath prefix(std::size_t kept) const;
  /// Return what an index files this fact under: a tag or an equality under
  /// a step of its kind alone, since the first of either decides every test
  /// of its value, a bound likewise, since the tightest decides, and any
  /// other fact under itself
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
  /// Return the tightest bound with `key` among the first `visible` facts,
  /// or null
  [[nodiscard]] const FactPath *bound(const FactPath &key,
                                      std::size_t visible) const;

private:
  Seq<FactPath> facts_;
  Map<FactPath, std::size_t> first_;
  /// The positions of the bounds with each key that are tighter than all
  /// before them
  Map<FactPath, Seq<std::size_t>> bounds_;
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
  /// Return the tightest bound with `key`, or null
  [[nodiscard]] const FactPath *bound(const FactPath &key) const;
  // A fact about every element of an array is also about the element that a
  // literal index selects. The rest look for those too.
  /// Return whether a fact tells the value at `path` present
  [[nodiscard]] bool present(const FactPath &path) const;
  /// Return the arm that the first tag fact about the variant at `path` gives
  /// it, if there is one
  [[nodiscard]] std::optional<std::size_t> tag(const FactPath &path) const;
  /// Return the first fact that ends in the key `step` about the value at
  /// `path`, if there is one
  [[nodiscard]] std::optional<Found> about(const FactPath &path,
                                           const FactStep &step) const;
  /// Return the tightest bound on the side `side` of the integer or size at
  /// `path`, or null
  [[nodiscard]] const FactPath *bound(const FactPath &path,
                                      FactStepKind side) const;

private:
  /// Return the paths of the facts that tell of the value at `path`: itself
  /// and, where an index selects an element, also those about every element, as
  /// far as facts have them
  [[nodiscard]] Seq<FactPath> covering(const FactPath &path) const;

  Seq<std::pair<const FactList *, std::size_t>> lists_;
};

/// The facts that a boolean guarantees when it is true and when it is false
struct Facts {
  Seq<FactPath> when_true{};
  Seq<FactPath> when_false{};
};

/// Return the facts that the value at `path` is present, and so is each value
/// on the way to it
Seq<FactPath> presence(const FactPath &path);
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
  AtLeast,  ///< Whether the integer or size at `path` is the bigint
            ///< `literal` or greater, or less than it unless `truth`, to
            ///< which every order comparison with a literal reduces
};

/**
 * The value of a boolean as far as facts can decide it: through presence,
 * tags, comparison with a literal, negation, conjunction, disjunction and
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
  [[nodiscard]] const KnownFacts &known() const { return known_; }
  /// Return the value of `decision` when the facts decide it, or nothing for
  /// a null `decision`
  std::optional<bool> decide(const Decision *decision);
  /// Forget what was open, which a new fact can decide
  void reopen();

private:
  /// Return the value of `decision`, whose operands are decided
  [[nodiscard]] std::optional<bool> value(const Decision &decision) const;
  /// Return whether the scalar at the path of `decision` equals its literal
  [[nodiscard]] std::optional<bool> equal(const Decision &decision) const;
  /// Return whether the integer at the path of `decision` is its literal or
  /// greater
  [[nodiscard]] std::optional<bool> at_least(const Decision &decision) const;

  const KnownFacts &known_;
  Map<const Decision *, std::optional<bool>> values_;
  /// Those of `values_` that the facts leave open
  Seq<const Decision *> open_;
};

/// Return whether the facts `known` decide what `fact` tells about a value to
/// be false. A presence fact contradicts none.
bool contradicts(const KnownFacts &known, const FactPath &fact);

/// What Decider looks up for a decision
struct Deciding {
  /// The keys of facts other than bounds
  Set<FactPath> keys{};
  /// The paths of integers and sizes, each with a bigint that the decision
  /// compares it with
  Set<std::pair<FactPath, String>> compared{};
};

/// Return what Decider looks up for `decision`
Deciding deciding(const Decision *decision);

/// Orders canonical bigints by value
struct BigIntLess {
  bool operator()(std::string_view a, std::string_view b) const {
    return compare_bigint(a, b) < 0;
  }
};

/// Return the canonical bigint that `literal` is, if it is an int or bigint
std::optional<String> integer_of(const FactLiteral &literal);

} // namespace iris::detail
