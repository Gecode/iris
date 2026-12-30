package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.function.IntFunction;
import java.util.stream.Collectors;
import java.util.stream.IntStream;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.TestFactory;

/**
 * Preparing a reader spec and finding headers and branches in its input stay near linear in the
 * size of the reader spec, and the indexes that make it so keep the first error, the first match
 * and what facts guarantee. The forms are those of {@code rust/iris-sema/tests/scaling.rs} and
 * {@code cpp/tests/scaling_test.cpp}.
 */
class ScalingTest {
  /**
   * Returns {@code piece} for each number up to {@code count}, which replaces its {@code #}, as the
   * next one does its {@code @}.
   */
  private static String repeat(int count, String piece, String end) {
    return IntStream.range(0, count)
        .mapToObj(k ->
            piece.replace("#", Integer.toString(k)).replace("@", Integer.toString(k + 1)) + end)
        .collect(Collectors.joining());
  }

  private static String repeat(int count, String piece) {
    return repeat(count, piece, "\n");
  }

  /** A form of reader spec that grows with a size. */
  private record Family(String name, IntFunction<String> spec) {}

  /** The forms whose preparation once tested each earlier declaration. */
  private static final List<Family> PREPARED =
      List.of(
          new Family("arms", n -> "sections until eof {\n" + repeat(n, "a#: \"L#\" int") + "}\n"),
          new Family(
              "arms that use an earlier arm",
              n -> "sections until eof {\na: \"L\" int\n" + repeat(n, "a#: \"L#\" 0..a") + "}\n"),
          new Family(
              "labels",
              n -> "sections until eof { many a: " + repeat(n, "\"L#\"", " | ") + "\"L\" int }\n"),
          new Family(
              "branches", n -> "c: choice {\n" + repeat(n, "\"q#\" => t# { v: int }") + "}\n"),
          new Family(
              "branches that checks name",
              n ->
                  "c: choice {\n"
                      + repeat(n, "\"q#\" => t# { v#: int }")
                      + "}\n"
                      + repeat(n, "check c is t# || present(c.v#) || true \"m\"")),
          new Family(
              "fields that later statements use", n -> repeat(n, "a#: int") + repeat(n, "b# = a#")),
          new Family(
              "fields of a record",
              n -> "r: {\n" + repeat(n, "a#: int") + "}\n" + repeat(n, "b# = r.a#")),
          new Family(
              "fields that a check of their record finds present",
              n ->
                  "k: int\nr: {\nsections until eof {\n"
                      + repeat(n, "optional a#: \"L#\" int")
                      + "}\n}\n"
                      + repeat(n, "check present(r.a#) \"m\"")
                      + repeat(n, "b# = r.a#")),
          new Family(
              "named tests",
              n -> "k: int\n" + repeat(n, "let b# = k == #") + repeat(n, "check !b# \"m\"")),
          new Family("names for one boolean", n -> "k: int\nb0 = k > 0\n" + repeat(n, "b@ = b#")),
          new Family(
              "elements of one record", n -> "r0: { x: int }\n" + repeat(n, "r@ = r#\nx# = r#.x")),
          new Family("types", n -> repeat(n, "type T# = 0..#") + repeat(n, "a#: T#")),
          new Family(
              "arms that a condition requires",
              n ->
                  "k: int\nsections until eof {\n"
                      + repeat(n, "required when k == # a#: \"L#\" int")
                      + "}\n"
                      + repeat(n, "check k != # \"m\"")),
          new Family(
              "arms that a bound requires",
              n ->
                  "k: int\nsections until eof {\n"
                      + repeat(n, "required when k > # a#: \"L#\" int")
                      + "}\n"
                      + repeat(n, "check k > # \"m\"")),
          new Family(
              "fields that checks find present",
              n ->
                  "sections until eof {\n"
                      + repeat(n, "optional a#: \"L#\" int")
                      + repeat(n, "required when present(a#) b#: \"M#\" int")
                      + "}\n"
                      + repeat(n, "check present(a#) \"m\"")
                      + repeat(n, "c# = b#")),
          new Family(
              "arms that the arm before requires",
              n ->
                  "sections until eof {\noptional a0: \"L\" int\n"
                      + repeat(n, "required when present(a#) a@: \"L#\" int")
                      + "}\ncheck present(a0) \"m\"\n"),
          new Family(
              "named tests of arms that they require",
              n ->
                  "sections until \"E\" { optional a0: \"L\" int }\nlet t0 = present(a0)\n"
                      + repeat(
                          n,
                          "sections until \"E\" { required when t# a@: \"L\" int }\nlet t@ = present(a@)")
                      + "check t0 \"m\"\n"),
          new Family(
              "elements that a literal index selects",
              n ->
                  "rows: [9] { sections until \".\" { optional x: \"x\" int } }\n"
                      + repeat(n, "c# = rows[#].x")
                      + repeat(n, "check present(rows[#].x) \"m\"")
                      + "sections until eof {\n"
                      + repeat(n, "required when present(rows[#].x) a#: \"L#\" int")
                      + "}\n"),
          new Family(
              "copies of one element",
              n ->
                  "rows: [9] { sections until \".\" { optional x: \"x\" int } }\n"
                      + repeat(n, "c# = rows[0].x\ncheck present(rows[0].x) \"m\"")),
          new Family(
              "projections and their elements",
              n ->
                  "rows: [9] { sections until \".\" { optional x: \"x\" int } }\n"
                      + repeat(n, "c# = rows.x\nd# = c#[0]\ncheck present(d#) \"m\"")),
          new Family(
              "facts of inline lines",
              n ->
                  repeat(n, "line { a#: int, check a# > 0 \"m\" }")
                      + "sections until eof {\n"
                      + repeat(n, "required when a# > 0 b#: \"L#\" int")
                      + "}\n"),
          new Family(
              "comment prefixes", n -> "comment " + repeat(n, "\"c#;\"", " ") + "\nn: int\n"));

