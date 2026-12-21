#pragma once

#include <iris/build.hpp>

#include <cstdint>
#include <tuple>

/// The two layouts of a weighted CNF formula. `formula` is a choice between
/// them, so every other handle can be absent, at each position too, and a
/// clause of the current layout has a `cost` choice, hard or soft. Weights
/// and `top` are exact big integers.
struct WcnfHandles {
  iris::Field<iris::Record> formula;
  struct Legacy {
    iris::Field<iris::BigInt, 0, iris::Presence::Maybe> top;
    iris::Field<iris::BigInt, 1, iris::Presence::Maybe> weight;
    iris::Field<bool, 1, iris::Presence::Maybe> hard;
    iris::Field<std::int64_t, 2, iris::Presence::Maybe> literals;
  } legacy;
  struct Current {
    iris::Field<iris::Record, 1, iris::Presence::Maybe> cost;
    iris::Field<iris::BigInt, 1, iris::Presence::Maybe> weight;
    iris::Field<std::int64_t, 2, iris::Presence::Maybe> literals;
  } current;
};

/// Writes a reader of the WCNF files of the MaxSAT Evaluations into `b`.
/// Until 2021 a `p wcnf` line gives the numbers of variables and clauses and
/// `top`, the weight of a hard clause, and every clause starts with its
/// weight. Since 2022 there is no `p` line, and a clause starts with `h` or
/// its weight. Each clause's literals end with `0`.
inline WcnfHandles wcnf(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  b.comment({"c"});
  // A weight is below 2^63, and the soft weights together below 2^64 - 1.
  const auto weight_limit = big("9223372036854775808");
  const auto total_limit = big("18446744073709551615");
  auto weights = bigint_range({.from = big(1), .below = weight_limit});
  auto read_weight = [&](auto r) { return r.read(weights); };
  auto weight_type = b.define_type("Weight", read_weight);
  auto [formula, layouts] = b.field("formula").choice([&](auto &layout) {
    auto legacy = layout.token("legacy", [&](auto &s) {
      s.pattern(pattern("p"));
      s.expect("wcnf");
      auto vars = s.field("vars").read(range({.from = 0}));
      auto n = s.field("n").read(range({.from = 0}));
      auto top = s.field("top").read(bigint_range({.from = big(1)}));
      auto [clauses, clause] = s.field("clauses").each(n).block([&](auto &k) {
        auto weight = k.field("weight").read(ty(weight_type));
        auto literal = range({.from = -vars, .to = vars});
        auto literals = k.field("literals").until_number(0).read(literal);
        auto hard = k.compute("hard", weight == top);
        k.check(weight <= top, "weight above top");
        return std::tuple{weight, hard, literals};
      });
      auto [weight, hard, literals] = clause;
      auto soft = over(clauses).named("c").filter(
          [&](const auto &c) { return !get(c, hard); });
      s.check(soft.sum([&](const auto &c) { return get(c, weight); }) < top,
              "soft weights reach top");
      s.check(sum(weight) < total_limit, "total weight too large");
      return WcnfHandles::Legacy{
          .top = top, .weight = weight, .hard = hard, .literals = literals};
    });
    auto current = layout.otherwise("current", [&](auto &s) {
      auto [clauses, clause] = s.field("clauses").open().block([&](auto &k) {
        auto [cost, weight] = k.field("cost").choice([&](auto &kind) {
          kind.token("hard", [](auto &h) { h.pattern(pattern("h")); });
          return kind.otherwise("soft", [&](auto &w) {
            return w.field("weight").read(ty(weight_type));
          });
        });
        auto literals = k.field("literals").until_number(0).read(int_());
        return std::tuple{cost, weight, literals};
      });
      auto [cost, weight, literals] = clause;
      auto soft = over(clauses).named("c").filter(
          [&](const auto &c) { return is(get(c, cost), "soft"); });
      auto total =
          soft.sum([&](const auto &c) { return get(get(c, cost), weight); });
      s.check(total < total_limit, "total weight too large");
      return WcnfHandles::Current{
          .cost = cost, .weight = weight, .literals = literals};
    });
    return std::tuple{legacy, current};
  });
  auto [legacy, current] = layouts;
  return {.formula = formula, .legacy = legacy, .current = current};
}
