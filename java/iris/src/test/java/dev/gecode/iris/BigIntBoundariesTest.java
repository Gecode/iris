package dev.gecode.iris;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.math.BigInteger;
import org.junit.jupiter.api.Test;

/** Integers of any size in the API and in every place that stores a value. */
class BigIntBoundariesTest {
  private static final BigInteger LARGE = new BigInteger("18446744073709551616");

  @Test
  void aBigintKeepsItsValueInTheApi() {
    Data data =
        Spec.parse("x: bigint\nxs: [2] bigint\nm: matrix[1, 2] bigint\n")
            .read("+18446744073709551616 -0 007 1 -18446744073709551616");
    Value.RecordValue root = data.root();
    var x = assertInstanceOf(Value.BigIntValue.class, root.get("x"));
    assertEquals(LARGE, x.value());
    assertEquals(Schema.BigIntSchema.INSTANCE, x.schema());
    assertEquals(LARGE, root.getBigInteger("x"));
    assertEquals(BigInteger.valueOf(7), root.getArray("xs").getBigInteger(1));
    assertArrayEquals(
        new BigInteger[] {BigInteger.ZERO, BigInteger.valueOf(7)},
        root.getArray("xs").toBigIntegerArray());
    assertEquals(LARGE.negate(), root.getMatrix("m").getBigInteger(0, 1));
    assertArrayEquals(
        new BigInteger[] {BigInteger.ONE, LARGE.negate()}, root.getMatrix("m").toBigIntegerArray());
    assertThrows(IllegalStateException.class, () -> root.getLong("x"));
    assertThrows(IllegalStateException.class, () -> root.getArray("xs").toLongArray());
    assertTrue(data.toJson().contains("\"xs\":[\"0\",\"7\"]"), data.toJson());
  }

  @Test
  void anOmittedDiagonalIsZero() {
    Data data =
        Spec.parse(
                """
                w: layouts { "UP" => upper by rows }
                m: matrix[2, 2] 1n.. layout w
                total = sum(flatten(m))
                """)
            .read("UP 18446744073709551616");
    assertArrayEquals(
        new BigInteger[] {BigInteger.ZERO, LARGE, LARGE, BigInteger.ZERO},
        data.root().getMatrix("m").toBigIntegerArray());
    assertEquals(LARGE.shiftLeft(1), data.root().getBigInteger("total"));
  }

  @Test
  void equalNumbersAreEqualHoweverTheyAreSpelled() {
    Data data =
        Spec.parse(
                """
                xs: [until 0n] bigint
                differ = distinct(xs)
                same = xs[0] == xs[1]
                """)
            .read("+18446744073709551616 018446744073709551616 -00");
    assertEquals(2, data.root().getArray("xs").size());
    assertTrue(data.root().getBoolean("same"));
    assertEquals(false, data.root().getBoolean("differ"));
  }

  @Test
  void aLongTokenIsExact() {
    String digits = "1234567890".repeat(1000);
    Spec spec = Spec.parse("x: bigint\ny: bigint\nsame = x + y == 0n && x == " + digits + "n\n");
    Data data = spec.read("+00" + digits + " -" + digits);
    assertEquals(new BigInteger(digits), data.root().getBigInteger("x"));
    assertEquals(new BigInteger("-" + digits), data.root().getBigInteger("y"));
    assertTrue(data.root().getBoolean("same"));
  }

  @Test
  void theFirstLargestValueIsTheWitness() {
    String spec = "xs: [3] bigint\ncheck max(xs) < 18446744073709551616n \"m\"\n";
    IrisError error =
        assertThrows(
                IrisException.class,
                () -> Spec.parse(spec).read("1 18446744073709551616 18446744073709551616", "in"))
            .error();
    assertEquals(new Span("in", 2, 22, 1, 3), error.inputSpan());
  }
}
