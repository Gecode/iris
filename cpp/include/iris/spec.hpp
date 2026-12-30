#pragma once

#include <iris/data.hpp>
#include <iris/error.hpp>
#include <iris/export.hpp>
#include <iris/instances.hpp>
#include <iris/library.hpp>
#include <iris/params.hpp>

#include <cstdint>
#include <expected>
#include <filesystem>
#include <memory>
#include <memory_resource>
#include <optional>
#include <span>
#include <string_view>

namespace iris {

namespace detail {
struct SpecImpl;
struct SpecAccess;
} // namespace detail

/**
 * The limits a caller sets for one read, read_all() or catalog()
 * (spec/1.0/operations.md, resource limits)
 *
 * Library callers opt in to limits: by default only the implementation's
 * maximum of work can stop an operation. A limit applies to the whole
 * operation, the instances that a selection discards included, and dzn()
 * continues what the read left of it. An operation that exceeds a limit
 * throws ResourceStop, which says nothing about whether the input is valid.
 * Members may be added at the end, so set them by name:
 *
 * ```cpp
 * const iris::Data data =
 *     spec.read(path, {}, iris::ReadOptions{.max_work = 1'000'000});
 * ```
 */
struct ReadOptions {
  /// The most units of work the operation may do, or nothing for the
  /// implementation's maximum alone. A unit is a step of this library's
  /// reader, such as a token, a byte of a line or a value, so the same
  /// limit stops other implementations at other points.
  std::optional<std::uint64_t> max_work = std::nullopt;
};

/**
 * A prepared reader spec
 *
 * Preparing parses the reader spec, checks the libraries, resolves every
 * name, checks types and contexts and derives the schema before any input
 * is opened (spec/1.0/operations.md, prepare once). A reader spec that
 * cannot be prepared is an Error, and never reads.
 *
 * A file holds one or more instances (spec/1.0/operations.md). A reader
 * spec without `instances` reads one, at index 0 without a key. read()
 * returns the record of one instance: the only one, or the one a Selector
 * names. read_all() returns the record of each, and catalog() the index,
 * key and first failed check of each. Every operation reads and validates
 * the whole file first, so that an error of the input comes before a
 * selection that fails, which comes before the failed check of a selected
 * instance. A failed check of an instance rejects only that instance,
 * which still reads to its end.
 *
 * Copies share the prepared spec, which never changes, so they are cheap.
 * Reading does not change it either, so threads can read with one spec at
 * the same time, and each read returns Data of its own.
 *
 * Every allocation the library makes for the spec, and for the data it
 * reads, comes from the memory resource given when the spec is prepared: the
 * default resource unless another is given. The resource must outlive the
 * spec and the data, and be thread-safe if threads read with the spec at
 * the same time. Errors, which leave the library, are the exception: they
 * use the global heap.
 *
 * Each operation that throws an Error has a `try_` variant that returns it
 * instead. Both still throw std::system_error for a file that cannot be
 * read, ResourceStop when a read exceeds the implementation's maximum of
 * work or the limit of its ReadOptions, AccessError for misuse, and
 * std::bad_alloc. Every read, read_all() and catalog() takes ReadOptions
 * last.
 */
class Spec {
public:
  /// Return the one language version this package reads
  [[nodiscard]] static constexpr std::string_view language_version() noexcept {
    return "1.0";
  }

  /// Prepare the reader spec `text` from `origin`, which names it in errors,
  /// with the host libraries `libraries`, and allocate from `memory`.
  /// Throws Error for every source error.
  IRIS_API static Spec
  parse(std::string_view text, std::string_view origin = "<spec>",
        std::span<const Library> libraries = {},
        std::pmr::memory_resource &memory = *std::pmr::get_default_resource());
  /// Prepare like parse(), but return the Error instead of throwing it.
  IRIS_API static std::expected<Spec, Error> try_parse(
      std::string_view text, std::string_view origin = "<spec>",
      std::span<const Library> libraries = {},
      std::pmr::memory_resource &memory = *std::pmr::get_default_resource());
  /// Prepare the reader spec in the file at `path`, which names it in
  /// errors, like parse(). Throws like parse(), and std::system_error if the
  /// file cannot be read.
  IRIS_API static Spec
  load(const std::filesystem::path &path,
       std::span<const Library> libraries = {},
       std::pmr::memory_resource &memory = *std::pmr::get_default_resource());
  /// Load like load(), but return the Error instead of throwing it.
  IRIS_API static std::expected<Spec, Error> try_load(
      const std::filesystem::path &path,
      std::span<const Library> libraries = {},
      std::pmr::memory_resource &memory = *std::pmr::get_default_resource());

  /// Return the text that the spec was parsed from, which lives as long as
  /// the spec
  [[nodiscard]] IRIS_API std::string_view source() const;
  /// Return the format name from the `format` setting, or an empty name
  [[nodiscard]] IRIS_API std::string_view name() const;
  /// Return the schema of the records the spec reads
  [[nodiscard]] IRIS_API Schema schema() const;
  /// Return the kind of the instance key, Kind::Int or Kind::String, or
  /// nothing when the reader spec declares no key
  [[nodiscard]] IRIS_API std::optional<Kind> key_kind() const;

