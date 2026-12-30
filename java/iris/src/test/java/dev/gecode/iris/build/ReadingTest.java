package dev.gecode.iris.build;

import static dev.gecode.iris.build.Iris.*;
import static java.nio.charset.StandardCharsets.UTF_8;
import static java.util.Objects.requireNonNull;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import dev.gecode.iris.Data;
import dev.gecode.iris.Field;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Library;
import dev.gecode.iris.Params;
import dev.gecode.iris.ReadOptions;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import dev.gecode.iris.Values;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

/** What {@link Data#get(Field)} returns for each kind of handle. */
class ReadingTest {
  private static final BigInteger BIG = new BigInteger("123456789012345678901234567890");

  private static void mismatch(Data data, Field<?> handle, String reason) {
    var error = assertThrows(IllegalArgumentException.class, () -> data.get(handle));
    assertTrue(String.valueOf(error.getMessage()).contains(reason), error.getMessage());
  }

  @Test
  void eachFactoryReadsItsJavaType() {
    Spec spec =
        Spec.parse(
            """
            i: int
            is: [2] int
            iss: [2] [2] int
            isss: [1] [1] [2] int
            f: float
            fs: [2] float
            b: bigint
            bs: [2] bigint
            w: word
            ws: [2] word
            r: { x: int }
            rs: [2] { x: int }
            t: choice { "a" => a { y: int } }
            m: matrix[1, 2] int
            fm: matrix[1, 2] float
            bm: matrix[1, 2] bigint
            ok = i > 0
            """);
    Data data =
        spec.read(
            "1  1 2  1 2 3 4  5 6  1.5  0.5 2.5  %s  1 %1$s  x  y z  7  8 9  a 3  1 2  1.5 2  4 5"
                .formatted(BIG));
    assertEquals(1, data.get(intField("i")));
    assertArrayEquals(new long[] {1, 2}, data.get(int1("is")));
    assertArrayEquals(new long[] {3, 4}, data.get(int2("iss")).get(1));
    assertArrayEquals(new long[] {5, 6}, data.get(int3("isss")).get(0).get(0));
    assertEquals(1.5, data.get(floatField("f")));
    assertArrayEquals(new double[] {0.5, 2.5}, data.get(float1("fs")));
    assertEquals(BIG, data.get(bigintField("b")));
    assertEquals(List.of(BigInteger.ONE, BIG), data.get(bigint1("bs")));
    assertEquals("x", data.get(stringField("w")));
    assertEquals(List.of("y", "z"), data.get(string1("ws")));
    assertEquals(true, data.get(boolField("ok")));
    Value.RecordValue record = data.get(recordField("r"));
    assertEquals("{\"x\":7}", record.toString());
    assertEquals(2, data.get(record1("rs")).size());
    assertArrayEquals(new long[] {8, 9}, data.get(int1("rs.x")));
    assertEquals("a", data.get(variantField("t")).tag());
    assertEquals(3, data.get(intField("t.y")));
    assertArrayEquals(new long[] {1, 2}, data.get(intMatrixField("m")).toLongArray());
    assertEquals(2.0, data.get(floatMatrixField("fm")).getDouble(0, 1));
    assertEquals(BigInteger.valueOf(5), data.get(bigintMatrixField("bm")).getBigInteger(0, 1));
  }

  @Test
  void aBuiltSpecReadsThroughTheHandlesItWasBuiltWith() {
    var n = intField("n");
    var m = int1("jobs.m");
    var duration = int2("jobs.steps.duration");
    Runnable job =
        () -> {
          read(m, atLeast(0));
          read(record2("jobs.steps"), array(m, block(() -> read(duration, atLeast(0)))));
        };
    Data data =
        spec(
                () -> {
                  read(n, atLeast(1));
                  read(record1("jobs"), array(n, line(block(job))));
                })
            .read("2\n2 4 3\n0\n");
    assertEquals(2, data.get(n));
    assertArrayEquals(new long[] {2, 0}, data.get(m));
    assertArrayEquals(new long[] {4, 3}, data.get(duration).get(0));
    assertArrayEquals(new long[0], data.get(duration).get(1));
  }

