#include <iris/spec.hpp>

#include "columns.hpp"
#include "diagnostics.hpp"
#include "execute.hpp"
#include "memory.hpp"
#include "numbers.hpp"
#include "plan.hpp"
#include "syntax.hpp"
#include "text.hpp"

#include <cerrno>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <system_error>
#include <utility>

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

/// Throw E-CALL-PARAMETER if `params` has a value: the reader spec declares
/// no parameters yet
void check_params(const Params &params) {
  if (params.size() > 0)
    throw Error(ErrorCode::CallParameter,
                "unknown parameter `" + std::string(params.name(0)) + '`');
}

} // namespace

Spec::Spec(std::shared_ptr<const detail::SpecImpl> impl)
    : impl_(std::move(impl)) {}

Spec Spec::parse(std::string_view text, std::string_view origin,
                 std::span<const Library> libraries,
                 std::pmr::memory_resource &memory) {
  const detail::MemoryScope scope(memory);
  // Float literals round to nearest whatever the caller's rounding mode
  const detail::NearestRounding rounding;
  const detail::Text spec{.origin = origin, .bytes = text};
  check_encoding(spec);
  const detail::SpecSyntax syntax = detail::parse_spec(spec);
  detail::Plan plan = detail::prepare(syntax, libraries, spec);
  return Spec(detail::make_shared<const detail::SpecImpl>(
      detail::SpecImpl{.memory = &memory,
                       .origin = detail::String(origin),
                       .source = detail::String(text),
                       .plan = std::move(plan)}));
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

Data Spec::read(const std::filesystem::path &path, const Params &params) const {
  const detail::MemoryScope scope(*impl_->memory);
  return read_text(read_file(path), origin_of(path), params);
}

Data Spec::read_text(std::string_view text, std::string_view origin,
                     const Params &params) const {
  const detail::MemoryScope scope(*impl_->memory);
  check_params(params);
  // Input floats and float arithmetic round to nearest
  const detail::NearestRounding rounding;
  const detail::Text input{.origin = origin, .bytes = text};
  detail::Columns columns = detail::execute(impl_->plan, impl_->text(), input);
  return detail::DataAccess::data(
      detail::make_shared<const detail::DataImpl>(std::move(columns)));
}

std::expected<Data, Error> Spec::try_read(const std::filesystem::path &path,
                                          const Params &params) const {
  const detail::MemoryScope scope(*impl_->memory);
  return try_read_text(read_file(path), origin_of(path), params);
}

std::expected<Data, Error> Spec::try_read_text(std::string_view text,
                                               std::string_view origin,
                                               const Params &params) const {
  try {
    return read_text(text, origin, params);
  } catch (const Error &error) {
    return std::unexpected(error);
  }
}

} // namespace iris
