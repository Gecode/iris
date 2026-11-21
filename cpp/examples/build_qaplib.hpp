#pragma once

#include <iris/build.hpp>

#include <cstdint>

/// A QAPLIB reader: the size n, then the n x n matrices A and B. QAPLIB says
/// only that one is the flow matrix and the other the distance matrix.
struct Qaplib {
  iris::Spec spec;
  iris::Field<std::int64_t> n;
  iris::Field<std::int64_t, 2> a;
  iris::Field<std::int64_t, 2> b;
};

inline Qaplib qaplib() {
  using namespace iris::build;
  SpecBuilder b("qaplib");
  // Numbers are separated by any white space, so a matrix row may span lines.
  auto n = b.read("n", Range{.from = 1});
  auto a = b.read("a", int_.dim(n).dim(n));
  auto matrix_b = b.read("b", int_.dim(n).dim(n));
  return {b.build(), n, a, matrix_b};
}
