// The phases of the reader without instrumentation

#include "phases.hpp"

#include <cstddef>
#include <span>

int main(int argc, char **argv) {
  return iris::bench::run({argv, static_cast<std::size_t>(argc)}, nullptr);
}