  /** Returns the nanoseconds that {@code count} preparations of {@code spec} take. */
  private static long time(String spec, int count) {
    long start = System.nanoTime();
    for (int run = 0; run < count; run++) {
      Spec.parse(spec);
    }
    return System.nanoTime() - start;
  }

  @TestFactory
  Stream<DynamicTest> preparesInLinearTime() {
    return PREPARED.stream()
        .map(family -> DynamicTest.dynamicTest(family.name(), () -> checkTime(family)));
  }

  /**
   * One preparation of a reader spec eight times as long may take 4 times as long as eight
   * preparations, where a scan of all earlier names, arms or facts takes eight times. Both take
   * about as long, so other processes slow both alike, and the least times of all attempts count.
   */
  private static void checkTime(Family family) {
    String small = family.spec().apply(500);
    String large = family.spec().apply(4000);
    long smallTime = Long.MAX_VALUE;
    long largeTime = Long.MAX_VALUE;
    for (int attempt = 0; attempt < 15; attempt++) {
      smallTime = Math.min(smallTime, time(small, 8));
      largeTime = Math.min(largeTime, time(large, 1));
      if (largeTime <= smallTime * 4) {
        return;
      }
    }
    throw new AssertionError(
        "8 of N=500 take " + smallTime / 1000 + " us; N=4000 takes " + largeTime / 1000 + " us");
  }

  /** Returns the least maximum of work with which {@code spec} reads {@code input}. */
  private static long leastWork(Spec spec, String input) {
    long low = 0;
    long high = 1;
    while (!reads(spec, input, high)) {
      low = high;
      high *= 2;
    }
    while (low + 1 < high) {
      long middle = low + (high - low) / 2;
      if (reads(spec, input, middle)) {
        high = middle;
      } else {
        low = middle;
      }
    }
    return high;
  }

  @Test
  void chargesTheBoundsOfAnArrayOnce() {
    Spec bounded = Spec.parse("n: int\nxs: [100] 0..n * n + n\n");
    Spec plain = Spec.parse("n: int\nxs: [100] int\n");
    String input = "9 " + "1 ".repeat(100);
    long bounds = leastWork(bounded, input) - leastWork(plain, input);
    assertTrue(bounds < 10, "bounds take " + bounds + " units");
  }

  private static boolean reads(Spec spec, String input, long work) {
    try {
      spec.read(input.getBytes(UTF_8), "input", ReadOptions.of().withMaxWork(work));
      return true;
    } catch (ResourceStopException e) {
      return false;
    }
  }

