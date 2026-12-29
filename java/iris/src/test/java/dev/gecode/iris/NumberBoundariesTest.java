package dev.gecode.iris;

import static java.util.Objects.requireNonNull;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.OptionalInt;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;

/** Floats, decimals and their conversions at the limits that the Specification's examples miss. */
class NumberBoundariesTest {
  private static final Spec ROUNDED =
      Spec.parse("x: float\nf = floor(x)\nc = ceil(x)\nr = round(x)\n");

  private static IrisError error(Spec spec, String input) {
    return assertThrows(IrisException.class, () -> spec.read(input, "in")).error();
  }

  /** Reads one value with {@code reader} and returns its canonical JSON. */
  private static String json(String reader, String input) {
    String json = Spec.parse("x: " + reader + "\n").read(input).toJson();
    return json.substring(json.indexOf("{\"x\":") + 5, json.lastIndexOf("}}"));
  }

  @ParameterizedTest
  @CsvSource({
    "2.5, 2, 3, 3",
    "-2.5, -3, -2, -3",
    "0.5, 0, 1, 1",
    "-0.5, -1, 0, -1",
    // The nearest floats below a half must not round up through an addition of 0.5.
    "0.49999999999999994, 0, 1, 0",
    "-0.49999999999999994, -1, 0, 0",
    "4503599627370495.5, 4503599627370495, 4503599627370496, 4503599627370496",
    "9007199254740993, 9007199254740992, 9007199254740992, 9007199254740992",
    "-9223372036854775808, -9223372036854775808, -9223372036854775808, -9223372036854775808",
  })
  void roundsHalvesAwayFromZero(String input, long floor, long ceil, long round) {
    Value.RecordValue root = ROUNDED.read(input).root();
    assertEquals(floor, root.getLong("f"));
    assertEquals(ceil, root.getLong("c"));
    assertEquals(round, root.getLong("r"));
  }

  @Test
  void aConversionOutsideTheIntsFailsAtItsFunction() {
    IrisError above = error(ROUNDED, "9223372036854775808");
    assertEquals(ErrorCode.E_EVAL_OVERFLOW, above.code());
    assertEquals(new Span(null, 13, 18, 2, 5), above.specSpan());
    assertEquals(ErrorCode.E_EVAL_OVERFLOW, error(ROUNDED, "-9223372036854777856").code());
  }

  @ParameterizedTest
  @CsvSource({
    "0, 0.0",
    "-0, -0.0",
    "100, 100.0",
    "0.0001, 0.0001",
    "0.00001, 1e-5",
    "1234567.25, 1234567.25",
    "1e15, 1000000000000000.0",
    "1e16, 1e16",
    "1.5e300, 1.5e300",
    "2e-323, 2e-323",
    "4.9e-324, 5e-324",
    "2.2250738585072014E-308, 2.2250738585072014e-308",
    "1.7976931348623157e+308, 1.7976931348623157e308",
    "1e-400, 0.0",
  })
  void aFloatIsWrittenInItsShortestForm(String input, String expected) {
    String json = json("float", input);
    assertEquals(expected, json);
    assertEquals(Double.parseDouble(input), Double.parseDouble(json));
  }

  @Test
  void aFloatKeepsItsValueInTheApi() {
    Data data =
        Spec.parse("x: float\nxs: [2] float\nm: matrix[1, 2] float\n").read("1 0.5 -0 2 1e3");
    var x = assertInstanceOf(Value.FloatValue.class, data.root().get("x"));
    assertEquals(1.0, x.value());
    assertEquals(Schema.FloatSchema.INSTANCE, x.schema());
    assertArrayEquals(new double[] {0.5, -0.0}, data.root().getArray("xs").toDoubleArray());
    Value.MatrixValue matrix = data.root().getMatrix("m");
    assertEquals(1000.0, matrix.getDouble(0, 1));
    assertArrayEquals(new double[] {2.0, 1000.0}, matrix.toDoubleArray());
    assertThrows(IllegalStateException.class, () -> data.root().getLong("x"));
    assertThrows(IllegalArgumentException.class, () -> new Value.FloatValue(Double.NaN));
  }

  @Test
  void aDecimalIsAnExactInt() {
    assertEquals("9223372036854775807", json("decimal places 18", "9.223372036854775807"));
    assertEquals("-9223372036854775808", json("decimal places 18", "-9.223372036854775808"));
    assertEquals("29", json("decimal places 2", "0.290"));
    Spec spec = Spec.parse("x: decimal places 18\n");
    assertEquals(new Schema.IntSchema(OptionalInt.of(18)), spec.schema().field("x").orElseThrow());
    IrisError error = error(spec, " 9.223372036854775808");
    assertEquals(ErrorCode.E_INPUT_OVERFLOW, error.code());
    assertEquals(new Span("in", 1, 21, 1, 2), error.inputSpan());
    assertThrows(IllegalArgumentException.class, () -> new Schema.IntSchema(OptionalInt.of(19)));
  }

  @Test
  void aSumOfFloatsFailsAtItsFirstNonfiniteStep() {
    Spec spec = Spec.parse("xs: [3] float\ns = sum(xs)\n");
    assertEquals(0.0, spec.read("1e16 1 -1e16").root().getDouble("s"));
    IrisError error = error(spec, "1e308 1e308 -1e308");
    assertEquals(ErrorCode.E_EVAL_NONFINITE, error.code());
    assertEquals(new Span(null, 18, 21, 2, 5), error.specSpan());
    assertEquals("s", PathElement.text(requireNonNull(error.path())));
  }

  @Test
  void negativeZeroEqualsZero() {
    Data data =
        Spec.parse("xs: [2] float\nsame = xs[0] == xs[1]\ndiffer = distinct(xs)\nn = -xs[1]\n")
            .read("-0 0");
    assertTrue(data.root().getBoolean("same"));
    assertFalse(data.root().getBoolean("differ"));
    assertEquals(-0.0, data.root().getDouble("n"));
  }
}