  @Test
  void handlesBelowAPrefixAreThoseOfTheWholePath() throws ReflectiveOperationException {
    Under steps = under("jobs").under("steps");
    assertEquals("jobs.steps.machine", steps.int2("machine").path());
    assertEquals("jobs.steps.a.b", steps.dynamic("a.b").path());
    Data data = Spec.parse("rs: [2] { p: { a: int, b: word } }").read("1 x 2 y");
    assertArrayEquals(new long[] {1, 2}, data.get(under("rs.p").int1("a")));
    assertEquals(List.of("x", "y"), data.get(under("rs.p").string1("b")));
    assertThrows(BuildException.class, () -> under("a."));
    assertThrows(BuildException.class, () -> steps.int1("_"));

    int factories = 0;
    for (Method factory : Under.class.getDeclaredMethods()) {
      if (!Modifier.isPublic(factory.getModifiers()) || factory.getName().equals("under")) {
        continue;
      }
      Method whole = Iris.class.getMethod(factory.getName(), factory.getParameterTypes());
      assertEquals(whole.getGenericReturnType(), factory.getGenericReturnType());
      boolean open = factory.getParameterCount() == 2;
      var below =
          (Entry<?, ?, ?>) (open ? factory.invoke(steps, "x", 4) : factory.invoke(steps, "x"));
      var same =
          (Entry<?, ?, ?>)
              (open ? whole.invoke(null, "jobs.steps.x", 4) : whole.invoke(null, "jobs.steps.x"));
      assertEquals(same.handle, below.handle);
      factories++;
    }
    assertEquals(81, factories);
  }

  /** An array without elements has the type that its handle promises. */
  @Test
  void arraysWithoutElementsAreEmpty() {
    Data data =
        Spec.parse("rs: [0] {\na: int\nb: float\nc: word\nd: [2] int\ne: bigint\n}").read("");
    assertArrayEquals(new long[0], data.get(int1("rs.a")));
    assertArrayEquals(new double[0], data.get(float1("rs.b")));
    assertEquals(List.of(), data.get(string1("rs.c")));
    assertEquals(List.of(), data.get(int2("rs.d")));
    assertEquals(List.of(), data.get(bigint1("rs.e")));
    assertEquals(List.of(), data.get(record1("rs")));
    assertEquals(0, data.get(dynamic("rs.a")).size());
  }

  @Test
  void listsAreUnmodifiable() {
    Data data = Spec.parse("ws: [2] word\niss: [2] [1] int").read("a b 1 2");
    assertThrows(
        UnsupportedOperationException.class, () -> data.get(string1("ws")).set(0, "changed"));
    assertThrows(UnsupportedOperationException.class, () -> data.get(int2("iss")).add(new long[0]));
    data.get(int2("iss")).get(0)[0] = 9;
    assertEquals(1, data.get(int2("iss")).get(0)[0]);
  }

  @Test
  void anAbsentOptionalFieldIsNull() {
    var o = optional(intField("o"));
    var xs = optionalInt1("xs");
    var rows = optionalInt1("rows.a");
    Spec spec =
        spec(() ->
            sections(
                untilEof(),
                () -> {
                  arm(o, "O", optional(), intType());
                  arm(xs, after("XS"), optional(), array(2, intType()));
                  arm(
                      optionalRecord1("rows"),
                      "ROW",
                      keyed(range(1, 3), () -> read(rows, intType())));
                }));
    Data none = spec.read("ROW 1 4\nROW 3 6\n");
    assertNull(none.get(o));
    assertNull(none.get(xs));
    assertEquals(Arrays.asList(4L, null, 6L), none.get(rows));
    Data all = spec.read("O 1\nXS\n2 3\n");
    assertEquals(1L, all.get(o));
    assertEquals(List.of(2L, 3L), all.get(xs));
  }