  /// Read the input file at `path`, which must hold one instance, and
  /// return its record. A file with no or several instances is an
  /// `E-CALL-SELECTION` error. `params` supplies the values of the reader
  /// spec's `param` declarations; an undeclared name, or a value its reader
  /// rejects, is an `E-CALL-PARAMETER` error. Throws Error
  /// for every language error, and std::system_error if the file cannot be
  /// read.
  [[nodiscard]] IRIS_API Data read(const std::filesystem::path &path,
                                   const Params &params = {},
                                   const ReadOptions &options = {}) const;
  /// Read the input file at `path` like read(), but return the record of
  /// the instance that `selector` names. A key selector of another kind
  /// than the key, or for a reader spec without one, is an `E-CALL-SELECTOR`
  /// error before any input is read; a selector that names no instance, or
  /// a key that several have, is an `E-CALL-SELECTION` error.
  [[nodiscard]] IRIS_API Data read(const std::filesystem::path &path,
                                   const Selector &selector,
                                   const Params &params = {},
                                   const ReadOptions &options = {}) const;
  /// Read the input `text` from `origin`, which names it in errors, like
  /// read(). Throws Error for every language error.
  [[nodiscard]] IRIS_API Data read_text(std::string_view text,
                                        std::string_view origin = "<input>",
                                        const Params &params = {},
                                        const ReadOptions &options = {}) const;
  /// Read the input `text` from `origin` and select with `selector`, like
  /// read() with a selector.
  [[nodiscard]] IRIS_API Data read_text(std::string_view text,
                                        const Selector &selector,
                                        std::string_view origin = "<input>",
                                        const Params &params = {},
                                        const ReadOptions &options = {}) const;
  /// Read like read(), but return a language error instead of throwing it.
  [[nodiscard]] IRIS_API std::expected<Data, Error>
  try_read(const std::filesystem::path &path, const Params &params = {},
           const ReadOptions &options = {}) const;
  /// Read like read() with a selector, but return a language error
  /// instead of throwing it.
  [[nodiscard]] IRIS_API std::expected<Data, Error>
  try_read(const std::filesystem::path &path, const Selector &selector,
           const Params &params = {}, const ReadOptions &options = {}) const;
  /// Read like read_text(), but return the Error instead of throwing it.
  [[nodiscard]] IRIS_API std::expected<Data, Error>
  try_read_text(std::string_view text, std::string_view origin = "<input>",
                const Params &params = {},
                const ReadOptions &options = {}) const;
  /// Read like read_text() with a selector, but return the Error instead
  /// of throwing it.
  [[nodiscard]] IRIS_API std::expected<Data, Error>
  try_read_text(std::string_view text, const Selector &selector,
                std::string_view origin = "<input>", const Params &params = {},
                const ReadOptions &options = {}) const;

  /// Read every instance of the input file at `path` and return their
  /// records in file order. The first failed check of any instance is the
  /// error, after the whole file is read. Throws like read().
  [[nodiscard]] IRIS_API Instances
  read_all(const std::filesystem::path &path, const Params &params = {},
           const ReadOptions &options = {}) const;
  /// Read every instance of the input `text` from `origin` like
  /// read_all().
  [[nodiscard]] IRIS_API Instances read_all_text(
      std::string_view text, std::string_view origin = "<input>",
      const Params &params = {}, const ReadOptions &options = {}) const;
  /// Read like read_all(), but return a language error instead of throwing
  /// it.
  [[nodiscard]] IRIS_API std::expected<Instances, Error>
  try_read_all(const std::filesystem::path &path, const Params &params = {},
               const ReadOptions &options = {}) const;
  /// Read like read_all_text(), but return the Error instead of throwing
  /// it.
  [[nodiscard]] IRIS_API std::expected<Instances, Error>
  try_read_all_text(std::string_view text, std::string_view origin = "<input>",
                    const Params &params = {},
                    const ReadOptions &options = {}) const;

  /// Read every instance of the input file at `path` and return the index,
  /// key and first failed check of each in file order, which are not
  /// errors. Throws like read().
  [[nodiscard]] IRIS_API Catalog catalog(const std::filesystem::path &path,
                                         const Params &params = {},
                                         const ReadOptions &options = {}) const;
  /// Catalog the instances of the input `text` from `origin` like
  /// catalog().
  [[nodiscard]] IRIS_API Catalog catalog_text(
      std::string_view text, std::string_view origin = "<input>",
      const Params &params = {}, const ReadOptions &options = {}) const;
  /// Catalog like catalog(), but return a language error instead of
  /// throwing it.
  [[nodiscard]] IRIS_API std::expected<Catalog, Error>
  try_catalog(const std::filesystem::path &path, const Params &params = {},
              const ReadOptions &options = {}) const;
  /// Catalog like catalog_text(), but return the Error instead of throwing
  /// it.
  [[nodiscard]] IRIS_API std::expected<Catalog, Error>
  try_catalog_text(std::string_view text, std::string_view origin = "<input>",
                   const Params &params = {},
                   const ReadOptions &options = {}) const;

private:
  friend struct detail::SpecAccess;

  explicit Spec(std::shared_ptr<const detail::SpecImpl> impl);

  std::shared_ptr<const detail::SpecImpl> impl_;
};

} // namespace iris
