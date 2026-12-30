package dev.gecode.iris;

import java.util.Optional;

/**
 * The registered code of a language error, as the Specification's draft registry in {@code
 * spec/1.0/errors.md} lists it, with the invariant each one reports.
 *
 * <p>A later language version can add codes, so a {@code switch} over them needs a default branch.
 */
public enum ErrorCode {
  /** Reader-spec bytes are not UTF-8. */
  E_SPEC_UTF8("E-SPEC-UTF8", ErrorClass.SOURCE),
  /** A source character is forbidden or unrecognized. */
  E_SOURCE_CHARACTER("E-SOURCE-CHARACTER", ErrorClass.SOURCE),
  /** A source string escape or closing quote is invalid. */
  E_SOURCE_STRING("E-SOURCE-STRING", ErrorClass.SOURCE),
  /**
   * A syntactically valid source numeric literal is unrepresentable, or the last index it implies
   * is.
   */
  E_SOURCE_NUMBER("E-SOURCE-NUMBER", ErrorClass.SOURCE),
  /** The outer source syntax is invalid. */
  E_SOURCE_SYNTAX("E-SOURCE-SYNTAX", ErrorClass.SOURCE),
  /** A decoded pattern or its capture syntax, or a decoded comment or stop prefix, is invalid. */
  E_SOURCE_PATTERN("E-SOURCE-PATTERN", ErrorClass.SOURCE),
  /** A reference is unbound or a declaration uses a reserved or discard name. */
  E_SOURCE_NAME("E-SOURCE-NAME", ErrorClass.SOURCE),
  /**
   * Two declarations conflict in one scope, a label spelling is ambiguous, or a comment or stop
   * prefix is repeated or overlaps another.
   */
  E_SOURCE_DUPLICATE("E-SOURCE-DUPLICATE", ErrorClass.SOURCE),
  /** An expression, reader, path or branch has an incompatible static type or schema. */
  E_SOURCE_TYPE("E-SOURCE-TYPE", ErrorClass.SOURCE),
  /** A well-formed construct occurs in a forbidden context. */
  E_SOURCE_CONTEXT("E-SOURCE-CONTEXT", ErrorClass.SOURCE),
  /** A host library namespace or member is missing, duplicated or reserved. */
  E_SOURCE_LIBRARY("E-SOURCE-LIBRARY", ErrorClass.SOURCE),
  /** A portable declaration is not library followed by literal constant declarations. */
  E_LIBRARY_SYNTAX("E-LIBRARY-SYNTAX", ErrorClass.SOURCE),
  /** A portable constant name conflicts or its literal is unrepresentable. */
  E_LIBRARY_CONSTANT("E-LIBRARY-CONSTANT", ErrorClass.SOURCE),
  /** The caller requested a language version the package does not implement. */
  E_CALL_VERSION("E-CALL-VERSION", ErrorClass.CALLER),
  /**
   * An argument is unknown, duplicated, missing, wrongly typed or outside its declared reader
   * domain.
   */
  E_CALL_PARAMETER("E-CALL-PARAMETER", ErrorClass.CALLER),
  /** The selector has the wrong type or selects a key when no key is declared. */
  E_CALL_SELECTOR("E-CALL-SELECTOR", ErrorClass.CALLER),
  /**
   * The file has no unique requested instance, including absent, missing and ambiguous selections.
   */
  E_CALL_SELECTION("E-CALL-SELECTION", ErrorClass.CALLER),
  /** The input line or stopped tail contains invalid UTF-8. */
  E_INPUT_UTF8("E-INPUT-UTF8", ErrorClass.INPUT),
  /** A required token or physical line is absent. */
  E_INPUT_MISSING("E-INPUT-MISSING", ErrorClass.INPUT),
  /** A complete input token is not a spelling accepted by its scalar conversion. */
  E_INPUT_TOKEN("E-INPUT-TOKEN", ErrorClass.INPUT),
  /** A valid numeric spelling cannot be represented, or an exact decimal would need rounding. */
  E_INPUT_OVERFLOW("E-INPUT-OVERFLOW", ErrorClass.INPUT),
  /** A converted input value is outside the declared domain. */
  E_INPUT_BOUNDS("E-INPUT-BOUNDS", ErrorClass.INPUT),
  /** A token or Unicode scalar is outside its vocabulary. */
  E_INPUT_SYMBOL("E-INPUT-SYMBOL", ErrorClass.INPUT),
  /** A required literal token or whole-line pattern does not match an available item. */
  E_INPUT_LITERAL("E-INPUT-LITERAL", ErrorClass.INPUT),
  /** Content remains when a bounded line or partly consumed line must end. */
  E_INPUT_LINE_EXTRA("E-INPUT-LINE-EXTRA", ErrorClass.INPUT),
  /** End of the bounded input arrives before a required scalar sentinel. */
  E_INPUT_SENTINEL("E-INPUT-SENTINEL", ErrorClass.INPUT),
  /** Disallowed input remains after the reader spec finishes. */
  E_TRAILING_INPUT("E-TRAILING-INPUT", ErrorClass.INPUT),
  /** A required section or blank delimiter is missing. */
  E_STRUCTURE_TERMINATOR("E-STRUCTURE-TERMINATOR", ErrorClass.STRUCTURE),
  /** An available section header or choice item matches no arm and has no fallback. */
  E_STRUCTURE_UNKNOWN("E-STRUCTURE-UNKNOWN", ErrorClass.STRUCTURE),
  /** A required sections arm has not occurred when sections close. */
  E_STRUCTURE_MISSING("E-STRUCTURE-MISSING", ErrorClass.STRUCTURE),
  /** A single sections arm occurs twice or after its default has settled. */
  E_STRUCTURE_REPEATED("E-STRUCTURE-REPEATED", ErrorClass.STRUCTURE),
  /** A dependent section header precedes its unsettled prerequisite. */
  E_STRUCTURE_ORDER("E-STRUCTURE-ORDER", ErrorClass.STRUCTURE),
  /** A dense or sparse input key is duplicate or outside its legal range. */
  E_STRUCTURE_KEY("E-STRUCTURE-KEY", ErrorClass.STRUCTURE),
  /** An instance or open repetition completes an iteration without advancing input. */
  E_NO_PROGRESS("E-NO-PROGRESS", ErrorClass.STRUCTURE),
  /** A run-time count, matrix dimension or logical length is negative or exceeds signed 64-bit. */
  E_EVAL_COUNT("E-EVAL-COUNT", ErrorClass.EVALUATION),
  /** An int subscript is outside the selected array. */
  E_EVAL_INDEX("E-EVAL-INDEX", ErrorClass.EVALUATION),
  /** An evaluated operation demands an absent optional value. */
  E_EVAL_ABSENT("E-EVAL-ABSENT", ErrorClass.EVALUATION),
  /** An evaluated int or float division, or int remainder, has a zero divisor. */
  E_EVAL_DIVISION("E-EVAL-DIVISION", ErrorClass.EVALUATION),
  /** Checked int arithmetic, adjustment or float-to-int conversion is unrepresentable. */
  E_EVAL_OVERFLOW("E-EVAL-OVERFLOW", ErrorClass.EVALUATION),
  /** Float arithmetic rounds to a nonfinite result. */
  E_EVAL_NONFINITE("E-EVAL-NONFINITE", ErrorClass.EVALUATION),
  /** An evaluated min or max has no elements. */
  E_EVAL_EMPTY("E-EVAL-EMPTY", ErrorClass.EVALUATION),
  /** A selected packed matrix layout requires a square matrix but dimensions differ. */
  E_EVAL_LAYOUT("E-EVAL-LAYOUT", ErrorClass.EVALUATION),
  /** A well-typed check condition evaluates to false. */
  E_CHECK_FAILED("E-CHECK-FAILED", ErrorClass.CHECK),
  /** A result schema is outside the dzn subset. */
  E_EXPORT_SCHEMA("E-EXPORT-SCHEMA", ErrorClass.EXPORT),
  /** An exported or generated MiniZinc name is reserved, invalid or collides. */
  E_EXPORT_NAME("E-EXPORT-NAME", ErrorClass.EXPORT),
  /** An exported string holds NUL, which a MiniZinc string cannot. */
  E_EXPORT_VALUE("E-EXPORT-VALUE", ErrorClass.EXPORT);

  private final String text;
  private final ErrorClass errorClass;

  ErrorCode(String text, ErrorClass errorClass) {
    this.text = text;
    this.errorClass = errorClass;
  }

  /** {@return the spelling of the code in error documents, such as {@code "E-INPUT-TOKEN"}} */
  public String text() {
    return text;
  }

  /** {@return the spelling of the code in error documents, as {@link #text} gives it} */
  @Override
  public String toString() {
    return text;
  }

  /** {@return the class the registry gives the code} */
  public ErrorClass errorClass() {
    return errorClass;
  }

  /**
   * Returns the code spelled {@code text}.
   *
   * @param text the spelling of a code, such as {@code "E-INPUT-TOKEN"}
   * @return the code, or empty if the registry has no such code
   */
  public static Optional<ErrorCode> of(String text) {
    for (ErrorCode code : values()) {
      if (code.text.equals(text)) {
        return Optional.of(code);
      }
    }
    return Optional.empty();
  }
}