  /** A field that is absent as a whole keeps the arrays of its elements. */
  @Test
  void aFieldThatIsAbsentAsAWholeIsNullOrAsItIs() {
    IntField<long @Nullable []> xs = optional(int1("xs"));
    var grid = optional(float2("box.grid"));
    var names = optional(string1("box.names"));
    Spec spec =
        spec(() ->
            sections(
                untilEof(),
                () -> {
                  arm(xs, after("XS"), optional(), array(2, intType()));
                  arm(
                      optional(recordField("box")),
                      after("BOX"),
                      optional(),
                      block(() -> {
                        read(grid, array(1, array(2, floatType())));
                        read(names, array(1, word()));
                      }));
                }));
    Data none = spec.read("");
    assertNull(none.get(xs));
    assertNull(none.get(grid));
    assertNull(none.get(names));
    Data all = spec.read("XS\n2 3\nBOX\n1 2 a\n");
    assertArrayEquals(new long[] {2, 3}, all.get(xs));
    assertArrayEquals(new double[] {1, 2}, requireNonNull(all.get(grid)).get(0));
    assertEquals(List.of("a"), all.get(names));
    assertEquals(List.of(2L, 3L), all.get(optionalInt1("xs")));

    Data rows =
        Spec.parse("sections until eof {\n rows: \"R\" keyed 1..2 of { a: int }\n}")
            .read("R 1 4\n");
    var failure =
        assertThrows(IllegalArgumentException.class, () -> rows.get(optional(int1("rows.a"))));
    assertEquals(
        "'rows.a' can be absent below an array after a successful read, so it needs an optional"
            + " handle for its number of arrays, not optional(...)",
        failure.getMessage());
  }

  /** NullAway refuses {@code optional} around another optional handle. */
  @Test
  void onlyAHandleOfFixedDepthBecomesOptional() {
    for (Executable call :
        List.<Executable>of(() -> optional(intN("a", 1)), () -> optional(intN("a", 4)))) {
      var failure = assertThrows(IllegalArgumentException.class, call);
      assertEquals("the handle of 'a' is optional already", failure.getMessage());
    }
  }

  /** The handles of {@code shape}: one for the variant and one for a field of each arm. */
  private static Spec shapes() {
    return spec(() -> {
      Runnable arms =
          () -> {
            whenLine(
                pattern("circle {}", capture(optional(intField("shape.r")), intType())),
                "circle",
                () -> {});
            whenLine(
                pattern("square {}", capture(optional(intField("shape.w")), intType())),
                "square",
                () -> {});
          };
      read(variantField("shape"), choice(arms));
    });
  }

  @Test
  void aFieldOfOneArmIsNullInTheOthers() {
    Data data = shapes().read("circle 3\n");
    assertEquals("circle", data.get(variantField("shape")).tag());
    assertEquals(3L, data.get(optional(intField("shape.r"))));
    assertNull(data.get(optional(intField("shape.w"))));
    mismatch(data, intField("shape.r"), "shape.r");
    mismatch(data, optional(floatField("shape.r")), "shape.r");
  }

  @Test
  void armsWithDifferentTypesReadThroughADynamicHandle() {
    Runnable arms =
        () -> {
          when(
              "a",
              "a",
              () -> {
                read(intField("t.y"), intType());
                check(intField("t.y").gt(0), "positive");
              });
          when(
              "b",
              "b",
              () -> {
                read(floatField("t.y"), floatType());
                check(floatField("t.y").gt(0), "positive");
              });
        };
    Builder builder = builder(() -> read(variantField("t"), choice(arms)));
    assertTrue(builder.source().contains("check y > 0.0 \"positive\""), builder.source());
    Data first = builder.build().read("a 3");
    Data second = builder.build().read("b 2.5");
    assertEquals(new Value.IntValue(3), first.get(dynamic("t.y")).value());
    assertEquals(new Value.FloatValue(2.5), second.get(dynamic("t.y")).value());
    mismatch(first, intField("t.y"), "t.y");
    mismatch(second, floatField("t.y"), "t.y");
  }

  @Test
  void armsWithDifferentDepthsReadThroughAHandleOfAnyDepth() {
    Runnable arms =
        () -> {
          when("a", "a", () -> read(int1("t.y"), intType()));
          when("b", "b", () -> read(int2("t.y"), array(2, intType())));
        };
    Data data = spec(() -> read(variant1("t"), array(2, choice(arms)))).read("b 5 6 a 3");
    Values rows = data.get(dynamic("t.y"));
    assertEquals("[[5,6],3]", rows.toString());
    assertTrue(rows.get(0).isArray());
    assertEquals(new Value.IntValue(6), rows.get(0).get(1).value());
    assertEquals(new Value.IntValue(3), rows.get(1).value());
    mismatch(data, int1("t.y"), "t.y");
  }

