#pragma once

#include <iris/data.hpp>
#include <iris/error.hpp>
#include <iris/export.hpp>

#include <cstddef>
#include <cstdint>
#include <memory>
#include <memory_resource>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <variant>

namespace iris {

namespace detail {
struct InstancesImpl;
struct CatalogImpl;
struct InstancesAccess;
} // namespace detail

/**
 * The key of an instance: the int or string value of the path after `key`
 * in the reader spec's `instances` statement (spec/1.0/operations.md,
 * selectors)
 *
 * Two keys are equal when they have one kind and one value. An access that
 * does not fit the kind throws AccessError.
 */
class InstanceKey {
public:
  /// An int key
  explicit InstanceKey(std::int64_t value) : value_(value) {}
  /// A string key, the UTF-8 text `text`, allocated from `memory`
  explicit InstanceKey(
      std::string_view text,
      std::pmr::memory_resource &memory = *std::pmr::get_default_resource())
      : value_(std::pmr::string(text, &memory)) {}

  /// Return Kind::Int or Kind::String
  [[nodiscard]] Kind kind() const {
    return std::holds_alternative<std::int64_t>(value_) ? Kind::Int
                                                        : Kind::String;
  }
  /// Return the value of an int key
  [[nodiscard]] IRIS_API std::int64_t integer() const;
  /// Return the UTF-8 text of a string key, which stays valid while the key
  /// exists
  [[nodiscard]] IRIS_API std::string_view text() const;

  /// Compare kind and value
  friend bool operator==(const InstanceKey &, const InstanceKey &) = default;

private:
  std::variant<std::int64_t, std::pmr::string> value_;
};

/**
 * Which instance a read selects: the one at an index, counted from 0 in
 * file order, or the one with a key (spec/1.0/operations.md, selectors)
 *
 * A key selector needs a reader spec whose instances have a key of its
 * kind, or the read fails with `E-CALL-SELECTOR` before it reads input.
 */
class Selector {
public:
  /// Select the instance at the zero-based `index`
  [[nodiscard]] static Selector index(std::size_t index) {
    return Selector(index);
  }
  /// Select the instance whose key is `key`
  [[nodiscard]] static Selector key(InstanceKey key) {
    return Selector(std::move(key));
  }
  /// Select the instance whose int key is `value`
  [[nodiscard]] static Selector key(std::int64_t value) {
    return key(InstanceKey(value));
  }
  /// Select the instance whose string key is `text`
  [[nodiscard]] static Selector key(std::string_view text) {
    return key(InstanceKey(text));
  }

  /// Return the index this selects by, if it selects by index
  [[nodiscard]] std::optional<std::size_t> instance_index() const {
    if (const auto *at = std::get_if<std::size_t>(&selects_))
      return *at;
    return std::nullopt;
  }
  /// Return the key this selects by, if it selects by key
  [[nodiscard]] const InstanceKey *instance_key() const {
    return std::get_if<InstanceKey>(&selects_);
  }

private:
  explicit Selector(std::size_t index) : selects_(index) {}
  explicit Selector(InstanceKey key) : selects_(std::move(key)) {}

  std::variant<std::size_t, InstanceKey> selects_;
};

/**
 * The records of every instance of a file, in file order, as Spec's
 * read_all() returns them
 *
 * Each record is a Data of its own, with the schema of the reader spec.
 * Copies share the records, so they are cheap, and views from a record stay
 * valid while it, or a copy of the Instances, exists.
 */
class Instances {
public:
  /// An iterator over the records
  using iterator = // NOLINT(readability-identifier-naming)
      detail::IndexIterator<Instances>;

  /// Return the schema of each record
  [[nodiscard]] IRIS_API Schema schema() const;
  /// Return the number of instances
  [[nodiscard]] IRIS_API std::size_t size() const;
  /// Return the record of instance `i`; throws AccessError if there are
  /// not that many
  [[nodiscard]] IRIS_API Data operator[](std::size_t i) const;
  /// Return an iterator at the first record
  [[nodiscard]] iterator begin() const { return {*this, 0}; }
  /// Return an iterator past the last record
  [[nodiscard]] iterator end() const { return {*this, size()}; }
  /// Return the canonical document of read_all() (spec/1.0/data.md,
  /// operation documents): `{"iris":"1.0","schema":{"array":S},"data":[...]}`
  /// with the record of each instance, without a trailing newline. It is
  /// allocated and rendered as Data::canonical_json().
  [[nodiscard]] IRIS_API std::pmr::string canonical_json() const;

private:
  friend struct detail::InstancesAccess;
  template <class Range> friend class detail::IndexIterator;

  Instances() = default;
  explicit Instances(std::shared_ptr<const detail::InstancesImpl> impl)
      : impl_(std::move(impl)) {}

  std::shared_ptr<const detail::InstancesImpl> impl_;
};

/// The entry of one instance in a Catalog: its index, its key if it has
/// one, and the first check it failed, if any
class CatalogEntry {
public:
  /// The entry of instance `index` with `key` and `rejection`
  CatalogEntry(std::size_t index, std::optional<InstanceKey> key,
               std::optional<Error> rejection)
      : index_(index), key_(std::move(key)),
        rejection_(rejection
                       ? std::make_shared<const Error>(*std::move(rejection))
                       : nullptr) {}

  /// Return the zero-based index in file order
  [[nodiscard]] std::size_t index() const { return index_; }
  /// Return the key, absent when the reader spec names none or its value
  /// is absent
  [[nodiscard]] const std::optional<InstanceKey> &key() const { return key_; }
  /// Return the first check the instance failed, an `E-CHECK-FAILED`
  /// error with the instance's index, or null for a valid instance. The
  /// error stays valid while the entry, or a copy of it, exists.
  [[nodiscard]] const Error *rejection() const { return rejection_.get(); }

private:
  std::size_t index_;
  std::optional<InstanceKey> key_;
  /// Outside the entry, since an Error takes several hundred bytes and most
  /// instances have none
  std::shared_ptr<const Error> rejection_;
};

/**
 * The index, key and first failed check of every instance of a file, in
 * file order, as Spec's catalog() returns them
 *
 * Copies share the entries, so they are cheap.
 */
class Catalog {
public:
  /// An iterator over the entries
  using iterator = // NOLINT(readability-identifier-naming)
      detail::IndexIterator<Catalog>;

  /// Return the number of instances
  [[nodiscard]] IRIS_API std::size_t size() const;
  /// Return the entry of instance `i`, which stays valid while the
  /// Catalog, or a copy of it, exists; throws AccessError if there are not
  /// that many
  [[nodiscard]] IRIS_API const CatalogEntry &operator[](std::size_t i) const;
  /// Return an iterator at the first entry
  [[nodiscard]] iterator begin() const { return {*this, 0}; }
  /// Return an iterator past the last entry
  [[nodiscard]] iterator end() const { return {*this, size()}; }
  /// Return the canonical catalog document (spec/1.0/data.md, operation
  /// documents): `{"iris":"1.0","catalog":[...]}` with the index, key and
  /// rejection of each entry, a rejection as Error::canonical_json() writes
  /// it, without a trailing newline. It is allocated from the memory
  /// resource of the spec that read the file, as Data::canonical_json().
  [[nodiscard]] IRIS_API std::pmr::string canonical_json() const;

private:
  friend struct detail::InstancesAccess;
  template <class Range> friend class detail::IndexIterator;

  Catalog() = default;
  explicit Catalog(std::shared_ptr<const detail::CatalogImpl> impl)
      : impl_(std::move(impl)) {}

  std::shared_ptr<const detail::CatalogImpl> impl_;
};

} // namespace iris
