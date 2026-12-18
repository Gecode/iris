#pragma once

#include "columns.hpp"
#include "diagnostics.hpp"
#include "plan.hpp"

namespace iris::detail {

/// Read `input` with `plan`, prepared from the reader spec `spec`, and
/// return the columns of the result. Throws Error for every language error
/// and ResourceStop when the read exceeds the maximum of work.
Columns execute(const Plan &plan, const Text &spec, const Text &input);

} // namespace iris::detail