  /** A path below a value that is no record in another arm is absent there. */
  @Test
  void aFieldBelowARecordOfOneArmIsAbsentInTheOther() {
    var z = optional(intField("t.y.z"));
    Runnable arms =
        () -> {
          when("a", "a", () -> read(intField("t.y"), intType()));
          when("b", "b", () -> read(recordField("t.y"), block(() -> read(z, intType()))));
        };
    Spec spec = spec(() -> read(variantField("t"), choice(arms)));
    assertNull(spec.read("a 3").get(z));
    assertEquals(4L, spec.read("b 4").get(z));
    assertEquals("3", spec.read("a 3").get(dynamic("t.y")).toString());
    assertEquals("{\"z\":4}", spec.read("b 4").get(dynamic("t.y")).toString());
  }

  /** The handle states the presence in the result, where the other arm has no such field. */
  @Test
  void aSectionWithADefaultInsideAnArmIsOptionalOutsideIt() {
    var w = optional(intField("t.w"));
    var tag = variantField("t");
    Runnable arms =
        () -> {
          when("a", "a", () -> sections(until("END"), () -> arm(w, "W", intType().withDefault(7))));
          when("b", "b", () -> {});
        };
    Spec spec = spec(() -> read(tag, choice(arms)));
    assertEquals(7L, spec.read("a\nEND\n").get(w));
    assertEquals(3L, spec.read("a\nW 3\nEND\n").get(w));
    assertNull(spec.read("b\n").get(w));
    var failure =
        assertThrows(
            BuildException.class,
            () ->
                spec(() ->
                    read(
                        tag,
                        choice(() -> {
                          when(
                              "a",
                              "a",
                              () ->
                                  sections(
                                      until("END"),
                                      () -> arm(intField("t.w"), "W", intType().withDefault(7))));
                          when("b", "b", () -> {});
                        }))));
    assertEquals(BuildException.Kind.PRESENCE, failure.kind());
  }

  /**
   * The text that the next test builds. The builder of each language has the test, with the same
   * text.
   */
  @Test
  void armsThatReadTheRestOfTheLabelLineGiveTheirHandles() {
    var size = int1("size");
    var w = int2("boxes.w");
    var slot = optionalString2("slot");
    Runnable arms =
        () -> {
          arm(size, "SIZE", array(2, intType()));
          arm(record2("boxes"), "BOX", many(), openArray(() -> read(w, intType())));
          discardArm("SKIP", array(2, intType()));
          arm(slot, "SLOT", keyed(range(1, 2), array(2, word())));
        };
    Data data =
        spec(() -> sections(untilEof(), arms))
            .read("SIZE 3 4\nBOX 1 2\nBOX\nSKIP 1 2\nSLOT 2 a b\n");
    assertArrayEquals(new long[] {3, 4}, data.get(size));
    assertArrayEquals(new long[] {1, 2}, data.get(w).getFirst());
    assertArrayEquals(new long[] {}, data.get(w).getLast());
    assertEquals(Arrays.asList(null, List.of("a", "b")), data.get(slot));
  }

  private static final String SECTION_PRESENCE =
      """
      rows: [3] choice {
        line "FULL" => full {
          sections until "END" {
            cap: "CAP" int default 4
            optional name: "NAME" word
            required when cap > 4 why: "WHY" word
            many tags: "TAG" word
            weights: "W" keyed 1..2 of int default 1
            slots: "S" keyed 1..2 of int
            optional tail: after "TAIL" {
              sections until "DONE" {
                limit: "LIMIT" int default 9
              }
            }
          }
          inner: choice {
            line "DEEP" => deep {
              sections until "END" {
                level: "LEVEL" int default 2
              }
            }
            line "FLAT" => flat {}
          }
        }
        line "SHORT" => short {
          sections until "END" {
            cap: "CAP" int default 3
          }
        }
      }
      """;