  /** A form of reader spec that grows with a size, and an input it reads. */
  private record ReadFamily(String name, IntFunction<String> spec, IntFunction<String> input) {}

  /** The forms whose headers or branches a read once tested one by one. */
  private static final List<ReadFamily> READ =
      List.of(
          new ReadFamily(
              "arms",
              n -> "sections until eof {\n" + repeat(n, "a#: \"L#\" int") + "}\n",
              n -> repeat(n, "L# #")),
          new ReadFamily(
              "labels",
              n -> "sections until eof { many a: " + repeat(n, "\"L#:\"", " | ") + "\"L\" int }\n",
              n -> repeat(n, "L# : #")),
          new ReadFamily(
              "skipped lines",
              n -> "sections until eof skip other {\n" + repeat(n, "many a#: \"L#\" int") + "}\n",
              n -> repeat(n, "other #")),
          new ReadFamily(
              "token branches",
              n -> "xs: [] choice {\n" + repeat(n, "\"q#\" => t# { v: int }") + "}\n",
              n -> repeat(n, "q# #")),
          new ReadFamily(
              "line branches with a capture and a fallback",
              n ->
                  "xs: [] choice {\n"
                      + repeat(n, "line \"q# {x:int}\" => t# {}")
                      + "otherwise => other { x: line raw }\n}\n",
              n -> repeat(n, "q# #\nother")));

  @TestFactory
  Stream<DynamicTest> findsHeadersAndBranchesInLinearWork() {
    return READ.stream()
        .map(family ->
            DynamicTest.dynamicTest(
                family.name(),
                () -> {
                  long small = work(family, 250);
                  long large = work(family, 1000);
                  // Four times the input allows five times the work, where a test of every label
                  // or branch takes 16 times.
                  assertTrue(large <= small * 5, () -> small + " units, then " + large);
                }));
  }

  private static long work(ReadFamily family, int size) {
    return leastWork(Spec.parse(family.spec().apply(size)), family.input().apply(size));
  }

  private static final int ITEM_LENGTH = 2000;
  private static final int ITEMS = 20;

  /** Returns a choice whose patterns share all but their end after {@code capture}. */
  private static Spec longBranches(String scope, int count, String capture) {
    String branch = scope + "\"" + capture + "a".repeat(ITEM_LENGTH) + "#\" => t# {}";
    return Spec.parse("xs: [" + ITEMS + "] choice {\n" + repeat(count, branch) + "}\n");
  }

  @Test
  void chargesTheBytesThatAChoiceCompares() {
    String same = "a".repeat(ITEM_LENGTH);
    // A unit stands for at most eight bytes.
    long once = ITEMS * ITEM_LENGTH / 8;
    for (String scope : List.of("", "line ")) {
      // Each of a few branches is tested to its last byte.
      long few = leastWork(longBranches(scope, 2, ""), repeat(ITEMS, same + "1"));
      assertTrue(few >= 2 * once, () -> scope + few);
      // The index compares the shared bytes once, and the match again.
      long indexed = leastWork(longBranches(scope, 20, ""), repeat(ITEMS, same + "19"));
      assertTrue(indexed >= 2 * once, () -> scope + indexed);
      // Patterns that begin with a capture have no leading text.
      long captures =
          leastWork(longBranches(scope, 20, "{_:int}:"), repeat(ITEMS, "7:" + same + "19"));
      assertTrue(captures >= 20 * once, () -> scope + captures);
    }
  }

  /** Returns a {@code sections} with one arm for each of {@code labels}. */
  private static String labelled(List<String> labels) {
    return IntStream.range(0, labels.size())
        .mapToObj(k -> "  many a" + k + ": " + labels.get(k) + " {}\n")
        .collect(Collectors.joining("", "sections until eof {\n", "}\n"));
  }

