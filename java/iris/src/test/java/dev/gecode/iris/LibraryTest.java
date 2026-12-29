package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_16;
import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.math.BigInteger;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/** Library declarations, their typed form and their registration with a reader spec. */
class LibraryTest {
  private static final BigInteger HUGE = BigInteger.TWO.pow(200).negate();

  private static final Library TYPED =
      Library.of("L")
          .with("low", Long.MIN_VALUE)
          .with("high", Long.MAX_VALUE)
          .with("huge", HUGE)
          .with("nothing", BigInteger.ZERO)
          .with("large", 1e300)
          .with("least", Double.MIN_VALUE)
          .with("zero", -0.0)
          .with("text", "\"\\\n\r\t\0\u001fåé😀")
          .with("on", true);

  private static IrisError error(String declaration) {
    return assertThrows(IrisException.class, () -> Library.parse(declaration, "l")).error();
  }

  private static IrisError specError(String spec, Library... libraries) {
    return assertThrows(IrisException.class, () -> Spec.parse(spec, "s", List.of(libraries)))
        .error();
  }

  @Test
  void aTypedConstantReadsBackFromTheDeclaration() {
    Library portable = Library.parse(TYPED.declaration());
    assertEquals(TYPED.constants(), portable.constants());
    assertEquals("L", portable.name());
    assertEquals(new Value.BigIntValue(HUGE), portable.constants().get("huge"));
    assertEquals(new Value.FloatValue(-0.0), portable.constants().get("zero"));
    assertEquals(new Value.StringValue("\"\\\n\r\t\0\u001fåé😀"), portable.constants().get("text"));
    assertEquals("<library L>", TYPED.origin());
    assertNull(portable.origin());
    String copies =
        TYPED.constants().sequencedKeySet().stream()
            .map(name -> name + " = L." + name + "\n")
            .reduce("", String::concat);
    Value.RecordValue root = Spec.parse(copies, "s", List.of(portable)).read("").root();
    TYPED.constants().forEach((name, value) -> assertEquals(value, root.get(name), name));
  }

  @Test
  void addingAConstantLeavesTheLibraryAsItIs() {
    Library one = Library.parse("library L, let a = 1");
    Library two = one.with("b", 2);
    assertEquals(1, one.constants().size());
    assertEquals("library L, let a = 1\nlet b = 2\n", two.declaration());
    assertEquals(2, two.constants().size());
    assertThrows(UnsupportedOperationException.class, () -> two.constants().clear());
  }

  @Test
  void aBadDeclarationIsLocatedInItsOwnText() {
    IrisError expression = error("library Gecode\nlet max_int = 1 + 1\n");
    assertEquals(ErrorCode.E_LIBRARY_SYNTAX, expression.code());
    assertEquals(new Span("l", 31, 32, 2, 17), expression.specSpan());
    IrisError large = error("library Gecode\nlet max_int = -9223372036854775809\n");
    assertEquals(ErrorCode.E_LIBRARY_CONSTANT, large.code());
    assertEquals(new Span("l", 29, 49, 2, 15), large.specSpan());
    IrisError twice = error("library L\nlet a = 1\nlet a = 2\n");
    assertEquals(ErrorCode.E_LIBRARY_CONSTANT, twice.code());
    assertEquals(new Span("l", 24, 25, 3, 5), twice.specSpan());
    // A break is an error at the end of its line, and any syntax error comes before a constant.
    IrisError broken = error("library L\nlet a = 1e999\nlet b = # late\n  2\n");
    assertEquals(ErrorCode.E_LIBRARY_SYNTAX, broken.code());
    assertEquals(new Span("l", 38, 38, 3, 15), broken.specSpan());
    var encoding =
        assertThrows(
            IrisException.class, () -> Library.parse("library L # \u00ff".getBytes(UTF_16), "l"));
    assertEquals(ErrorCode.E_SPEC_UTF8, encoding.code());
  }