  @Test
  void aSectionArmInAChoiceArmIsOptionalWithAnyModifier() {
    var cap = int1("rows.cap"); // Every arm of the choice has one.
    var name = optionalString1("rows.name");
    var why = optionalString1("rows.why");
    var tags = optionalString2("rows.tags");
    var weights = optionalInt2("rows.weights");
    var slots = optionalInt2("rows.slots");
    var limit = optionalInt1("rows.tail.limit");
    var level = optionalInt1("rows.inner.level");
    Runnable tail =
        () -> sections(until("DONE"), () -> arm(limit, "LIMIT", intType().withDefault(9)));
    Runnable full =
        () -> {
          arm(cap, "CAP", intType().withDefault(4));
          arm(name, "NAME", optional(), word());
          arm(why, "WHY", requiredWhen(cap.gt(4)), word());
          arm(tags, "TAG", many(), word());
          arm(weights, "W", keyed(range(1, 2), intType().withDefault(1)));
          arm(slots, "S", keyed(range(1, 2), intType()));
          arm(optionalRecord1("rows.tail"), after("TAIL"), optional(), block(tail));
        };
    Runnable inner =
        () -> {
          whenLine(
              "DEEP",
              "deep",
              () -> sections(until("END"), () -> arm(level, "LEVEL", intType().withDefault(2))));
          whenLine("FLAT", "flat", () -> {});
        };
    Runnable arms =
        () -> {
          whenLine(
              "FULL",
              "full",
              () -> {
                sections(until("END"), full);
                read(optionalVariant1("rows.inner"), choice(inner));
              });
          whenLine(
              "SHORT",
              "short",
              () -> sections(until("END"), () -> arm(cap, "CAP", intType().withDefault(3))));
        };
    Builder builder = builder(() -> read(variant1("rows"), array(3, choice(arms))));
    assertEquals(SECTION_PRESENCE, builder.source());
    Data data =
        builder
            .build()
            .read(
                """
                FULL
                CAP 5
                WHY big
                TAG a
                W 2 7
                S 1 8
                TAIL
                DONE
                END
                DEEP
                END
                SHORT
                END
                FULL
                END
                FLAT
                """);
    assertArrayEquals(new long[] {5, 3, 4}, data.get(cap));
    assertEquals(Arrays.asList(null, null, null), data.get(name));
    assertEquals(Arrays.asList("big", null, null), data.get(why));
    assertEquals(Arrays.asList(List.of("a"), null, List.of()), data.get(tags));
    assertEquals(Arrays.asList(List.of(1L, 7L), null, List.of(1L, 1L)), data.get(weights));
    assertEquals(
        Arrays.asList(Arrays.asList(8L, null), null, Arrays.asList(null, null)), data.get(slots));
    assertEquals(Arrays.asList(9L, null, null), data.get(limit));
    assertEquals(Arrays.asList(2L, null, null), data.get(level));
  }

  @Test
  void dynamicHandlesReadValues() {
    Data data = Spec.parse("n: int\nxs: [2] [2] int").read("1 1 2 3 4");
    Values n = data.get(dynamic("n"));
    assertTrue(n.isPresent());
    assertFalse(n.isArray());
    assertEquals(new Value.IntValue(1), n.value());
    Values xs = data.get(intN("xs", 2));
    assertEquals(2, xs.size());
    List<String> rows = new ArrayList<>();
    xs.forEach(row -> rows.add(row.toString()));
    assertEquals(List.of("[1,2]", "[3,4]"), rows);
    assertEquals("[[1,2],[3,4]]", xs.value().toString());
    Data records = Spec.parse("rs: [2] { x: int }").read("5 6");
    Values x = records.get(dynamic("rs.x"));
    assertEquals("[5,6]", x.toString());
    assertThrows(IllegalStateException.class, x::value);
    assertThrows(IllegalStateException.class, () -> x.get(0).size());
    assertThrows(IndexOutOfBoundsException.class, () -> x.get(2));
    Values absent = shapes().read("circle 3\n").get(dynamic("shape.w"));
    assertFalse(absent.isPresent());
    assertEquals("null", absent.toString());
    assertThrows(IllegalStateException.class, absent::value);
  }

  @Test
  void aHandleThatDoesNotFitSaysWhy() {
    Data data = Spec.parse("n: int\nxs: [n] int").read("2 5 6");
    mismatch(data, floatField("n"), "'n'");
    mismatch(data, intField("xs"), "'xs'");
    mismatch(data, stringField("n"), "'n'");
    mismatch(data, intField("nowhere"), "'nowhere'");
    mismatch(data, intN("xs", 2), "'xs'");
    assertArrayEquals(new long[] {5, 6}, data.get(int1("xs")));
  }

  @Test
  void localsAreAbsentFromTheResult() {
    var n = intField("n");
    var more = intField("more");
    Spec spec =
        spec(() -> {
          read(n, intType());
          IntExpr twice = let("twice", n.times(2));
          compute(more, twice.plus(1));
        });
    assertEquals("{\"n\":4,\"more\":9}", spec.read("4").root().toString());
    assertEquals(9, spec.read("4").get(more));
    assertEquals(2, spec.schema().fields().size());
  }

