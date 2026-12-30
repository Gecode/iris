#include <iris/build.hpp>

#include <cstdint>
#include <exception>
#include <iostream>
#include <tuple>
#include <utility>

namespace {

using namespace iris::build;

struct Handles {
  Field<Record> formula;
  Field<std::int64_t, 0, Presence::Maybe> formula_vars;
  Field<std::int64_t, 0, Presence::Maybe> formula_n;
  Field<BigInt, 0, Presence::Maybe> formula_top;
  Field<Record, 1> formula_clauses;
  Field<BigInt, 1, Presence::Maybe> formula_clauses_weight;
  Field<std::int64_t, 2> formula_clauses_literals;
  Field<bool, 1, Presence::Maybe> formula_clauses_hard;
  Field<Record, 1, Presence::Maybe> formula_clauses_cost;
  Field<BigInt, 1, Presence::Maybe> formula_clauses_cost_weight;
};

std::pair<SpecBuilder, Handles> builder() {
  SpecBuilder b;
  b.comment({"c"});
  auto weight = b.define_type("Weight", [&](auto r1) {
    auto e1 =
        bigint_range({.from = big("1"), .below = big("9223372036854775808")});
    return r1.read(e1);
  });
  auto t16 = b.field("formula").choice([&](auto &c1) {
    auto t7 = c1.token("legacy", [&](auto &s2) {
      s2.pattern(pattern("p"));
      s2.expect("wcnf");
      auto vars = s2.field("vars").read(range({.from = 0}));
      auto n = s2.field("n").read(range({.from = 0}));
      auto top = s2.field("top").read(bigint_range({.from = big("1")}));
      auto t3 = s2.field("clauses").each(n).block([&](auto &s3) {
        auto weight_2 = s3.field("weight").read(ty(weight));
        auto r2 = s3.field("literals").until_number(0);
        auto literals = r2.read(range({.from = -vars, .to = vars}));
        auto hard = s3.compute("hard", weight_2 == top);
        s3.check(weight_2 <= top, "weight above top");
        return std::tuple(weight_2, literals, hard);
      });
      auto [clauses, t4] = t3;
      auto [weight_2, literals, hard] = t4;
      auto e5 =
          over(clauses).filter([&](const auto &c) { return !get(c, hard); });
      auto e6 = e5.sum([&](const auto &c) { return get(c, weight_2); });
      s2.check(e6 < top, "soft weights reach top");
      s2.check(sum(weight_2) < big("18446744073709551615"),
               "total weight too large");
      return std::tuple(vars, n, top, clauses, weight_2, literals, hard);
    });
    auto [vars, n, top, clauses, weight_2, literals, hard] = t7;
    auto t15 = c1.otherwise("current", [&](auto &s2) {
      auto t10 = s2.field("clauses").open().block([&](auto &s3) {
        auto t9 = s3.field("cost").choice([&](auto &c4) {
          c4.token("hard", [&](auto &s5) { s5.pattern(pattern("h")); });
          auto t8 = c4.otherwise("soft", [&](auto &s5) {
            auto weight_3 = s5.field("weight").read(ty(weight));
            return weight_3;
          });
          auto weight_3 = t8;
          return weight_3;
        });
        auto [cost, weight_3] = t9;
        s3.field("literals").until_number(0).read(int_());
        return std::tuple(cost, weight_3);
      });
      auto [clauses_2, t11] = t10;
      auto [cost, weight_3] = t11;
      auto r14 = over(clauses_2);
      auto e12 = r14.filter(
          [&](const auto &c_2) { return is(get(c_2, cost), "soft"); });
      auto e13 = e12.sum(
          [&](const auto &c_2) { return get(get(c_2, cost), weight_3); });
      s2.check(e13 < big("18446744073709551615"), "total weight too large");
      return std::tuple(cost, weight_3);
    });
    auto [cost, weight_3] = t15;
    return std::tuple(vars, n, top, clauses, weight_2, literals, hard, cost,
                      weight_3);
  });
  auto [formula, t17] = t16;
  auto [vars, n, top, clauses, weight_2, literals, hard, cost, weight_3] = t17;
  Handles handles{
      .formula = formula,
      .formula_vars = vars,
      .formula_n = n,
      .formula_top = top,
      .formula_clauses = b.required(clauses),
      .formula_clauses_weight = weight_2,
      .formula_clauses_literals = b.required(literals),
      .formula_clauses_hard = hard,
      .formula_clauses_cost = cost,
      .formula_clauses_cost_weight = weight_3,
  };
  return {std::move(b), handles};
}

} // namespace

int main() {
  try {
    std::cout << builder().first.source();
  } catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
  }
  return 0;
}
