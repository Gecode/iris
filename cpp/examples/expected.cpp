// Prepare and read without exceptions: the try_ functions return the
// language error in a std::expected.

#include "print.hpp"

#include <iris/iris.hpp>

#include <expected>
#include <print>

int main() {
  const std::expected<iris::Spec, iris::Error> rejected =
      iris::Spec::try_parse("n: 1..\nrow: [n] nothing\n", "example.iris");
  if (!rejected)
    std::println("{}: {}", iris::code_name(rejected.error().code()),
                 rejected.error().message());

  const iris::Spec spec =
      iris::Spec::parse("n: 1..\nrow: [n] int\n", "example.iris");
  for (const char *input : {"3 10 20 30", "2 10 twenty"}) {
    const std::expected<iris::Data, iris::Error> data =
        spec.try_read_text(input, "input.txt");
    if (data)
      std::println("{}", list(data->project("row").ints()));
    else
      std::println("{} at {}: {}", iris::code_name(data.error().code()),
                   path_text(data.error().path()), data.error().message());
  }
}