  @Test
  void aNamedTypeWithArraysReadsThroughAHandleOfItsDepth() {
    var cells = int2("rows.cells");
    Spec spec =
        spec(() -> {
          Reader<ValueKind.Int> row = defineType("Row", array(2, intType()));
          read(record1("rows"), array(2, block(() -> read(cells, row))));
        });
    assertArrayEquals(new long[] {3, 4}, spec.read("1 2 3 4").get(cells).get(1));
  }

  /** The paths of a type's body start at its record, and its handles are checked where it reads. */
  @Test
  void aNamedTypeOfRecordsReadsThroughTheHandlesOfItsUse() {
    Spec spec =
        spec(() -> {
          Reader<ValueKind.Record> point =
              defineType(
                  "Point",
                  block(() -> {
                    read(intField("x"), intType());
                    read(intField("y"), atLeast(intField("x")));
                  }));
          read(recordField("depot"), point);
          read(record1("stops"), array(2, point));
          check(int1("stops.x").at(0).gt(intField("depot.x")), "east");
        });
    Data data = spec.read("0 1 2 3 4 5");
    assertEquals(1, data.get(intField("depot.y")));
    assertArrayEquals(new long[] {2, 4}, data.get(int1("stops.x")));
  }

  @Test
  void parametersTakeTypedArguments() {
    var k = intParam("k");
    var scale = floatParam("scale");
    var mode = stringParam("mode");
    var big = bigintParam("big");
    var y = floatField("y");
    Spec spec =
        spec(() -> {
          param(k, atLeast(1));
          param(scale, floatType().withDefault(2));
          param(mode, word().withDefault("fast"));
          param(big, bigintType().withDefault(0));
          compute(y, scale.times(1.5));
          compute(stringField("m"), mode);
          compute(bigintField("b"), big);
          read(int1("xs"), array(k, intType()));
        });
    Params two = Params.of().with(k, 2L);
    Params all = two.with(scale, 0.1).with(mode, "ab").with(big, BIG);
    Data defaults = spec.read("5 6".getBytes(UTF_8), "input", ReadOptions.of().withParams(two));
    assertEquals(3.0, defaults.get(y));
    Data data = spec.read("5 6".getBytes(UTF_8), "input", ReadOptions.of().withParams(all));
    assertEquals(0.1 * 1.5, data.get(y));
    assertEquals("ab", data.get(stringField("m")));
    assertEquals(BIG, data.get(bigintField("b")));
    ReadOptions none = ReadOptions.of().withParams(Params.of().with(k, 0L));
    assertThrows(IrisException.class, () -> spec.read("".getBytes(UTF_8), "input", none));
  }

  @Test
  void aSpecIsBuiltWithItsLibraries() {
    var x = intField("x");
    List<Library> libraries = List.of(Library.of("Limits").with("top", 9));
    Runnable body = () -> read(x, range(0, library("Limits", "top")));
    assertEquals(9, spec(libraries, body).read("9").get(x));
    assertThrows(IrisException.class, () -> spec(libraries, body).read("10"));
    var failure = assertThrows(BuildException.class, () -> spec(body));
    assertEquals(BuildException.Kind.LANGUAGE, failure.kind());
  }

  /** Handles belong to no builder: one spec's handles read the data of another. */
  @Test
  void handlesPrintTheirPathsAndTypes() {
    assertEquals("a.b", int2("a.b").path());
    assertEquals("a.b: an int below 2 arrays", int2("a.b").toString());
    assertEquals("r: a variant, optional", optional(variantField("r")).toString());
    assertEquals("a: an int below 1 array, optional", optionalInt1("a").toString());
    assertEquals("a: an int below 1 array, optional as a whole", optional(int1("a")).toString());
  }

  /** {@code Field} is open to other classes, which read but do not build. */
  @Test
  void aFieldOfAnotherClassReads() {
    var total =
        new Field<Long>("xs") {
          @Override
          protected Long readFrom(Data data) {
            return Arrays.stream(data.get(int1("xs"))).sum();
          }
        };
    assertEquals(11, Spec.parse("xs: [2] int").read("5 6").get(total));
  }
}
