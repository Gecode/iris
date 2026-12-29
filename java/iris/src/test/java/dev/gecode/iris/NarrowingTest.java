package dev.gecode.iris;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

/** Conversions of ints to {@code int}, which name the path of the first one that does not fit. */
class NarrowingTest {
  private static final long BIG = Integer.MAX_VALUE + 1L;

  private static final String SHOP =
      "n: 1..\njobs: [n] line {\n  m: 0..\n  steps: [m] { machine: int, duration: int }\n}\n";

  private static Value.RecordValue read(String spec, String input) {
    return Spec.parse(spec).read(input).root();
  }

  private static void assertMisfit(String path, long value, Executable conversion) {
    NarrowingException failure = assertThrows(NarrowingException.class, conversion);
    assertEquals(path, PathElement.text(failure.path()));
    assertEquals(value, failure.value());
    assertEquals(
        path + ": " + value + " does not fit int (-2147483648 to 2147483647)",
        failure.getMessage());
  }

  @Test
  void intsAtTheBoundsFit() {
    var root = read("a: int\nxs: [2] int\nc: matrix[1, 2] int\n", "-2147483648 1 2147483647 3 4");
    assertEquals(Integer.MIN_VALUE, root.getInt("a"));
    assertEquals(Integer.MAX_VALUE, root.getArray("xs").getInt(1));
    assertArrayEquals(new int[] {1, Integer.MAX_VALUE}, root.getArray("xs").toIntArray());
    assertEquals(4, root.getMatrix("c").getInt(0, 1));
    assertArrayEquals(new int[] {3, 4}, root.getMatrix("c").toIntArray());
  }

  @Test
  void aFieldAnElementAndACellNameTheirPath() {
    long low = Integer.MIN_VALUE - 1L;
    var root =
        read(
            "a: int\nxs: [2] int\nc: matrix[2, 2] int\n",
            BIG + " 1 " + low + " 1 2 3 " + BIG + "\n");
    assertMisfit("a", BIG, () -> root.getInt("a"));
    assertMisfit("xs[1]", low, () -> root.getArray("xs").getInt(1));
    assertMisfit("xs[1]", low, () -> root.getArray("xs").toIntArray());
    assertMisfit("c[1][1]", BIG, () -> root.getMatrix("c").getInt(1, 1));
    assertMisfit("c[1][1]", BIG, () -> root.getMatrix("c").toIntArray());
    assertMisfit("c[1][1]", BIG, () -> root.getMatrix("c").row(1).toIntArray());
  }

  @Test
  void aProjectionNamesTheElementItSelected() {
    var root = read(SHOP, "3\n1 0 7\n0\n2 0 1 1 " + BIG + "\n");
    var jobs = root.getArray("jobs");
    var durations = jobs.project("steps", "duration");
    assertArrayEquals(new int[] {7}, durations.getArray(0).toIntArray());
    assertArrayEquals(new int[] {}, durations.getArray(1).toIntArray());
    assertMisfit("jobs[2].steps[1].duration", BIG, () -> durations.getArray(2).toIntArray());
    var step = jobs.getRecord(2).getArray("steps").getRecord(1);
    assertMisfit("jobs[2].steps[1].duration", BIG, () -> step.getInt("duration"));
    assertEquals(1, step.getInt("machine"));
    assertEquals(BIG, step.getLong("duration"));
  }

  @Test
  void theFirstMisfitIsReported() {
    var xs = read("xs: [3] int\n", "1 " + (BIG + 1) + " " + BIG).getArray("xs");
    assertMisfit("xs[1]", BIG + 1, xs::toIntArray);
  }

  @Test
  void anEntryOfAKeyedArrayNamesItsKeysSlot() {
    var root =
        read(
            """
            sections until eof {
              optional top: "t" int
              w: "n" keyed 1..3 of int default 0
            }
            """,
            "n 3 " + BIG + "\nt " + BIG + "\nn 1 5\n");
    assertMisfit("w[2]", BIG, () -> root.getArray("w").toIntArray());
    assertMisfit("top", BIG, () -> root.getInt("top"));
  }

  @Test
  void aFieldOfAChoiceNamesItsArmsField() {
    var root =
        read(
            "xs: [2] choice {\n  \"a\" => a { w: int }\n  \"b\" => b { v: int, w: int }\n}\n",
            "a 1 b 2 " + BIG);
    assertMisfit("xs[1].w", BIG, () -> root.getArray("xs").project("w").toIntArray());
    var arm = root.getArray("xs").getVariant(1).record();
    assertMisfit("xs[1].w", BIG, () -> arm.getInt("w"));
    assertEquals(2, arm.getInt("v"));
  }

  @Test
  void anAliasNamesItself() {
    var root = read("a: { x: int }\nb = a.x\n", Long.toString(BIG));
    assertMisfit("b", BIG, () -> root.getInt("b"));
  }

  @Test
  void anInstanceNamesThePathInItsRecord() {
    Instances all =
        Spec.parse("top: line int\ninstances { xs: line [] int }\n")
            .readAll(BIG + "\n1 2\n3 " + BIG + "\n");
    assertMisfit("xs[1]", BIG, () -> all.get(1).root().getArray("xs").toIntArray());
    assertMisfit("top", BIG, () -> all.get(1).root().getInt("top"));
    assertArrayEquals(new int[] {1, 2}, all.get(0).root().getArray("xs").toIntArray());
  }

  @Test
  void misuseIsNoMisfit() {
    var root = read("x: float\nxs: [1] float\n", "1 2");
    assertThrows(IllegalStateException.class, () -> root.getInt("x"));
    assertThrows(IllegalStateException.class, () -> root.getArray("xs").toIntArray());
    assertThrows(IllegalArgumentException.class, () -> root.getInt("y"));
    assertThrows(IndexOutOfBoundsException.class, () -> root.getArray("xs").getInt(1));
  }

  @Test
  void aMisfitSurvivesSerialization() throws IOException, ClassNotFoundException {
    var root = read("xs: [1] int\n", Long.toString(BIG));
    var failure = assertThrows(NarrowingException.class, () -> root.getArray("xs").toIntArray());
    var bytes = new ByteArrayOutputStream();
    try (var out = new ObjectOutputStream(bytes)) {
      out.writeObject(failure);
    }
    try (var in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
      var copy = assertInstanceOf(NarrowingException.class, in.readObject());
      assertEquals(failure.path(), copy.path());
      assertEquals(failure.value(), copy.value());
    }
  }
}
