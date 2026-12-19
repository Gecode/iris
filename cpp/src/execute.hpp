#pragma once

#include "columns.hpp"
#include "diagnostics.hpp"
#include "plan.hpp"

#include <iris/error.hpp>
#include <iris/instances.hpp>
#include <iris/params.hpp>

#include <cstddef>
#include <optional>

namespace iris::detail {

/**
 * What a whole-file operation keeps of the instances it reads
 * (spec/1.0/operations.md): the record of one, every record, or the index,
 * key and rejection of each
 */
class Sink {
public:
  Sink() = default;
  Sink(const Sink &) = delete;
  Sink(Sink &&) = delete;
  Sink &operator=(const Sink &) = delete;
  Sink &operator=(Sink &&) = delete;
  virtual ~Sink() = default;

  /// Take instance `index`, with its key and its first failed check, whose
  /// fields and the prefix's are in `columns`, which the next instance
  /// reuses
  virtual void accept(std::size_t index, std::optional<InstanceKey> key,
                      std::optional<Error> rejection,
                      const Columns &columns) = 0;
  /// Take the record of a reader spec without instances, its one instance,
  /// at index 0 without a key, once the whole input is read
  virtual void accept_whole(Columns columns) = 0;
};

/// Read `input` with `plan`, prepared from the reader spec `spec`, with the
/// arguments `params`, whose names the plan declares, and hand each instance
/// to `sink`, validating the whole input. Throws Error for every language
/// error but a failed check of an instance, which is its rejection, and
/// ResourceStop when the read exceeds the maximum of work.
void execute(const Plan &plan, const Text &spec, const Text &input,
             const Params &params, Sink &sink);

} // namespace iris::detail
