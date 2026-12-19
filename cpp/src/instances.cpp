#include <iris/instances.hpp>

#include "collect.hpp"
#include "excerpt.hpp"

#include <string>
#include <utility>

namespace iris {

namespace {

/// Throw AccessError unless `i` is below `size`
void check_instance(std::size_t i, std::size_t size) {
  if (i >= size)
    throw AccessError("instance " + std::to_string(i) +
                      " is out of range for " + std::to_string(size) +
                      " instances");
}

/// Return `key` as a message shows it: an int as its digits, a string
/// quoted and cut as shown_text cuts it
std::string shown(const InstanceKey &key) {
  if (key.kind() == Kind::Int)
    return std::to_string(key.integer());
  return '"' + std::string(detail::shown_text(key.text())) + '"';
}

/// Return the selection error of a selector that matches no instance
Error no_match(const Selector &selector) {
  if (const std::optional<std::size_t> index = selector.instance_index())
    return {ErrorCode::CallSelection,
            "the file has no instance at index " + std::to_string(*index)};
  return {ErrorCode::CallSelection,
          "no instance has the key " + shown(*selector.instance_key())};
}

} // namespace

std::int64_t InstanceKey::integer() const {
  if (const auto *value = std::get_if<std::int64_t>(&value_))
    return *value;
  throw AccessError("the instance key is a string, not an int");
}

std::string_view InstanceKey::text() const {
  if (const auto *text = std::get_if<std::pmr::string>(&value_))
    return *text;
  throw AccessError("the instance key is an int, not a string");
}

Schema Instances::schema() const {
  return detail::DataAccess::schema(impl_->schema.get(), 0);
}

std::size_t Instances::size() const { return impl_->records.size(); }

Data Instances::operator[](std::size_t i) const {
  check_instance(i, size());
  return impl_->records[i];
}

std::size_t Catalog::size() const { return impl_->entries.size(); }

const CatalogEntry &Catalog::operator[](std::size_t i) const {
  check_instance(i, size());
  return impl_->entries[i];
}

namespace detail {

namespace {

/// Return the public record of the columns of one instance
Data record(Columns columns) {
  return DataAccess::data(make_shared<const DataImpl>(std::move(columns)));
}

} // namespace

void SelectingSink::accept(std::size_t index, std::optional<InstanceKey> key,
                           std::optional<Error> rejection,
                           const Columns &columns) {
  count_++;
  bool matches = true;
  if (selector_ != nullptr) {
    if (const std::optional<std::size_t> wanted = selector_->instance_index())
      matches = *wanted == index;
    else
      matches = key && (*key == *selector_->instance_key());
  }
  if (!matches)
    return;
  matches_++;
  if (!selected_) {
    selected_.emplace(columns);
    rejection_ = std::move(rejection);
  }
}

void SelectingSink::accept_whole(Columns columns) {
  count_ = 1;
  if ((selector_ == nullptr) || (selector_->instance_index() == 0)) {
    matches_ = 1;
    selected_.emplace(std::move(columns));
  }
}

Data SelectingSink::finish() {
  const bool unique = (selector_ == nullptr) ? (count_ == 1) : (matches_ == 1);
  if (!unique || !selected_) {
    if (selector_ == nullptr)
      throw Error(ErrorCode::CallSelection,
                  "the file has " + std::to_string(count_) +
                      " instances, so a read needs a selector");
    if (matches_ > 1)
      throw Error(ErrorCode::CallSelection,
                  std::to_string(matches_) + " instances have the key " +
                      shown(*selector_->instance_key()) +
                      "; select one by index");
    throw no_match(*selector_);
  }
  if (rejection_)
    throw Error(std::move(*rejection_));
  return record(std::move(*selected_));
}

void CollectingSink::accept(std::size_t /*index*/,
                            std::optional<InstanceKey> /*key*/,
                            std::optional<Error> rejection,
                            const Columns &columns) {
  if (rejection_)
    return;
  if (rejection) {
    rejection_ = std::move(rejection);
    records_ = {};
    return;
  }
  records_.push_back(record(columns));
}

void CollectingSink::accept_whole(Columns columns) {
  records_.push_back(record(std::move(columns)));
}

Instances CollectingSink::finish() {
  if (rejection_)
    throw Error(std::move(*rejection_));
  return InstancesAccess::instances(make_shared<const InstancesImpl>(
      InstancesImpl{.schema = schema_, .records = std::move(records_)}));
}

void CatalogingSink::accept(std::size_t index, std::optional<InstanceKey> key,
                            std::optional<Error> rejection,
                            const Columns & /*columns*/) {
  entries_.emplace_back(index, std::move(key), std::move(rejection));
}

void CatalogingSink::accept_whole(Columns /*columns*/) {
  entries_.emplace_back(0, std::nullopt, std::nullopt);
}

Catalog CatalogingSink::finish() {
  return InstancesAccess::catalog(make_shared<const CatalogImpl>(
      CatalogImpl{.entries = std::move(entries_)}));
}

} // namespace detail

} // namespace iris
