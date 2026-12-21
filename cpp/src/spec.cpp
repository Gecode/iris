#include <iris/spec.hpp>

#include "collect.hpp"
#include "columns.hpp"
#include "diagnostics.hpp"
#include "execute.hpp"
#include "memory.hpp"
#include "numbers.hpp"
#include "plan.hpp"
#include "spec_access.hpp"
#include "syntax.hpp"
#include "text.hpp"

#include <algorithm>
#include <cerrno>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <filesystem>
#include <iterator>
#include <memory>
#include <optional>
#include <source_location>
#include <span>
#include <string>
#include <string_view>
#include <system_error>
#include <utility>
#include <vector>

#ifdef _WIN32
#include <share.h>
#endif

namespace iris {

namespace detail {

/// A prepared reader spec, with the text that its errors show
struct SpecImpl {
  std::pmr::memory_resource *memory;
  String origin;
  String source;
  Plan plan;
  /// The call sites of the statements of a built reader spec, by start
  Seq<CallSite> call_sites{};

  /// `error`, with the call site of the statement it belongs to when the
  /// spec was built
  [[nodiscard]] Error located(const Error &error) const {
    if (call_sites.empty() || !error.spec_span() || error.call_site())
      return error;
    const std::source_location *site =
        call_site_at(call_sites, error.spec_span()->start);
    return (site == nullptr) ? error : ErrorAccess::located(error, *site);
  }

  [[nodiscard]] Text text() const {
    return {.origin = origin, .bytes = source};
  }
};

} // namespace detail

namespace {

/// Throw E-SPEC-UTF8 at the first invalid sequence of `spec`, and
/// E-SOURCE-CHARACTER at its first NUL (spec/1.0/reading.md, source)
void check_encoding(const detail::Text &spec) {
  if (const std::optional<std::size_t> bad =
          detail::find_invalid_utf8(spec.bytes)) {
    const std::size_t size =
        detail::decode_character(spec.bytes.substr(*bad)).size;
    throw detail::source_error(ErrorCode::SpecUtf8,
                               "the reader spec is not valid UTF-8", spec,
                               {*bad, *bad + size});
  }
  if (const std::size_t nul = spec.bytes.find('\0');
      nul != std::string_view::npos)
    throw detail::source_error(ErrorCode::SourceCharacter,
                               "a reader spec cannot contain NUL", spec,
                               {nul, nul + 1});
}

/// Return the bytes of the file at `path`; throws std::system_error if it
/// cannot be read
///
/// The C library opens the file, without a buffer, so that the bytes are
/// the only memory a read takes besides the FILE. A file that fills the
/// first chunk sizes the string for the file's size and one more chunk, so that
/// it is allocated once more rather than grown by doubling, as the copies
/// may count in the process's peak memory after they are freed (see
/// Performance in the README). A shorter file needs no size, and saves the
/// call that finds it.
detail::String read_file(const std::filesystem::path &path) {
  const auto fail = [&path](std::string_view what) {
    throw std::system_error(errno, std::generic_category(),
                            std::string(what) + ' ' + path.string());
  };
#ifdef _WIN32
  // _wfsopen, as MSVC deprecates _wfopen, and _wfopen_s denies other
  // readers of the file.
  std::FILE *file = _wfsopen(path.c_str(), L"rb", _SH_DENYNO);
#else
  std::FILE *file = std::fopen(path.c_str(), "rb");
#endif
  if (file == nullptr)
    fail("cannot open");
  const std::unique_ptr<std::FILE, int (*)(std::FILE *)> closer(file,
                                                                &std::fclose);
  std::setvbuf(file, nullptr, _IONBF, 0);
  static constexpr std::size_t chunk = std::size_t{1} << 16;
  detail::String bytes;
  for (;;) {
    const std::size_t old_size = bytes.size();
    if (old_size == chunk) {
      // The size is a hint: the loop reads to the end of the file however
      // long it is, and a file without a size, such as a pipe, grows as it
      // is read
      std::error_code size_error;
      const std::uintmax_t size = std::filesystem::file_size(path, size_error);
      if (!size_error && (size <= bytes.max_size() - chunk))
        bytes.reserve(static_cast<std::size_t>(size) + chunk);
    }
    bytes.resize(old_size + chunk);
    const std::size_t n = std::fread(bytes.data() + old_size, 1, chunk, file);
    bytes.resize(old_size + n);
    if (n < chunk)
      break;
  }
  if (std::ferror(file) != 0)
    fail("cannot read");
  return bytes;
}

/// Return `path` as the origin of its text in errors
detail::String origin_of(const std::filesystem::path &path) {
  return path.string<char, std::char_traits<char>, detail::Allocator<char>>(
      detail::Allocator<char>());
}

/// Throw E-CALL-PARAMETER for the first name of `params` that the reader
/// spec of `plan` declares no parameter of
void admit(const detail::Plan &plan, const Params &params) {
  for (std::size_t i = 0; i < params.size(); i++) {
    const std::string_view name = params.name(i);
    if (std::ranges::find(plan.params, name) == plan.params.end())
      throw Error(ErrorCode::CallParameter,
                  "the reader spec has no parameter `" + std::string(name) +
                      '`');
  }
}

/// Throw E-CALL-SELECTOR unless the reader spec of `plan` has an instance
/// key of the kind of the key `selector` selects by, if it selects by one
void admit(const detail::Plan &plan, const Selector &selector) {
  const InstanceKey *key = selector.instance_key();
  if (key == nullptr)
    return;
  if (!plan.instances || !plan.instances->key)
    throw Error(ErrorCode::CallSelector,
                "the reader spec declares no instance key to select by");
  if (key->kind() == plan.instances->key_kind)
    return;
  throw Error(ErrorCode::CallSelector,
              (key->kind() == Kind::Int)
                  ? "the instance key is a string, not an int"
                  : "the instance key is an int, not a string");
}

/// Hands instances on to another sink, with the call sites of a built
/// reader spec in their rejections
class LocatingSink final : public detail::Sink {
public:
  LocatingSink(const detail::SpecImpl &impl, detail::Sink &sink)
      : impl_(impl), sink_(sink) {}

