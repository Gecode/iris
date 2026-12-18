// The conformance driver of the C++ library: it answers the requests of the
// conformance runner (conformance/README.md) for parse and read with the
// reader spec in the request's spec file.

#include "driver.hpp"

int main(int argc, char **argv) { return iris::driver::run(argc, argv); }