  @Test
  void acceptsLabelsThatDoNotOverlap() {
    for (List<String> labels :
        List.of(
            // Neither ends at a token boundary in the other.
            List.of("\"A\"", "\"AB\"", "\"ABC\""),
            List.of("\"A B\"", "\"A C\"", "\"AB C\""),
            // An `after` label wins on a bare line and matches no other.
            List.of("\"A\"", "after \"A\""),
            List.of("after \"A\"", "\"A\"", "after \"B:\""),
            List.of("after \"A\"", "after \"A B\"", "\"A B C\""))) {
      Spec.parse(labelled(labels));
    }
  }

  /**
   * Arms whose labels overlap.
   *
   * @param labels the labels of each arm
   * @param at the later of the first two labels that overlap, which is the last with its text
   */
  private record Overlap(List<String> labels, String at) {}

  @Test
  void reportsTheFirstOverlappingLabel() {
    for (Overlap overlap :
        List.of(
            new Overlap(List.of("\"A\"", "\"B\"", "\"A B\"", "\"B C\""), "\"A B\""),
            new Overlap(List.of("\"A B\"", "\"C\"", "\"A\"", "\"C D\""), "\"A\""),
            new Overlap(List.of("\"Z\"", "\"A\"", "\"Y\"", "\"A:\""), "\"A:\""),
            new Overlap(List.of("\"A:\"", "\"A:B\""), "\"A:B\""),
            new Overlap(List.of("after \"A\"", "\"B\"", "after \"A\""), "\"A\""),
            new Overlap(List.of("\"A\"", "after \"A\"", "after \"A:\""), "\"A:\""),
            new Overlap(List.of("\"A\"", "\"C\"", "after \"A B\""), "\"A B\""),
            new Overlap(List.of("after \"A B\"", "\"C\"", "\"A\""), "\"A\""),
            // The last overlap in the order of the labels' texts comes first.
            new Overlap(List.of("\"Z\"", "\"Z Z\"", "\"A\"", "\"A A\""), "\"Z Z\""),
            // The first label of an arm is before its second.
            new Overlap(List.of("\"B\" | \"A\"", "\"A A\" | \"B B\""), "\"A A\""))) {
      String spec = labelled(overlap.labels());
      IrisError error = assertThrows(IrisException.class, () -> Spec.parse(spec)).error();
      assertEquals(ErrorCode.E_SOURCE_DUPLICATE, error.code());
      int start = spec.lastIndexOf(overlap.at());
      assertEquals(
          List.of((long) start, (long) start + overlap.at().length()),
          Stream.ofNullable(error.specSpan())
              .flatMap(span -> Stream.of(span.start(), span.end()))
              .toList());
    }
  }

  /** Returns the tags of the elements of {@code xs} that {@code spec} reads. */
  private static List<String> tags(String spec, String input) {
    Value.ArrayValue elements = Spec.parse(spec).read(input).root().getArray("xs");
    return IntStream.range(0, elements.size()).mapToObj(k -> elements.getVariant(k).tag()).toList();
  }

  @Test
  void choosesTheFirstOfManyBranches() {
    String lines =
        "xs: [] choice {\n"
            + repeat(10, "line \"fill#\" => fill# {}")
            + """
            line "a b {x:int}" => number {}
            line "a b {_:rest}" => rest {}
            line "a" => a {}
            line "a: {x:word}" => colon {}
            line "{x:int} b" => leading {}
            line "a c" => c {}
            otherwise => other { text: line raw }
            }
            """;
    assertEquals(
        List.of("number", "rest", "rest", "a", "colon", "leading", "c", "fill9", "other", "other"),
        tags(lines, "a b 1\na \t b x\na b\na\na:x\n7 b\na  c\nfill9\nfill\nab\n"));
    // Branches with equal leading text keep their order.
    String tokens =
        "xs: [] choice {\n"
            + repeat(10, "\"fill#\" => fill# {}")
            + """
            "p{_:one of \\"a\\" | \\"b\\"}" => label {}
            "p{_:int}" => int {}
            "{_:word}" => word {}
            "p" => p {}
            }
            """;
    assertEquals(
        List.of("label", "word", "word", "int", "fill3"), tags(tokens, "pa p x p-1 fill3"));
  }

  /** Asserts that {@code arms} read {@code data} from {@code input}, with commas as separators. */
  private static void assertSections(String data, String arms, String input) {
    String json =
        Spec.parse("separators \",\"\nsections until eof {\n" + arms + "\n}\n")
            .read(input)
            .toJson();
    assertTrue(json.contains("\"data\":" + data), json);
  }

