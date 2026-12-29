#pragma once

#include <iris/export.hpp>

#include <cstddef>
#include <optional>
#include <source_location>
#include <stdexcept>
#include <string>
#include <string_view>
#include <variant>
#include <vector>

namespace iris {

namespace detail {
struct ErrorAccess;
} // namespace detail

/// A code of the Iris 1.0 error registry (spec/1.0/errors.md)
enum class ErrorCode {
  SpecUtf8,            ///< `E-SPEC-UTF8`
  SourceCharacter,     ///< `E-SOURCE-CHARACTER`
  SourceString,        ///< `E-SOURCE-STRING`
  SourceNumber,        ///< `E-SOURCE-NUMBER`
  SourceSyntax,        ///< `E-SOURCE-SYNTAX`
  SourcePattern,       ///< `E-SOURCE-PATTERN`
  SourceName,          ///< `E-SOURCE-NAME`
  SourceDuplicate,     ///< `E-SOURCE-DUPLICATE`
  SourceType,          ///< `E-SOURCE-TYPE`
  SourceContext,       ///< `E-SOURCE-CONTEXT`
  SourceLibrary,       ///< `E-SOURCE-LIBRARY`
  LibrarySyntax,       ///< `E-LIBRARY-SYNTAX`
  LibraryConstant,     ///< `E-LIBRARY-CONSTANT`
  CallVersion,         ///< `E-CALL-VERSION`
  CallParameter,       ///< `E-CALL-PARAMETER`
  CallSelector,        ///< `E-CALL-SELECTOR`
  CallSelection,       ///< `E-CALL-SELECTION`
  InputUtf8,           ///< `E-INPUT-UTF8`
  InputMissing,        ///< `E-INPUT-MISSING`
  InputToken,          ///< `E-INPUT-TOKEN`
  InputOverflow,       ///< `E-INPUT-OVERFLOW`
  InputBounds,         ///< `E-INPUT-BOUNDS`
  InputSymbol,         ///< `E-INPUT-SYMBOL`
  InputLiteral,        ///< `E-INPUT-LITERAL`
  InputLineExtra,      ///< `E-INPUT-LINE-EXTRA`
  InputSentinel,       ///< `E-INPUT-SENTINEL`
  TrailingInput,       ///< `E-TRAILING-INPUT`
  StructureTerminator, ///< `E-STRUCTURE-TERMINATOR`
  StructureUnknown,    ///< `E-STRUCTURE-UNKNOWN`
  StructureMissing,    ///< `E-STRUCTURE-MISSING`
  StructureRepeated,   ///< `E-STRUCTURE-REPEATED`
  StructureOrder,      ///< `E-STRUCTURE-ORDER`
  StructureKey,        ///< `E-STRUCTURE-KEY`
  NoProgress,          ///< `E-NO-PROGRESS`
  EvalCount,           ///< `E-EVAL-COUNT`
  EvalIndex,           ///< `E-EVAL-INDEX`
  EvalAbsent,          ///< `E-EVAL-ABSENT`
  EvalDivision,        ///< `E-EVAL-DIVISION`
  EvalOverflow,        ///< `E-EVAL-OVERFLOW`
  EvalNonfinite,       ///< `E-EVAL-NONFINITE`
  EvalEmpty,           ///< `E-EVAL-EMPTY`
  EvalLayout,          ///< `E-EVAL-LAYOUT`
  CheckFailed,         ///< `E-CHECK-FAILED`
  ExportSchema,        ///< `E-EXPORT-SCHEMA`
  ExportName,          ///< `E-EXPORT-NAME`
  ExportValue,         ///< `E-EXPORT-VALUE`
};

/// The class of an error code, which says what the error stops
enum class ErrorClass {
  Source,     ///< The reader spec or a library cannot be prepared
  Caller,     ///< The request of the caller cannot be served
  Input,      ///< The input does not match the reader spec
  Structure,  ///< The input's sections, keys or repetitions do not fit
  Evaluation, ///< An expression cannot be evaluated
  Check,      ///< A check is false
  Export,     ///< The data cannot be exported
};

/// Return the registry spelling of `code`, such as `E-SOURCE-SYNTAX`
IRIS_API std::string_view code_name(ErrorCode code);

/// Return the registered class of `code`
IRIS_API ErrorClass class_of(ErrorCode code);

/// Return the spelling of `error_class` in error documents, such as `source`
IRIS_API std::string_view class_name(ErrorClass error_class);

/**
 * A half-open range of bytes in a reader spec or an input
 *
 * Offsets count bytes from 0 in the original text, before a byte order mark
 * is removed or line breaks are handled. The line and column of the start
 * count from 1, and the column counts bytes. A missing token has an empty
 * span at the end of its line or of the input.
 */
struct Span {
  /// The name of the reader spec or input
  std::string origin;
  /// The offset of the first byte
  std::size_t start = 0;
  /// The offset after the last byte
  std::size_t end = 0;
  /// The line of the start
  std::size_t line = 1;
  /// The column of the start
  std::size_t column = 1;

