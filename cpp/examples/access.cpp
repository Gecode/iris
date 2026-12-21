// Reach the values of a result through views of its records and arrays,
// projections and the schema, and find that they outlive later reads.

#include "print.hpp"

#include <iris/iris.hpp>

#include <print>
#include <string>
#include <string_view>
#include <vector>

int main() {
  const std::string example =
      "conformance/cases/1.0/spec-examples/README--opening-jobshop";
  const iris::Spec spec = iris::Spec::load(example + "/spec.iris");
  const iris::Data first = spec.read(example + "/input.bin");

  // A Value is a view of a record, an array or a number.
  const iris::Value job = first["jobs"][0];
  const iris::Value steps = job["steps"];
  std::println("{} {} {}", job["m"].integer(),
               steps[steps.size() - 1]["duration"].integer(),
               first["jobs"][0]["steps"][1]["machine"].integer());
  std::vector<std::string_view> names;
  for (const iris::FieldValue field : job.fields())
    names.push_back(field.name);
  std::vector<std::int64_t> machines;
  for (const iris::Value step : steps)
    machines.push_back(step["machine"].integer());
  std::println("{} {} {}", list(names), first["jobs"].size(), list(machines));

  // Views and projections stay valid after later reads.
  const iris::Projection durations = first.project("jobs.steps.duration");
  const iris::Data second = spec.read_text("1\n1 0 9\n");
  std::println("{} {}", second["n"].integer(),
               second["jobs"][0]["steps"][0]["duration"].integer());
  std::println("{} {}", list(durations.int_rows()),
               steps[steps.size() - 1]["machine"].integer());

  // The schema names the fields and their kinds.
  const iris::Schema schema = spec.schema();
  for (std::size_t i = 0; i < schema.size(); ++i)
    std::println("{}: {}", schema.name(i),
                 iris::kind_name(schema.field(i).kind()));
  std::println("{}", iris::kind_name(schema.field("jobs").element().kind()));

  // An access that does not fit the value is misuse, not a language error.
  try {
    (void)first["machines"];
  } catch (const iris::AccessError &error) {
    std::println("{}", error.what());
  }
}