  @Test
  void findsHeadersThatEndAtAColonOrASeparator() {
    // An `after` label is the whole line, and then wins.
    assertSections(
        "{\"a\":[1,6],\"b\":[2],\"c\":[3,4],\"d\":[5]}",
        """
        many a: "A" int
        many b: after "A" int
        many c: "C:" int
        many d: "AB C" int\
        """,
        "A 1\nA\n2\nC : 3\nC:4\nAB  \t C 5\nA,6\n");
    // Of two labels that a line starts with, the first of the reader spec.
    String more = "many a: \"A,B\" word";
    String less = "many b: \"A\" word";
    assertSections("{\"a\":[\"x\"],\"b\":[\"C\"]}", more + "\n" + less, "A,B x\nA,C\n");
    assertSections("{\"b\":[\"B\",\"C\"],\"a\":[]}", less + "\n" + more, "A,B\nA,C\n");
  }

  /** Returns the names of the optional fields of {@code spec}, separated by spaces. */
  private static String optionalFields(String spec) {
    return Spec.parse(spec).schema().fields().stream()
        .filter(field -> field.schema() instanceof Schema.OptionalSchema)
        .map(Schema.FieldSchema::name)
        .collect(Collectors.joining(" "));
  }

  @Test
  void decidesTheArmsThatAConditionRequires() {
    String spec =
        """
        k: int
        let first = k == 1
        let named = first || k == 2
        sections until eof {
          required when k == 1 a: "a" int
          required when named b: "b" int
          required when present(a) c: "c" int
          required when k == 2 d: "d" int
        }
        """;
    assertEquals("a b c d", optionalFields(spec));
    // That an arm is present is a fact, which decides the next one.
    assertEquals("d", optionalFields(spec + "check k == 1 \"m\"\n"));
    assertEquals("d", optionalFields(spec + "check first \"m\"\n"));
    assertEquals("a c", optionalFields(spec + "check k == 2 \"m\"\n"));
    assertEquals("a b c d", optionalFields(spec + "check k == 3 \"m\"\n"));
    assertEquals("b d", optionalFields(spec + "check present(a) \"m\"\n"));
    assertEquals("a b c d", optionalFields(spec + "check named \"m\"\n"));
    // The facts of a repetition's element end with it.
    assertEquals("a b c d", optionalFields(spec + "rows: [k] { check k == 1 \"m\" }\n"));
  }

  /**
   * A check and the arms that it leaves optional: those whose condition it decides false or not at
   * all.
   */
  private record Decided(String known, String optional) {}

