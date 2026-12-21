#pragma once

#include <iris/build.hpp>

#include <cstdint>

/// The size and the two matrices of a quadratic assignment problem
struct QaplibHandles {
  iris::Field<std::int64_t> n;
  iris::Field<iris::Matrix<std::int64_t>> a;
  iris::Field<iris::Matrix<std::int64_t>> b;
};

/// Writes a reader of QAPLIB files into `b`: the size n, then the n by n flow
/// and distance matrices, whose rows may wrap over several lines
inline QaplibHandles qaplib(iris::build::SpecBuilder &b) {
  using namespace iris::build;
  auto n = b.field("n").read(range({.from = 1}));
  auto a = b.field("a").read(matrix(n, n, int_()).wrapped());
  auto flows = b.field("b").read(matrix(n, n, int_()).wrapped());
  return {.n = n, .a = a, .b = flows};
}
