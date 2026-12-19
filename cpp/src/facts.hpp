#pragma once

#include "memory.hpp"
#include "plan.hpp"

#include <cstddef>

namespace iris::detail {

/*
 * Presence facts (spec/1.0/values.md, what a successful check establishes):
 * the paths that a boolean guarantees present when it is true and when it
 * is false. A passed check makes the fields of its record that it
 * guarantees present required in the schema of the data. Facts change only
 * that schema: expressions keep the declared one, so every use of an
 * optional value still demands it while reading.
 */

/// A step of a fact path: a field of a record, or every element of an
/// array
struct FactStep {
  bool each = false;
  std::size_t field = 0;

  friend bool operator==(const FactStep &, const FactStep &) = default;
};

/// A path from a binding through record fields and, for a fact that an
/// unfiltered `all` lifts, through every element of an array
struct FactPath {
  std::size_t level = 0;
  std::size_t slot = 0;
  Seq<FactStep> steps{};

  friend bool operator==(const FactPath &, const FactPath &) = default;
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

/// Make the value at `steps` below `node` required in the schema of the
/// data, with every optional layer on the way
void require_present(SchemaTable &schema, std::size_t node,
                     const Seq<FactStep> &steps);

} // namespace iris::detail
