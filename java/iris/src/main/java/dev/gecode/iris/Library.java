package dev.gecode.iris;

import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Declaration;
import dev.gecode.iris.internal.syntax.LibraryParser;
import dev.gecode.iris.internal.syntax.Names;
import dev.gecode.iris.internal.syntax.Text;
import dev.gecode.iris.internal.syntax.Utf8;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.SequencedMap;
import org.jspecify.annotations.Nullable;

/**
 * A named table of constants, such as the limits of a solver, that a reader spec uses as {@code
 * Gecode.max_int}.
 *
 * <p>A library comes from a portable declaration, which every Iris implementation reads, or from
 * typed constants:
 *
 * {@snippet lang=java :
 * Library gecode = Library.of("Gecode").with("max_int", 2147483646);
 * Spec spec = Spec.parse(source, "jobs.iris", List.of(gecode));
 * }
 *
 * <p>The two are equivalent: {@link #declaration} gives the declaration of typed constants. A
 * library is immutable, so threads and reader specs can share it. {@link Spec#parse(byte[], String,
 * List)} registers it, and refuses {@code iris}, another reserved word or the name of an earlier
 * library as its name.
 */
public final class Library {
  private final Declaration declared;
  private final SequencedMap<String, Value> constants;

  private Library(Declaration declared) {
    this.declared = declared;
    var values = new LinkedHashMap<String, Value>();
    for (Declaration.Constant constant : declared.constants()) {
      values.put(constant.name().text(), value(constant.value()));
    }
    this.constants = Collections.unmodifiableSequencedMap(values);
  }

  private static Value value(Ast.Expression literal) {
    return switch (literal) {
      case Ast.IntLiteral ints -> new Value.IntValue(ints.value());
      case Ast.BigLiteral big -> new Value.BigIntValue(big.value());
      case Ast.FloatLiteral number -> new Value.FloatValue(number.value());
      case Ast.StringLiteral text -> new Value.StringValue(text.value());
      case Ast.BoolLiteral bool -> new Value.BoolValue(bool.value());
      default -> throw new IllegalStateException("no literal: " + literal);
    };
  }

  /**
   * Parses a declaration, whose errors name no origin.
   *
   * @param declaration the text of the declaration
   * @return the library
   * @throws IrisException if it is not a library declaration, or for its first constant with a
   *     reserved or repeated name or a literal that is not representable
   */
  public static Library parse(String declaration) {
    return parseText(declaration, null);
  }

  /**
   * Parses a declaration.
   *
   * @param declaration the text of the declaration
   * @param origin the name of the declaration in errors
   * @return the library
   * @throws IrisException if it is not a library declaration, or for its first constant with a
   *     reserved or repeated name or a literal that is not representable
   */
  public static Library parse(String declaration, String origin) {
    return parseText(declaration, origin);
  }

  /**
   * Parses a declaration.
   *
   * @param declaration the UTF-8 bytes of the declaration
   * @param origin the name of the declaration in errors
   * @return the library
   * @throws IrisException if it is not a library declaration, or for its first constant with a
   *     reserved or repeated name or a literal that is not representable
   */
  public static Library parse(byte[] declaration, String origin) {
    return parseBytes(declaration.clone(), origin);
  }

  private static Library parseText(String declaration, @Nullable String origin) {
    return parseBytes(Unicode.encodeSource(declaration, origin), origin);
  }

  private static Library parseBytes(byte[] declaration, @Nullable String origin) {
    Text text = new Text(declaration, origin);
    int invalid = Utf8.firstInvalid(declaration);
    if (invalid >= 0) {
      throw Unicode.invalidSource(
          text, invalid, invalid + Utf8.invalidLength(declaration, invalid, declaration.length));
    }
    return new Library(LibraryParser.parse(text));
  }

  /**
   * Makes a library without constants, to which {@code with} adds typed ones. Its origin is {@code
   * <library NAME>}.
   *
   * @param name the name before the dot, spelled as a name of the language
   * @return the library
   * @throws IrisException if {@code name} is not spelled as a name
   */
  public static Library of(String name) {
    if (!Names.isName(name)) {
      throw failure(ErrorCode.E_SOURCE_LIBRARY, "'" + name + "' cannot name a library");
    }
    return parse("library " + name + "\n", "<library " + name + ">");
  }

