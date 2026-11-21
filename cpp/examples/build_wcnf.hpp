#pragma once

#include <iris/build.hpp>

#include <cstdint>

/// A weighted CNF reader for MaxSAT: one row of literals per clause, and
/// whether each clause is hard. The parameter `variant` selects the file
/// format of the MaxSAT Evaluations.
struct Wcnf {
  iris::Spec spec;
  iris::Field<std::int64_t, 2, iris::Presence::Maybe> clause;
  iris::Field<std::int64_t, 1, iris::Presence::Maybe> hard;
  iris::Field<std::int64_t, 1, iris::Presence::Maybe> weight;
};

inline Wcnf wcnf() {
  using namespace iris::build;
  SpecBuilder b("wcnf");
  b.comment("c");
  // The MaxSAT Evaluations use two variants: since 2022 a hard clause starts
  // with "h" and there is no p line; until 2021 a "p wcnf" line gives top, the
  // weight of a hard clause.
  auto variant = b.param("variant", "2022");
  // Both arms define these; an exhaustive if/else does not make them required.
  auto clause =
      b.forward<iris::Field<std::int64_t, 2, iris::Presence::Maybe>>("clause");
  auto hard =
      b.forward<iris::Field<std::int64_t, 1, iris::Presence::Maybe>>("hard");
  auto weight =
      b.if_(variant == "2022", [&](auto &t) {
         t.repeat_until_eof([&](auto &c) {
           // "h" or a soft clause's weight, which 0.1 cannot check
           auto weight_text = c.read("weight_text", word);
           c.list(clause,
                  Range{.from = -host::int_max, .to = host::int_max}.until(0));
           c.set(hard, weight_text == "h");
         });
       }).else_([&](auto &e) {
        e.check(variant == "2021", "variant must be 2022 or 2021");
        auto vars = e.capture("vars", Range{.from = 0, .to = host::int_max});
        auto clauses = e.capture("clauses", Range{.from = 0});
        auto top = e.capture("top", Range{.from = 1});
        e.line(pattern("p wcnf {} {} {}", vars, clauses, top));
        auto weights = e.repeat(clauses, [&](auto &c) {
          auto clause_weight = c.read("weight", Range{.from = 1, .to = top});
          c.list(clause, Range{.from = -vars, .to = vars}.until(0));
          c.set(hard, clause_weight == top);
          return clause_weight;
        });
        e.check(sum(over(weights).named("w"),
                    [&](const auto &w) { return (w < top) * w; }) < top,
                "top must exceed the sum of the soft weights");
        return weights;
      });
  return {b.build(), clause, hard, weight};
}