  @ParameterizedTest
  @ValueSource(
      strings = {
        "",
        "library",
        "let a = 1\n",
        "library L M\n",
        "library L\nlibrary M\n",
        "library L\nlet a = b\n",
        "library L\nlet a = iris.max_int\n",
        "library L\nlet a = (1)\n",
        "library L\nlet a = 1 let b = 2\n",
        "library L\na: int\n",
      })
  void acceptsOnlyLiterals(String declaration) {
    assertEquals(ErrorCode.E_LIBRARY_SYNTAX, error(declaration).code());
  }

  @Test
  void typedConstantsNeedNamesAndFiniteFloats() {
    Library library = Library.of("L").with("a", 1);
    List<Runnable> constants =
        List.of(
            () -> library.with("a", 2),
            () -> library.with("b c", 2),
            () -> library.with("", 2),
            () -> library.with("int", 2),
            () -> library.with("b", Double.NaN),
            () -> library.with("b", Double.POSITIVE_INFINITY));
    for (Runnable constant : constants) {
      var failure = assertThrows(IrisException.class, constant::run);
      assertEquals(ErrorCode.E_LIBRARY_CONSTANT, failure.code());
    }
    var failure = assertThrows(IrisException.class, () -> Library.of("L\nlet a = 1"));
    assertEquals(ErrorCode.E_SOURCE_LIBRARY, failure.code());
    assertThrows(IllegalArgumentException.class, () -> library.with("b", "\uD83D"));
  }

  @Test
  void registrationComesAfterTheSyntaxAndBeforeTheOtherErrors() {
    Library library = Library.parse("library L\nlet a = 1\n", "first");
    Library again = Library.parse("# again\nlibrary L\n", "second");
    assertEquals(ErrorCode.E_SOURCE_SYNTAX, specError("x int\n", library, again).code());
    IrisError duplicate = specError("x: missing\n", library, again);
    assertEquals(ErrorCode.E_SOURCE_LIBRARY, duplicate.code());
    assertEquals(new Span("second", 16, 17, 2, 9), duplicate.specSpan());
    for (String reserved : List.of("iris", "int")) {
      IrisError error = specError("x: int\n", Library.parse("library " + reserved + "\n", "l"));
      assertEquals(ErrorCode.E_SOURCE_LIBRARY, error.code());
      assertEquals(8, error.specSpan() == null ? -1 : error.specSpan().start());
    }
  }

  @Test
  void aMissingLibraryOrMemberFailsBeforeAnyInput() {
    assertEquals(new Span("s", 6, 12, 1, 7), specError("n: 0..Gecode.max_int\n").specSpan());
    IrisError member = specError("n: 0..L.b\n", Library.of("L").with("a", 1));
    assertEquals(ErrorCode.E_SOURCE_LIBRARY, member.code());
    assertEquals(new Span("s", 8, 9, 1, 9), member.specSpan());
  }

  @Test
  void aFieldShadowsALibrary() {
    Library library = Library.of("L").with("a", 1);
    Spec spec = Spec.parse("L: { b: int }\nc = L.b\n", "s", List.of(library));
    assertEquals(7, spec.read("7").root().getLong("c"));
    assertEquals(ErrorCode.E_SOURCE_NAME, specError("L: { b: int }\nc = L.a\n", library).code());
  }

  @Test
  void aSpecKeepsItsLibrariesForEveryRead() {
    byte[] declaration = "library Gecode\nlet max_int = 2147483646\n".getBytes(UTF_8);
    Library gecode = Library.parse(declaration, "gecode");
    declaration[8] = 'X';
    Spec spec = Spec.parse("n: 0..Gecode.max_int\n", "s", List.of(gecode));
    assertEquals(2147483646, spec.read("2147483646").root().getLong("n"));
    var failure = assertThrows(IrisException.class, () -> spec.read("2147483647"));
    assertEquals(ErrorCode.E_INPUT_BOUNDS, failure.code());
  }
}