  @Test
  void decidesTheArmsThatABoundRequires() {
    String fields = "k: int\nb: bigint\nxs: [k] int\n";
    String sections =
        """
        sections until eof {
          required when k > 0 a: "a" int
          required when 1 > k c: "c" int
          required when !(k <= 1) d: "d" int
          required when k != 0 e: "e" int
          required when k == 3 f: "f" int
          required when k <= 5 g: "g" int
          required when b >= 100000000000000000000n h: "h" int
          required when size(xs) != 0 i: "i" int
          required when k < 9223372036854775807 j: "j" int
        }
        """;
    for (Decided decided :
        List.of(
            new Decided("true", "a c d e f g h i j"),
            new Decided("k > 0", "c d f g h i j"),
            new Decided("0 < k", "c d f g h i j"),
            new Decided("!(k > 0)", "a d e f h i"),
            new Decided("0 >= k", "a d e f h i"),
            new Decided("k > 1", "c f g h i j"),
            new Decided("k > -1", "a c d e f g h i j"),
            new Decided("k > -2 && k != 0", "a c d f g h i j"),
            new Decided("k == 3", "c h i"),
            new Decided("!(k != 3)", "c h i"),
            new Decided("k != 3", "a c d e f g h i j"),
            new Decided("k >= 3 && 3 >= k", "c h i"),
            // Of two bounds that hold together the tighter one, and where paths meet the weaker
            // one.
            new Decided("k > 0 && k > 1", "c f g h i j"),
            new Decided("k > 0 || k > 1", "c d f g h i j"),
            new Decided("k > 1 || b > 0n", "a c d e f g h i j"),
            new Decided("k < 1 || k == 5", "a c d e f h i"),
            new Decided("!(k <= 1 || k >= 6)", "c f h i"),
            new Decided("b > 99999999999999999999n", "a c d e f g i j"),
            new Decided("b > -(-99999999999999999999n)", "a c d e f g i j"),
            new Decided("b > 99999999999999999998n", "a c d e f g h i j"),
            new Decided("size(xs) > 0", "a c d e f g h j"),
            new Decided("size(xs) >= 0", "a c d e f g h i j"),
            // Bounds of values that are not k.
            new Decided("k + 0 > 0", "a c d e f g h i j"),
            new Decided("all(x in xs: k > 0 && x > 0)", "a c d e f g h i j"),
            // No value satisfies these, and the first fact decides.
            new Decided("k > 5 && k < 3", "c f g h i j"),
            new Decided("k < 3 && k > 5", "a c d e f h i"),
            new Decided("k == 1 && k == 2", "c d f h i"),
            new Decided("k != 3 && k == 3", "c f h i"),
            new Decided("k != 0 && k >= 0 && k <= 0", "a d f h i"),
            new Decided("k >= 0 && k <= 0 && k != 0", "a d e f h i"),
            new Decided("k < 10 && k > 7 && k < 5", "c f g h i"))) {
      String known = decided.known();
      String check = "check " + known + " \"m\"\n";
      assertEquals(decided.optional(), optionalFields(fields + sections + check), known);
      assertEquals(decided.optional(), optionalFields(fields + check + sections), known);
      String named = "let known = " + known + "\n" + sections + "check known \"m\"\n";
      assertEquals(decided.optional(), optionalFields(fields + named), known);
    }
  }

  @Test
  void theOutermostOfContradictoryFactsDecides() {
    // No read passes both checks, and Rust and C++ keep the arm of the first one too.
    String spec =
        """
        c: choice { "x" => x { v: int }
        "y" => y { w: int } }
        check c is x "m"
        xs: [1] {
          check c is y "n"
          p = c.%s
        }
        """;
    Spec.parse(spec.formatted("v"));
    assertEquals(
        ErrorCode.E_SOURCE_NAME,
        assertThrows(IrisException.class, () -> Spec.parse(spec.formatted("w"))).error().code());
  }

  /** Returns a chain of named tests that each use the one before and {@code other}, or it twice. */
  private static String chain(int count, String other) {
    var spec = new StringBuilder("k: int\nlet b0 = k == 1\n");
    for (int k = 0; k < count; k++) {
      String test = "b" + k;
      spec.append("let b").append(k + 1).append(" = ").append(test).append(" && ");
      spec.append(other.isEmpty() ? test : other).append('\n');
    }
    return spec.append("sections until eof {\n  required when b")
        .append(count)
        .append(" a: \"a\" int\n}\n")
        .toString();
  }

  @Test
  void decidesSharedAndLongChainsOfNamedTests() {
    // Each test uses the one before twice, which once doubled the time.
    String shared = chain(100, "");
    assertEquals("a", optionalFields(shared));
    assertEquals("", optionalFields(shared + "check b0 \"m\"\n"));
    // No stack grows with the chain.
    String deep = chain(20_000, "b0");
    assertEquals("a", optionalFields(deep));
    assertEquals("", optionalFields(deep + "check b0 \"m\"\n"));
    String bounds = chain(20_000, "k > 0");
    assertEquals("a", optionalFields(bounds + "check k > 0 \"m\"\n"));
    assertEquals("", optionalFields(bounds + "check k >= 1 && k < 2 \"m\"\n"));
  }

  @Test
  void forgetsTheColumnsOfADroppedSchema() {
    // A type's schema is dropped once it is checked, and its layouts column must not stay for the
    // word in `a`, which takes its place.
    String spec =
        """
        type R = { q: layouts { "FULL" => full } }
        a: { w: word }
        n: int
        m: matrix[n, n] int layout a.w
        """;
    assertEquals(
        ErrorCode.E_SOURCE_TYPE,
        assertThrows(IrisException.class, () -> Spec.parse(spec)).error().code());
  }
}