  /**
   * Adds an int constant.
   *
   * @param constant its name
   * @param value its value
   * @return this library with the constant, which leaves this object as it is
   * @throws IrisException if {@code constant} is not spelled as a name, reserved or already there
   */
  public Library with(String constant, long value) {
    return add(constant, Long.toString(value));
  }

  /**
   * Adds a bigint constant, whatever its size.
   *
   * @param constant its name
   * @param value its value
   * @return this library with the constant, which leaves this object as it is
   * @throws IrisException if {@code constant} is not spelled as a name, reserved or already there
   */
  public Library with(String constant, BigInteger value) {
    return add(constant, value + "n");
  }

  /**
   * Adds a float constant.
   *
   * @param constant its name
   * @param value its value
   * @return this library with the constant, which leaves this object as it is
   * @throws IrisException if {@code constant} is not spelled as a name, reserved or already there,
   *     or if {@code value} is not finite
   */
  public Library with(String constant, double value) {
    if (!Double.isFinite(value)) {
      throw failure(ErrorCode.E_LIBRARY_CONSTANT, "the float " + value + " is not finite");
    }
    StringBuilder literal = new StringBuilder();
    Json.number(literal, value);
    return add(constant, literal.toString());
  }

  /**
   * Adds a bool constant.
   *
   * @param constant its name
   * @param value its value
   * @return this library with the constant, which leaves this object as it is
   * @throws IrisException if {@code constant} is not spelled as a name, reserved or already there
   */
  public Library with(String constant, boolean value) {
    return add(constant, Boolean.toString(value));
  }

  /**
   * Adds a string constant.
   *
   * @param constant its name
   * @param value its value
   * @return this library with the constant, which leaves this object as it is
   * @throws IrisException if {@code constant} is not spelled as a name, reserved or already there
   * @throws IllegalArgumentException if {@code value} has an unpaired surrogate, which is not text
   */
  public Library with(String constant, String value) {
    Unicode.requireText(value);
    StringBuilder literal = new StringBuilder("\"");
    for (int k = 0; k < value.length(); k++) {
      char c = value.charAt(k);
      switch (c) {
        case '"' -> literal.append("\\\"");
        case '\\' -> literal.append("\\\\");
        case '\n' -> literal.append("\\n");
        case '\r' -> literal.append("\\r");
        case '\t' -> literal.append("\\t");
        default -> {
          if (c < 0x20) {
            literal.append("\\u{").append(Integer.toHexString(c)).append('}');
          } else {
            literal.append(c);
          }
        }
      }
    }
    return add(constant, literal.append('"').toString());
  }

  /** Adds the constant that {@code literal} spells to the text of the declaration. */
  private Library add(String constant, String literal) {
    if (!Names.isName(constant)) {
      throw failure(ErrorCode.E_LIBRARY_CONSTANT, "'" + constant + "' cannot name a constant");
    }
    String text = declaration();
    String separator = text.endsWith("\n") ? "" : "\n";
    return parseText(text + separator + "let " + constant + " = " + literal + "\n", origin());
  }

  private static IrisException failure(ErrorCode code, String message) {
    return new IrisException(new IrisError(code, message, null, null, null, null, List.of()));
  }

  /** {@return the name before the dot} */
  public String name() {
    return declared.name().text();
  }

  /**
   * {@return the constants in order, as an unmodifiable map: each an int, bigint, float, bool or
   * string value}
   */
  public SequencedMap<String, Value> constants() {
    return constants;
  }

  /** {@return the portable declaration, as it was parsed or for the typed constants} */
  public String declaration() {
    return new String(declared.text().bytes(), StandardCharsets.UTF_8);
  }

  /** {@return the name of the declaration in errors, or null if it has none} */
  public @Nullable String origin() {
    return declared.text().origin();
  }

  Declaration declared() {
    return declared;
  }
}