  void accept(std::size_t index, std::optional<InstanceKey> key,
              std::optional<Error> rejection,
              const detail::Columns &columns) override {
    if (rejection)
      rejection = impl_.located(*rejection);
    sink_.accept(index, std::move(key), std::move(rejection), columns);
  }
  void accept_whole(detail::Columns columns) override {
    sink_.accept_whole(std::move(columns));
  }

private:
  const detail::SpecImpl &impl_;
  detail::Sink &sink_;
};

/// Read the input `text` from `origin` with the spec `impl` within the
/// limits of `options`, handing each instance to `sink`, once the call is
/// admitted: `params`, and `selector` if there is one
void run(const detail::SpecImpl &impl, std::string_view text,
         std::string_view origin, const Params &params,
         const Selector *selector, const ReadOptions &options,
         detail::Sink &sink) {
  admit(impl.plan, params);
  if (selector != nullptr)
    admit(impl.plan, *selector);
  // Input floats and float arithmetic round to nearest
  const detail::NearestRounding rounding;
  const detail::Text input{.origin = origin, .bytes = text};
  if (impl.call_sites.empty()) {
    detail::execute(impl.plan, impl.text(), input, params, options, sink);
    return;
  }
  LocatingSink located(impl, sink);
  try {
    detail::execute(impl.plan, impl.text(), input, params, options, located);
  } catch (const Error &error) {
    throw impl.located(error);
  }
}

/// Prepare the reader spec `text` from `origin` with `libraries`, keeping
/// `call_sites`
std::shared_ptr<const detail::SpecImpl>
prepare_spec(std::string_view text, std::string_view origin,
             std::span<const Library> libraries,
             std::pmr::memory_resource &memory,
             std::span<const detail::CallSite> call_sites) {
  const detail::MemoryScope scope(memory);
  // Float literals round to nearest whatever the caller's rounding mode
  const detail::NearestRounding rounding;
  const detail::Text spec{.origin = origin, .bytes = text};
  check_encoding(spec);
  const detail::SpecSyntax syntax = detail::parse_spec(spec);
  detail::Plan plan = detail::prepare(syntax, libraries, spec);
  return detail::make_shared<const detail::SpecImpl>(detail::SpecImpl{
      .memory = &memory,
      .origin = detail::String(origin),
      .source = detail::String(text),
      .plan = std::move(plan),
      .call_sites =
          detail::Seq<detail::CallSite>(call_sites.begin(), call_sites.end())});
}

/// Return what `operation` returns, or the Error it throws
template <class Operation>
auto attempt(Operation operation)
    -> std::expected<decltype(operation()), Error> {
  try {
    return operation();
  } catch (const Error &error) {
    return std::unexpected(error);
  }
}

} // namespace

Spec::Spec(std::shared_ptr<const detail::SpecImpl> impl)
    : impl_(std::move(impl)) {}

Spec Spec::parse(std::string_view text, std::string_view origin,
                 std::span<const Library> libraries,
                 std::pmr::memory_resource &memory) {
  return Spec(prepare_spec(text, origin, libraries, memory, {}));
}

std::expected<Spec, Error> Spec::try_parse(std::string_view text,
                                           std::string_view origin,
                                           std::span<const Library> libraries,
                                           std::pmr::memory_resource &memory) {
  try {
    return parse(text, origin, libraries, memory);
  } catch (const Error &error) {
    return std::unexpected(error);
  }
}

Spec Spec::load(const std::filesystem::path &path,
                std::span<const Library> libraries,
                std::pmr::memory_resource &memory) {
  const detail::MemoryScope scope(memory);
  return parse(read_file(path), origin_of(path), libraries, memory);
}

std::expected<Spec, Error> Spec::try_load(const std::filesystem::path &path,
                                          std::span<const Library> libraries,
                                          std::pmr::memory_resource &memory) {
  const detail::MemoryScope scope(memory);
  return try_parse(read_file(path), origin_of(path), libraries, memory);
}

std::string_view Spec::name() const {
  return impl_->plan.format ? std::string_view(*impl_->plan.format)
                            : std::string_view();
}

Schema Spec::schema() const {
  return detail::DataAccess::schema(impl_->plan.schema.get(), 0);
}

std::optional<Kind> Spec::key_kind() const {
  const std::optional<detail::PlanInstances> &instances = impl_->plan.instances;
  if (!instances || !instances->key)
    return std::nullopt;
  return instances->key_kind;
}

Data Spec::read(const std::filesystem::path &path, const Params &params,
                const ReadOptions &options) const {
  const detail::MemoryScope scope(*impl_->memory);
  return read_text(read_file(path), origin_of(path), params, options);
}

Data Spec::read(const std::filesystem::path &path, const Selector &selector,
                const Params &params, const ReadOptions &options) const {
  const detail::MemoryScope scope(*impl_->memory);
  return read_text(read_file(path), selector, origin_of(path), params, options);
}

Data Spec::read_text(std::string_view text, std::string_view origin,
                     const Params &params, const ReadOptions &options) const {
  const detail::MemoryScope scope(*impl_->memory);
  detail::SelectingSink sink(nullptr);
  run(*impl_, text, origin, params, nullptr, options, sink);
  return sink.finish();
}

Data Spec::read_text(std::string_view text, const Selector &selector,
                     std::string_view origin, const Params &params,
                     const ReadOptions &options) const {
  const detail::MemoryScope scope(*impl_->memory);
  detail::SelectingSink sink(&selector);
  run(*impl_, text, origin, params, &selector, options, sink);
  return sink.finish();
}

std::expected<Data, Error> Spec::try_read(const std::filesystem::path &path,
                                          const Params &params,
                                          const ReadOptions &options) const {
  const detail::MemoryScope scope(*impl_->memory);
  return try_read_text(read_file(path), origin_of(path), params, options);
}

std::expected<Data, Error> Spec::try_read(const std::filesystem::path &path,
                                          const Selector &selector,
                                          const Params &params,
                                          const ReadOptions &options) const {
  const detail::MemoryScope scope(*impl_->memory);
  return try_read_text(read_file(path), selector, origin_of(path), params,
                       options);
}

std::expected<Data, Error>
Spec::try_read_text(std::string_view text, std::string_view origin,
                    const Params &params, const ReadOptions &options) const {
  return attempt([&] { return read_text(text, origin, params, options); });
}

std::expected<Data, Error>
Spec::try_read_text(std::string_view text, const Selector &selector,
                    std::string_view origin, const Params &params,
                    const ReadOptions &options) const {
  return attempt(
      [&] { return read_text(text, selector, origin, params, options); });
}

Instances Spec::read_all(const std::filesystem::path &path,
                         const Params &params,
                         const ReadOptions &options) const {
  const detail::MemoryScope scope(*impl_->memory);
  return read_all_text(read_file(path), origin_of(path), params, options);
}

Instances Spec::read_all_text(std::string_view text, std::string_view origin,
                              const Params &params,
                              const ReadOptions &options) const {
  const detail::MemoryScope scope(*impl_->memory);
  detail::CollectingSink sink(impl_->plan.schema);
  run(*impl_, text, origin, params, nullptr, options, sink);
  return sink.finish();
}

std::expected<Instances, Error>
Spec::try_read_all(const std::filesystem::path &path, const Params &params,
                   const ReadOptions &options) const {
  const detail::MemoryScope scope(*impl_->memory);
  return try_read_all_text(read_file(path), origin_of(path), params, options);
}

std::expected<Instances, Error>
Spec::try_read_all_text(std::string_view text, std::string_view origin,
                        const Params &params,
                        const ReadOptions &options) const {
  return attempt([&] { return read_all_text(text, origin, params, options); });
}

Catalog Spec::catalog(const std::filesystem::path &path, const Params &params,
                      const ReadOptions &options) const {
  const detail::MemoryScope scope(*impl_->memory);
  return catalog_text(read_file(path), origin_of(path), params, options);
}

Catalog Spec::catalog_text(std::string_view text, std::string_view origin,
                           const Params &params,
                           const ReadOptions &options) const {
  const detail::MemoryScope scope(*impl_->memory);
  detail::CatalogingSink sink;
  run(*impl_, text, origin, params, nullptr, options, sink);
  return sink.finish();
}

std::expected<Catalog, Error>
Spec::try_catalog(const std::filesystem::path &path, const Params &params,
                  const ReadOptions &options) const {
  const detail::MemoryScope scope(*impl_->memory);
  return try_catalog_text(read_file(path), origin_of(path), params, options);
}

std::expected<Catalog, Error>
Spec::try_catalog_text(std::string_view text, std::string_view origin,
                       const Params &params, const ReadOptions &options) const {
  return attempt([&] { return catalog_text(text, origin, params, options); });
}

namespace detail {

const std::source_location *call_site_at(std::span<const CallSite> call_sites,
                                         std::size_t offset) {
  const auto after = std::ranges::upper_bound(
      call_sites, offset, {}, [](const CallSite &site) { return site.start; });
  if (after == call_sites.begin())
    return nullptr;
  return &std::prev(after)->site;
}

Spec SpecAccess::parse(std::string_view text, std::string_view origin,
                       std::span<const Library> libraries,
                       const std::vector<CallSite> &call_sites) {
  try {
    return Spec(prepare_spec(text, origin, libraries,
                             *std::pmr::get_default_resource(), call_sites));
  } catch (const Error &error) {
    if (!error.spec_span())
      throw;
    const std::source_location *site =
        call_site_at(call_sites, error.spec_span()->start);
    if (site == nullptr)
      throw;
    throw ErrorAccess::located(error, *site);
  }
}

} // namespace detail

} // namespace iris
