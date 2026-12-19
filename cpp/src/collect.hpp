#pragma once

#include "columns.hpp"
#include "execute.hpp"
#include "memory.hpp"
#include "plan.hpp"

#include <iris/data.hpp>
#include <iris/error.hpp>
#include <iris/instances.hpp>

#include <cstddef>
#include <memory>
#include <optional>
#include <utility>

namespace iris::detail {

/*
 * What read, read_all and catalog keep of the instances that one loop
 * reads (spec/1.0/operations.md). Each finishes only after the whole input
 * is read and validated, so a fatal error, then trailing input, comes
 * before a failed selection, which comes before a rejection.
 */

/// The records of a read_all
struct InstancesImpl {
  std::shared_ptr<const SchemaTable> schema;
  Seq<Data> records;
};

/// The entries of a catalog
struct CatalogImpl {
  Seq<CatalogEntry> entries;
};

/// Make the public results of whole-file operations
struct InstancesAccess {
  static Instances instances(std::shared_ptr<const InstancesImpl> impl) {
    return Instances(std::move(impl));
  }
  static Catalog catalog(std::shared_ptr<const CatalogImpl> impl) {
    return Catalog(std::move(impl));
  }
};

/// Keeps the record of the instance that a selector names, or of the only
/// instance without one: a copy of the first match, whatever the length of
/// the file
class SelectingSink final : public Sink {
public:
  /// Select with `selector`, or the only instance if it is null
  explicit SelectingSink(const Selector *selector) : selector_(selector) {}

  void accept(std::size_t index, std::optional<InstanceKey> key,
              std::optional<Error> rejection, const Columns &columns) override;
  void accept_whole(Columns columns) override;
  /// Return the selected record; throws its rejection, or E-CALL-SELECTION
  /// unless exactly one instance matches
  Data finish();

private:
  const Selector *selector_;
  std::size_t count_ = 0;
  std::size_t matches_ = 0;
  std::optional<Columns> selected_{};
  std::optional<Error> rejection_{};
};

/// Keeps every record, until an instance is rejected
class CollectingSink final : public Sink {
public:
  explicit CollectingSink(std::shared_ptr<const SchemaTable> schema)
      : schema_(std::move(schema)) {}

  void accept(std::size_t index, std::optional<InstanceKey> key,
              std::optional<Error> rejection, const Columns &columns) override;
  void accept_whole(Columns columns) override;
  /// Return the records; throws the first rejection
  Instances finish();

private:
  std::shared_ptr<const SchemaTable> schema_;
  Seq<Data> records_{};
  std::optional<Error> rejection_{};
};

/// Keeps the index, key and rejection of every instance
class CatalogingSink final : public Sink {
public:
  void accept(std::size_t index, std::optional<InstanceKey> key,
              std::optional<Error> rejection, const Columns &columns) override;
  void accept_whole(Columns columns) override;
  Catalog finish();

private:
  Seq<CatalogEntry> entries_{};
};

} // namespace iris::detail