  /// Compare all members
  friend bool operator==(const Span &, const Span &) = default;
};

/// A step of a path into a result: a field name or a zero-based index
using PathElement = std::variant<std::string, std::size_t>;

/// A path into a result, from the root record; empty for the root itself
using Path = std::vector<PathElement>;

/// A value that explains an error: its path and where it was read
struct Witness {
  /// The path of the value
  Path path;
  /// Where the value was read, if it was read from the input
  std::optional<Span> input_span;

  /// Compare all members
  friend bool operator==(const Witness &, const Witness &) = default;
};

/// The members of an Error besides its code and message, each absent unless
/// the error has it
struct ErrorDetails {
  /// The responsible part of the reader spec
  std::optional<Span> spec_span = std::nullopt;
  /// The responsible part of the input
  std::optional<Span> input_span = std::nullopt;
  /// The path of the value the error concerns
  std::optional<Path> path = std::nullopt;
  /// The zero-based index of the instance the error happened in
  std::optional<std::size_t> instance = std::nullopt;
  /// Further values that explain the error, outermost first
  std::vector<Witness> context{};
  /// The host code that wrote the responsible statement, when a spec
  /// builder (iris/build.hpp) built the reader spec
  std::optional<std::source_location> call_site = std::nullopt;
};

/**
 * A language error with the members of the canonical error document
 * (spec/1.0/errors.md)
 *
 * `what()` renders a diagnostic for people: it starts with
 * `origin:line:column: message [CODE]` at the input span, or else at the
 * reader-spec span, and goes on with an excerpt of the line and a caret
 * under the column when the library still has the text. Its wording is not
 * a contract.
 */
class IRIS_EXCEPTION Error : public std::runtime_error {
public:
  /// An error with the code `code`, the message `message` and the members
  /// `details`
  IRIS_API Error(ErrorCode code, std::string message,
                 ErrorDetails details = {});

  /// Return the error code
  [[nodiscard]] ErrorCode code() const { return code_; }
  /// Return the class of the error code
  [[nodiscard]] ErrorClass error_class() const { return class_of(code_); }
  /// Return the message, without a location
  [[nodiscard]] const std::string &message() const { return message_; }
  /// Return the responsible part of the reader spec, if one applies
  [[nodiscard]] const std::optional<Span> &spec_span() const {
    return details_.spec_span;
  }
  /// Return the responsible part of the input, if one applies
  [[nodiscard]] const std::optional<Span> &input_span() const {
    return details_.input_span;
  }
  /// Return the path of the value the error concerns, if one applies; an
  /// empty path is the root
  [[nodiscard]] const std::optional<Path> &path() const {
    return details_.path;
  }
  /// Return the zero-based index of the instance the error happened in, if
  /// it happened in one
  [[nodiscard]] const std::optional<std::size_t> &instance() const {
    return details_.instance;
  }
  /// Return the further values that explain the error, outermost first
  [[nodiscard]] const std::vector<Witness> &context() const {
    return details_.context;
  }
  /// Return the host code that wrote the statement the error belongs to,
  /// when a spec builder built the reader spec: the statement that holds the
  /// start of spec_span(). Error documents never include it.
  [[nodiscard]] const std::optional<std::source_location> &call_site() const {
    return details_.call_site;
  }
  /// Return the canonical error document (spec/1.0/errors.md, structured
  /// errors) without a trailing newline: the code, class, message, spans,
  /// path, instance and context, each null or empty when absent. Bytes of
  /// an origin, message or path name that are not UTF-8 become U+FFFD. The
  /// call site is never part of it.
  [[nodiscard]] IRIS_API std::string canonical_json() const;

private:
  friend struct detail::ErrorAccess;

  /// An error whose what() is `diagnostic`, which may be made from
  /// `message` and `details` before they move into the error
  Error(ErrorCode code, std::string &&message, ErrorDetails &&details,
        const std::string &diagnostic);

  ErrorCode code_;
  std::string message_;
  ErrorDetails details_;
};

/**
 * A read stopped by the implementation's maximum of work or nesting, or by
 * the caller's maximum of work, ReadOptions::max_work
 *
 * It yields no result and says nothing about whether the input is valid, so
 * it is not a language Error (spec/1.0/operations.md, resource limits).
 */
class IRIS_EXCEPTION ResourceStop : public std::runtime_error {
public:
  using std::runtime_error::runtime_error;
};

} // namespace iris
