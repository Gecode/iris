#include <iris/error.hpp>

#include "diagnostics.hpp"

#include <utility>

namespace iris {

namespace {

/// The spelling and class of an error code
struct Registered {
  std::string_view name;
  ErrorClass error_class;
};

/// Return the registry entry of `code` (spec/1.0/errors.md)
Registered registered(ErrorCode code) {
  switch (code) {
  case ErrorCode::SpecUtf8:
    return {.name = "E-SPEC-UTF8", .error_class = ErrorClass::Source};
  case ErrorCode::SourceCharacter:
    return {.name = "E-SOURCE-CHARACTER", .error_class = ErrorClass::Source};
  case ErrorCode::SourceString:
    return {.name = "E-SOURCE-STRING", .error_class = ErrorClass::Source};
  case ErrorCode::SourceNumber:
    return {.name = "E-SOURCE-NUMBER", .error_class = ErrorClass::Source};
  case ErrorCode::SourceSyntax:
    return {.name = "E-SOURCE-SYNTAX", .error_class = ErrorClass::Source};
  case ErrorCode::SourcePattern:
    return {.name = "E-SOURCE-PATTERN", .error_class = ErrorClass::Source};
  case ErrorCode::SourceName:
    return {.name = "E-SOURCE-NAME", .error_class = ErrorClass::Source};
  case ErrorCode::SourceDuplicate:
    return {.name = "E-SOURCE-DUPLICATE", .error_class = ErrorClass::Source};
  case ErrorCode::SourceType:
    return {.name = "E-SOURCE-TYPE", .error_class = ErrorClass::Source};
  case ErrorCode::SourceContext:
    return {.name = "E-SOURCE-CONTEXT", .error_class = ErrorClass::Source};
  case ErrorCode::SourceLibrary:
    return {.name = "E-SOURCE-LIBRARY", .error_class = ErrorClass::Source};
  case ErrorCode::LibrarySyntax:
    return {.name = "E-LIBRARY-SYNTAX", .error_class = ErrorClass::Source};
  case ErrorCode::LibraryConstant:
    return {.name = "E-LIBRARY-CONSTANT", .error_class = ErrorClass::Source};
  case ErrorCode::CallVersion:
    return {.name = "E-CALL-VERSION", .error_class = ErrorClass::Caller};
  case ErrorCode::CallParameter:
    return {.name = "E-CALL-PARAMETER", .error_class = ErrorClass::Caller};
  case ErrorCode::CallSelector:
    return {.name = "E-CALL-SELECTOR", .error_class = ErrorClass::Caller};
  case ErrorCode::CallSelection:
    return {.name = "E-CALL-SELECTION", .error_class = ErrorClass::Caller};
  case ErrorCode::InputUtf8:
    return {.name = "E-INPUT-UTF8", .error_class = ErrorClass::Input};
  case ErrorCode::InputMissing:
    return {.name = "E-INPUT-MISSING", .error_class = ErrorClass::Input};
  case ErrorCode::InputToken:
    return {.name = "E-INPUT-TOKEN", .error_class = ErrorClass::Input};
  case ErrorCode::InputOverflow:
    return {.name = "E-INPUT-OVERFLOW", .error_class = ErrorClass::Input};
  case ErrorCode::InputBounds:
    return {.name = "E-INPUT-BOUNDS", .error_class = ErrorClass::Input};
  case ErrorCode::InputSymbol:
    return {.name = "E-INPUT-SYMBOL", .error_class = ErrorClass::Input};
  case ErrorCode::InputLiteral:
    return {.name = "E-INPUT-LITERAL", .error_class = ErrorClass::Input};
  case ErrorCode::InputLineExtra:
    return {.name = "E-INPUT-LINE-EXTRA", .error_class = ErrorClass::Input};
  case ErrorCode::InputSentinel:
    return {.name = "E-INPUT-SENTINEL", .error_class = ErrorClass::Input};
  case ErrorCode::TrailingInput:
    return {.name = "E-TRAILING-INPUT", .error_class = ErrorClass::Input};
  case ErrorCode::StructureTerminator:
    return {.name = "E-STRUCTURE-TERMINATOR",
            .error_class = ErrorClass::Structure};
  case ErrorCode::StructureUnknown:
    return {.name = "E-STRUCTURE-UNKNOWN",
            .error_class = ErrorClass::Structure};
  case ErrorCode::StructureMissing:
    return {.name = "E-STRUCTURE-MISSING",
            .error_class = ErrorClass::Structure};
  case ErrorCode::StructureRepeated:
    return {.name = "E-STRUCTURE-REPEATED",
            .error_class = ErrorClass::Structure};
  case ErrorCode::StructureOrder:
    return {.name = "E-STRUCTURE-ORDER", .error_class = ErrorClass::Structure};
  case ErrorCode::StructureKey:
    return {.name = "E-STRUCTURE-KEY", .error_class = ErrorClass::Structure};
  case ErrorCode::NoProgress:
    return {.name = "E-NO-PROGRESS", .error_class = ErrorClass::Structure};
  case ErrorCode::EvalCount:
    return {.name = "E-EVAL-COUNT", .error_class = ErrorClass::Evaluation};
  case ErrorCode::EvalIndex:
    return {.name = "E-EVAL-INDEX", .error_class = ErrorClass::Evaluation};
  case ErrorCode::EvalAbsent:
    return {.name = "E-EVAL-ABSENT", .error_class = ErrorClass::Evaluation};
  case ErrorCode::EvalDivision:
    return {.name = "E-EVAL-DIVISION", .error_class = ErrorClass::Evaluation};
  case ErrorCode::EvalOverflow:
    return {.name = "E-EVAL-OVERFLOW", .error_class = ErrorClass::Evaluation};
  case ErrorCode::EvalNonfinite:
    return {.name = "E-EVAL-NONFINITE", .error_class = ErrorClass::Evaluation};
  case ErrorCode::EvalEmpty:
    return {.name = "E-EVAL-EMPTY", .error_class = ErrorClass::Evaluation};
  case ErrorCode::EvalLayout:
    return {.name = "E-EVAL-LAYOUT", .error_class = ErrorClass::Evaluation};
  case ErrorCode::CheckFailed:
    return {.name = "E-CHECK-FAILED", .error_class = ErrorClass::Check};
  case ErrorCode::ExportSchema:
    return {.name = "E-EXPORT-SCHEMA", .error_class = ErrorClass::Export};
  case ErrorCode::ExportName:
    return {.name = "E-EXPORT-NAME", .error_class = ErrorClass::Export};
  case ErrorCode::ExportValue:
    return {.name = "E-EXPORT-VALUE", .error_class = ErrorClass::Export};
  }
  std::unreachable();
}

} // namespace

std::string_view code_name(ErrorCode code) { return registered(code).name; }

ErrorClass class_of(ErrorCode code) { return registered(code).error_class; }

std::string_view class_name(ErrorClass error_class) {
  switch (error_class) {
  case ErrorClass::Source:
    return "source";
  case ErrorClass::Caller:
    return "caller";
  case ErrorClass::Input:
    return "input";
  case ErrorClass::Structure:
    return "structure";
  case ErrorClass::Evaluation:
    return "evaluation";
  case ErrorClass::Check:
    return "check";
  case ErrorClass::Export:
    return "export";
  }
  std::unreachable();
}

Error::Error(ErrorCode code, std::string message, ErrorDetails details)
    : Error(code, std::move(message), std::move(details),
            detail::diagnostic(code, message, details, std::nullopt)) {}

Error::Error(ErrorCode code, std::string &&message, ErrorDetails &&details,
             const std::string &diagnostic)
    : std::runtime_error(diagnostic), code_(code), message_(std::move(message)),
      details_(std::move(details)) {}

} // namespace iris
