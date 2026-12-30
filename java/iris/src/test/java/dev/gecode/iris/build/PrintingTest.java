package dev.gecode.iris.build;

import static dev.gecode.iris.build.Iris.*;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import dev.gecode.iris.Library;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executors;
import org.junit.jupiter.api.Test;

/** The text of every production, with parentheses only where precedence needs them. */
class PrintingTest {
  private static void prints(String expected, Runnable body) {
    Builder builder = builder(body);
    assertEquals(expected, builder.source());
    builder.build();
  }

  @Test
  void theOpeningJobShop() {
    var n = intField("n");
    var m = int1("jobs.m");
    var machine = int2("jobs.steps.machine");
    prints(
        """
        n: 1..
        jobs: [n] line {
          m: 0..
          steps: [m] {
            machine: 0..<m
            duration: 0..
          }
          check distinct(steps.machine) "machine used twice"
        }
        """,
        () -> {
          read(n, atLeast(1));
          Runnable step =
              () -> {
                read(machine, atLeast(0).below(m));
                read(int2("jobs.steps.duration"), atLeast(0));
              };
          Runnable job =
              () -> {
                read(m, atLeast(0));
                read(record2("jobs.steps"), array(m, block(step)));
                check(distinct(machine), "machine used twice");
              };
          read(record1("jobs"), array(n, line(block(job))));
        });
  }

  @Test
  void settingsAndParameters() {
    var k = intParam("k");
    var scale = floatParam("scale");
    var x = intField("x");
    prints(
        """
        format "demo"
        comment "#" "%"
        stop "EOF"
        ignore blank lines
        separators ",;"
        param k: int
        param scale: float = 1.5
        param big: bigint = 3n
        param mode: one of "a" | "b" = "a"
        param level: 1..9 = 2
        x: 0..k
        y = 2.0 * scale
        check x <= k "too big"
        """,
        () -> {
          format("demo");
          comment("#", "%");
          stop("EOF");
          ignoreBlankLines();
          separators(",;");
          param(k, intType());
          param(scale, floatType().withDefault(1.5));
          param(bigintParam("big"), bigintType().withDefault(3));
          param(stringParam("mode"), oneOf("a", "b").withDefault("a"));
          param(intParam("level"), range(1, 9).withDefault(2));
          read(x, range(0, k));
          compute(floatField("y"), lit(2.0).times(scale));
          check(x.le(k), "too big");
        });
  }

  @Test
  void scalars() {
    prints(
        """
        a: int subtract 1
        b: ..<5
        c: ..5
        d: -3..<3
        e: bigint
        f: decimal places 2
        g: decimal places 2 <= 500
        h: decimal places 1 in 0..<10
        i: word
        j: one of "a" | "b"
        k: one of "x" | "y" as indices from 1
        l: line rest
        m: 0.. subtract 1
        n: decimal places 3 < a
        o: decimal places 3 > -1
        """,
        () -> {
          read(intField("a"), intType().subtract(1));
          read(intField("b"), below(5));
          read(intField("c"), atMost(5));
          read(intField("d"), atLeast(-3).below(3));
          read(bigintField("e"), bigintType());
          read(intField("f"), decimal(2));
          read(intField("g"), decimal(2).le(500));
          read(intField("h"), decimal(1).within(atLeast(0).below(10)));
          read(stringField("i"), word());
          read(stringField("j"), oneOf("a", "b"));
          read(intField("k"), oneOf("x", "y").asIndicesFrom(1));
          read(stringField("l"), line(rest()));
          read(intField("m"), atLeast(0).subtract(1));
          read(intField("n"), decimal(3).lt(intField("a")));
          read(intField("o"), decimal(3).gt(-1));
        });
  }

  @Test
  void rangesReadTheTypeOfTheirEnds() {
    var lo = floatField("lo");
    var big = bigintField("big");
    prints(
        """
        lo: float
        big: bigint
        x: lo..1.5
        y: ..<0.0
        z: 1n..<9n
        u: 1n..<big
        v: big..
        w: ..big + 1n
        """,
        () -> {
          read(lo, floatType());
          read(big, bigintType());
          read(floatField("x"), floatRange(lo, 1.5));
          read(floatField("y"), floatBelow(0));
          read(bigintField("z"), bigintAtLeast(1).below(9));
          read(bigintField("u"), bigintAtLeast(BigInteger.ONE).below(big));
          read(bigintField("v"), bigintAtLeast(big));
          read(bigintField("w"), bigintAtMost(big.plus(1)));
        });
  }

  @Test
  void arraysAndTheirCounts() {
    var n = intField("n");
    prints(
        """
        n: int
        a: [n] [n as i] 0..i
        b: [0..] int
        c: [] line raw
        d: [until blank] line raw
        e: [until blank or eof] line raw
        f: [until "END"] word
        g: [until -1] int
        h: [until 0n] bigint
        k: line chars
        l: line chars "ab" as indices from 0
        m: [3] [n + 1] int
        o: [2 as row] 0..row
        """,
        () -> {
          read(n, intType());
          read(int2("a"), array(n, array(n, i -> range(0, i))));
          read(int1("b"), array(atLeast(0), intType()));
          read(string1("c"), openArray(line(raw())));
          read(string1("d"), arrayUntilBlank(line(raw())));
          read(string1("e"), arrayUntilBlankOrEof(line(raw())));
          read(string1("f"), arrayUntil("END", word()));
          read(int1("g"), arrayUntil(-1, intType()));
          read(bigint1("h"), arrayUntil(BigInteger.ZERO, bigintType()));
          read(string1("k"), line(chars()));
          read(int1("l"), line(chars("ab").asIndicesFrom(0)));
          read(int2("m"), array(3, array(n.plus(1), intType())));
          read(int1("o"), array(lit(2), "row", row -> range(0, row)));
        });
  }

  @Test
  void matricesAndLayouts() {
    var n = intField("n");
    var layout = stringField("layout");
    prints(
        """
        n: int
        a: matrix[n, n] int
        b: matrix[n, 2] float strict
        c: matrix[n, n] int wrapped
        layout: layouts {
          "FULL" => full
          "LOWER_ROW" => lower diagonal by rows
        }
        d: matrix[n, n] int layout layout
        e: matrix[n, n] bigint
        """,
        () -> {
          read(n, intType());
          read(intMatrixField("a"), matrix(n, n, intType()));
          read(floatMatrixField("b"), matrix(n, lit(2), floatType()).strict());
          read(intMatrixField("c"), matrix(n, n, intType()).wrapped());
          read(
              layout,
              layouts(
                  layout("FULL", Layout.Packing.FULL),
                  layout("LOWER_ROW", Layout.Packing.LOWER_DIAGONAL_BY_ROWS)));
          read(intMatrixField("d"), matrix(n, n, intType()).layout(layout));
          read(bigintMatrixField("e"), matrix(n, n, bigintType()));
        });
  }

  @Test
  void everyPackingPrints() {
    Layout[] all =
        Arrays.stream(Layout.Packing.values())
            .map(packing -> layout(packing.name(), packing))
            .toArray(Layout[]::new);
    prints(
        """
        l: layouts {
          "FULL" => full
          "LOWER_BY_ROWS" => lower by rows
          "LOWER_BY_COLUMNS" => lower by columns
          "LOWER_DIAGONAL_BY_ROWS" => lower diagonal by rows
          "LOWER_DIAGONAL_BY_COLUMNS" => lower diagonal by columns
          "UPPER_BY_ROWS" => upper by rows
          "UPPER_BY_COLUMNS" => upper by columns
          "UPPER_DIAGONAL_BY_ROWS" => upper diagonal by rows
          "UPPER_DIAGONAL_BY_COLUMNS" => upper diagonal by columns
        }
        """,
        () -> read(stringField("l"), layouts(all)));
  }

  @Test
  void lineStatementsAndPatterns() {
    prints(
        """
        expect "p"
        skip blank lines
        line "p cnf {vars:0..} {clauses:0..}"
        line "size={_:int}x{t:int} {{literal}} ..."
        line {
          expect "q"
          w: int
        }
        line of "*"
        h: line "a={a:int}"
        """,
        () -> {
          expect("p");
          skipBlankLines();
          readLine(
              "p cnf {} {}",
              capture(intField("vars"), atLeast(0)),
              capture(intField("clauses"), atLeast(0)));
          readLine(
              "size={}x{} {{literal}} ...", ignored(intType()), capture(intField("t"), intType()));
          readLine(() -> {
            expect("q");
            read(intField("w"), intType());
          });
          lineOf("*");
          read(recordField("h"), line("a={}", capture(intField("h.a"), intType())));
        });
  }

  @Test
  void aCapturedReaderIsEscapedInsideItsPattern() {
    prints(
        """
        line "{x:one of \\"a\\" | \\"b\\\\\\\\c\\"} \\"{_:one of \\"q\\"}"
        """,
        () ->
            readLine(
                "{} \"{}", capture(stringField("x"), oneOf("a", "b\\c")), ignored(oneOf("q"))));
  }

  @Test
  void typesBlocksAndConditionals() {
    var flag = intField("flag");
    prints(
        """
        type Size = 1..<37
        type Row = [3] int
        flag: Size
        r: Row
        empty: {}
        _: int
        v: if flag > 3 then {
          z: word
        } else {
          z: word
        }
        s: line "{a:Size}"
        """,
        () -> {
          Scalar<ValueKind.Int> size = defineType("Size", atLeast(1).below(37));
          Reader<ValueKind.Int> row = defineType("Row", array(3, intType()));
          read(flag, size);
          read(int1("r"), row);
          read(recordField("empty"), block(() -> {}));
          discard(intType());
          Reader<ValueKind.Record> z = block(() -> read(stringField("v.z"), word()));
          read(recordField("v"), ifThenElse(flag.gt(3), z, z));
          read(recordField("s"), line("{}", capture(intField("s.a"), size)));
        });
  }

  @Test
  void keyedRowsAndChoices() {
    var n = intField("n");
    prints(
        """
        n: int
        rows: keyed n by id from 1 line {
          id: int
          value: int
        }
        shape: choice {
          line "circle" => circle {
            r: float
          }
          line "box {w:int}" => box {}
          otherwise => other {
            text: line raw
          }
        }
        """,
        () -> {
          read(n, intType());
          read(
              record1("rows"),
              keyed(
                  n,
                  int1("rows.id"),
                  1,
                  () -> {
                    read(int1("rows.id"), intType());
                    read(int1("rows.value"), intType());
                  }));
          Runnable shapes =
              () -> {
                whenLine(
                    "circle", "circle", () -> read(optional(floatField("shape.r")), floatType()));
                whenLine(
                    pattern("box {}", capture(optional(intField("shape.w")), intType())),
                    "box",
                    () -> {});
                otherwise("other", () -> read(optional(stringField("shape.text")), line(raw())));
              };
          read(variantField("shape"), choice(shapes));
        });
  }

  @Test
  void sectionsAndTheirArms() {
    var n = intField("n");
    prints(
        """
        n: int
        sections until "END" skip other {
          name: "NAME" rest
          optional size: "SIZE" | "DIM" int
          many note: "NOTE" rest
          w: "W" int default 0
          required when n > 0 data: "DATA" {
            values: [n] int
          }
          tail: after "TAIL" line raw
          slot: "SLOT" keyed 1..n of int
          full: "FULL" keyed 1..n of int default 7
          rows: "ROW" keyed 1..n of {
            a: int
          }
          _: "TYPE" word
          many _: "MORE" word
          optional _: after "BOX" | "BAG" [2] int
          many cells: after "CELLS" matrix[1, 2] int
        }
        """,
        () -> {
          read(n, intType());
          Runnable arms =
              () -> {
                arm(stringField("name"), "NAME", rest());
                arm(optional(intField("size")), labels("SIZE", "DIM"), optional(), intType());
                arm(string1("note"), "NOTE", many(), rest());
                arm(intField("w"), "W", intType().withDefault(0));
                arm(
                    optional(recordField("data")),
                    "DATA",
                    requiredWhen(n.gt(0)),
                    block(() -> read(optionalInt1("data.values"), array(n, intType()))));
                arm(stringField("tail"), after("TAIL"), line(raw()));
                arm(optionalInt1("slot"), "SLOT", keyed(range(1, n), intType()));
                arm(int1("full"), "FULL", keyed(range(1, n), intType().withDefault(7)));
                arm(
                    optionalRecord1("rows"),
                    "ROW",
                    keyed(range(1, n), () -> read(optionalInt1("rows.a"), intType())));
                discardArm("TYPE", word());
                discardArm("MORE", many(), word());
                discardArm(after("BOX", "BAG"), optional(), array(2, intType()));
                arm(intMatrix1("cells"), after("CELLS"), many(), matrix(1, 2, intType()));
              };
          sections(until("END"), skipOther(), arms);
        });
  }

  /** Without {@code after} an arm takes every reader for the rest of the label's line. */
  @Test
  void armsThatReadTheRestOfTheLabelLine() {
    prints(
        """
        type Pair = [2] int
        sections until eof {
          size: "SIZE" [2] int
          many boxes: "BOX" [] {
            w: int
          }
          optional move: "MOVE" choice {
            "go" => go {}
          }
          grid: "GRID" matrix[1, 2] int
          title: "TITLE" raw
          slot: "SLOT" keyed 1..2 of Pair
          row: "ROW" keyed 1..2 of [2] int
          _: "SKIP" [2] int
          _: "OLD" keyed 1..2 of [2] int
          _: "OLDER" keyed 1..2 of int default 0
        }
        """,
        () -> {
          Reader<ValueKind.Int> pair = defineType("Pair", array(2, intType()));
          Reader<ValueKind.Int> two = array(2, intType());
          Runnable arms =
              () -> {
                arm(int1("size"), "SIZE", two);
                arm(
                    record2("boxes"),
                    "BOX",
                    many(),
                    openArray(() -> read(int2("boxes.w"), intType())));
                arm(
                    optional(variantField("move")),
                    "MOVE",
                    optional(),
                    choice(() -> when("go", "go", () -> {})));
                arm(intMatrixField("grid"), "GRID", matrix(1, 2, intType()));
                arm(stringField("title"), "TITLE", raw());
                arm(optionalInt2("slot"), "SLOT", keyed(range(1, 2), pair));
                arm(optionalInt2("row"), "ROW", keyed(range(1, 2), two));
                discardArm("SKIP", two);
                discardArm("OLD", keyed(range(1, 2), two));
                discardArm("OLDER", keyed(range(1, 2), intType().withDefault(0)));
              };
          sections(untilEof(), arms);
        });
  }

  /** A statement, an arm, a line and an array take the body of a record without {@code block}. */
  @Test
  void aBodyStandsForTheReaderOfARecord() {
    var n = intField("n");
    Runnable x = () -> read(intField("x"), intType());
    prints(
        """
        type T = {
          x: int
        }
        n: int
        a: {
          m: int
        }
        _: {
          x: int
        }
        b: line {
          m: int
        }
        c: [n] {
          m: int
        }
        d: [2] line {
          m: int
        }
        sections until "END" {
          e: "E" {
            m: int
          }
          f: "F" | "G" {
            m: int
          }
          g: after "H" {
            m: int
          }
          optional h: "I" {
            m: int
          }
          optional i: "J" | "K" {
            m: int
          }
          optional j: after "L" {
            m: int
          }
          _: "M" {
            x: int
          }
          _: "N" | "O" {
            x: int
          }
          _: after "P" {
            x: int
          }
          optional _: "Q" {
            x: int
          }
          optional _: "R" | "S" {
            x: int
          }
          optional _: after "U" {
            x: int
          }
        }
        k: line [1..] {
          m: int
        }
        o: line [] {
          m: int
        }
        p: [until blank] line {
          m: int
        }
        q: [until blank or eof] line {
          m: int
        }
        """,
        () -> {
          defineType("T", x);
          read(n, intType());
          read(recordField("a"), m("a"));
          discard(x);
          read(recordField("b"), line(m("b")));
          read(record1("c"), array(n, m("c")));
          read(record1("d"), array(2, line(m("d"))));
          sections(
              until("END"),
              () -> {
                arm(recordField("e"), "E", m("e"));
                arm(recordField("f"), labels("F", "G"), m("f"));
                arm(recordField("g"), after("H"), m("g"));
                arm(optional(recordField("h")), "I", optional(), m("h"));
                arm(optional(recordField("i")), labels("J", "K"), optional(), m("i"));
                arm(optional(recordField("j")), after("L"), optional(), m("j"));
                discardArm("M", x);
                discardArm(labels("N", "O"), x);
                discardArm(after("P"), x);
                discardArm("Q", optional(), x);
                discardArm(labels("R", "S"), optional(), x);
                discardArm(after("U"), optional(), x);
              });
          read(record1("k"), line(array(atLeast(1), m("k"))));
          read(record1("o"), line(openArray(m("o"))));
          read(record1("p"), arrayUntilBlank(line(m("p"))));
          read(record1("q"), arrayUntilBlankOrEof(line(m("q"))));
        });
  }

  /** The body of a record that has a field {@code m}. */
  private static Runnable m(String record) {
    return () -> read(dynamic(record + ".m"), intType());
  }

  /** The type of a sum follows from its lambda, also where the local's type is inferred. */
  @Test
  void aLocalCanNameTheSumOfAComprehension() {
    var xs = int1("xs");
    prints(
        """
        xs: [2] int
        let total = sum(x in xs: x * x)
        check total > 0 "a zero"
        """,
        () -> {
          read(xs, array(2, intType()));
          var total = let("total", over(xs).sum(x -> x.times(x)));
          check(total.gt(0), "a zero");
        });
  }

  @Test
  void countsAndShapesOfPlainNumbers() {
    prints(
        """
        rows: keyed 2 by id from 1 line {
          id: int
          m: matrix[1, 2] int
        }
        """,
        () -> {
          var id = int1("rows.id");
          read(
              record1("rows"),
              keyed(
                  2,
                  id,
                  1,
                  () -> {
                    read(id, intType());
                    read(intMatrix1("rows.m"), matrix(1, 2, intType()));
                  }));
        });
  }

  @Test
  void sectionsUntilTheEndOfTheInput() {
    prints(
        """
        sections until eof {
          x: "X" int
        }
        """,
        () -> sections(untilEof(), () -> arm(intField("x"), "X", intType())));
  }

  @Test
  void theEndOfSectionsCanCapture() {
    prints(
        """
        sections until "{n:1..} end" {
          optional x: "X" int
        }
        y: [n] int
        """,
        () -> {
          sections(
              until("{} end", capture(intField("n"), atLeast(1))),
              () -> arm(optional(intField("x")), "X", optional(), intType()));
          read(int1("y"), array(intField("n"), intType()));
        });
  }

  @Test
  void instancesWithACountAndAKey() {
    var n = intField("n");
    var id = stringField("id");
    prints(
        """
        n: int
        instances n key id {
          id: word
          x: int
        }
        """,
        () -> {
          read(n, intType());
          instances(
              n,
              key(id),
              () -> {
                read(id, word());
                read(intField("x"), intType());
              });
        });
    prints(
        """
        instances {
          x: int
        }
        """,
        () -> instances(() -> read(intField("x"), intType())));
    prints(
        """
        instances key head.name {
          head: line "{name:word}"
        }
        """,
        () -> {
          var name = stringField("head.name");
          instances(key(name), () -> read(recordField("head"), line("{}", capture(name, word()))));
        });
    // The key is a field of the instance, whatever has its name outside.
    prints(
        """
        let name = "outer"
        instances key name {
          name: word
        }
        """,
        () -> {
          let("name", lit("outer"));
          var name = stringField("name");
          instances(key(name), () -> read(name, word()));
        });
  }

  @Test
  void aCountNamedKeyKeepsItsParentheses() {
    var key = intField("key");
    prints(
        """
        key: int
        instances (key) {
          x: int
        }
        """,
        () -> {
          read(key, intType());
          instances(key, () -> read(intField("x"), intType()));
        });
  }

  @Test
  void expressionsPrintTheParenthesesPrecedenceNeeds() {
    var x = intField("x");
    var y = intField("y");
    var f = floatField("f");
    var xs = int1("xs");
    var grid = int2("grid");
    prints(
        """
        x: int
        y: int
        f: float
        xs: [x] int
        a = (x + y) * (x - y) % 3
        b = x - (y - 1)
        c = -(x + 1)
        d = x < y && !(y == 2 || x != 1)
        e = x + 1 >= y * 2
        g = floor(f) + ceil(f) + round(f / 2.0)
        h = size(xs) + sum(xs) + min(xs) + max(xs)
        grid: [x] [x] int
        k = present(x) && distinct(flatten(grid))
        l = xs[x - 1] + -9007199254740991
        m = -12n + 34n
        o = "text" == "a\\"b"
        p = all(x2 in xs where x2 > 0: x2 < x)
        q = any(v in xs: v == y)
        r = sum(x3 in xs: x3 * sum(x4 in xs: x4))
        let s = x * 2
        t = s / 2
        u = (x < y) == (y > 1)
        v = true || false
        w = (x < y || true) && true
        z = -f * 1.0 - (f + 0.5)
        """,
        () -> {
          read(x, intType());
          read(y, intType());
          read(f, floatType());
          read(xs, array(x, intType()));
          compute(intField("a"), x.plus(y).times(x.minus(y)).rem(3));
          compute(intField("b"), x.minus(y.minus(1)));
          compute(intField("c"), x.plus(1).neg());
          compute(boolField("d"), x.lt(y).and(y.eq(2).or(x.ne(1)).not()));
          compute(boolField("e"), x.plus(1).ge(y.times(2)));
          compute(intField("g"), floor(f).plus(ceil(f)).plus(round(f.div(2))));
          compute(intField("h"), size(xs).plus(sum(xs)).plus(min(xs)).plus(max(xs)));
          read(grid, array(x, array(x, intType())));
          compute(boolField("k"), present(x).and(distinct(flatten(grid))));
          compute(intField("l"), xs.at(x.minus(1)).plus(-9007199254740991L));
          compute(bigintField("m"), lit(BigInteger.valueOf(-12)).plus(34));
          compute(boolField("o"), lit("text").eq("a\"b"));
          compute(boolField("p"), over(xs).filter(v -> v.gt(0)).all(v -> v.lt(x)));
          compute(boolField("q"), over(xs).named("v").any(v -> v.eq(y)));
          compute(intField("r"), over(xs).sum(v -> v.times(over(xs).sum(w -> w))));
          IntExpr s = let("s", x.times(2));
          compute(intField("t"), s.div(2));
          compute(boolField("u"), x.lt(y).eq(y.gt(1)));
          compute(boolField("v"), lit(true).or(lit(false)));
          compute(boolField("w"), x.lt(y).or(lit(true)).and(lit(true)));
          compute(floatField("z"), f.neg().times(1).minus(f.plus(0.5)));
        });
  }

  @Test
  void literalsKeepTheirValues() {
    prints(
        """
        a = -9223372036854775808
        b = 9223372036854775807 - 7
        c = 1.0
        d = 5e-324
        e = -0.0
        f = 1.7976931348623157e308
        g = "tab\\t line\\n quote\\" back\\\\ nul\\u{0} \u00e9"
        h = 170141183460469231731687303715884105728n
        """,
        () -> {
          compute(intField("a"), lit(Long.MIN_VALUE));
          compute(intField("b"), lit(Long.MAX_VALUE).minus(7));
          compute(floatField("c"), lit(1.0));
          compute(floatField("d"), lit(Double.MIN_VALUE));
          compute(floatField("e"), lit(-0.0));
          compute(floatField("f"), lit(Double.MAX_VALUE));
          compute(stringField("g"), lit("tab\t line\n quote\" back\\ nul\0 \u00e9"));
          compute(bigintField("h"), lit(BigInteger.TWO.pow(127)));
        });
  }

  @Test
  void recordsTagsAndLibraryConstants() {
    var shape = variantField("shape");
    var r = intField("shape.r");
    Builder builder =
        builder(() -> {
          read(shape, choice(() -> when("circle", "circle", () -> read(r, intType()))));
          check(shape.is("circle"), "a circle");
          check(shape.get(r).ge(0), "positive");
          check(shape.member("r").ge(0), "positive");
          check(r.ge(0), "positive");
          check(name("shape").is("circle"), "named");
          check(lit(1).le(library("Gecode", "max_int")), "bounded");
          checkAt(r.gt(0), r, "located");
        });
    assertEquals(
        """
        shape: choice {
          "circle" => circle {
            r: int
          }
        }
        check shape is circle "a circle"
        check shape.r >= 0 "positive"
        check shape.r >= 0 "positive"
        check shape.r >= 0 "positive"
        check shape is circle "named"
        check 1 <= Gecode.max_int "bounded"
        check shape.r > 0 at shape.r "located"
        """,
        builder.source());
    builder.build(List.of(Library.of("Gecode").with("max_int", 2147483647L)));
  }

  @Test
  void aFieldOfAnotherRecordIsNamedByItsPath() {
    var x = intField("header.x");
    var body = "body";
    prints(
        """
        header: {
          x: int
        }
        body: {
          twice = header.x * 2
          thrice = twice + header.x
        }
        again = header.x + 1
        """,
        () -> {
          read(recordField("header"), block(() -> read(x, intType())));
          Runnable computed =
              () -> {
                compute(intField("body.twice"), x.times(2));
                compute(intField("body.thrice"), intField("body.twice").plus(x));
              };
          read(recordField(body), block(computed));
          compute(intField("again"), x.plus(1));
        });
  }

  @Test
  void aBinderOverRecordsStartsPathsAtItsElements() {
    var n = intField("n");
    var jobs = record1("jobs");
    var steps = record2("jobs.steps");
    var machine = int2("jobs.steps.machine");
    prints(
        """
        n: int
        jobs: [n] {
          steps: [n] {
            machine: int
          }
        }
        check all(job in jobs: all(step in job.steps: step.machine < n)) "machine"
        check distinct(jobs[0].steps.machine) "first"
        """,
        () -> {
          read(n, intType());
          Runnable job = () -> read(steps, array(n, block(() -> read(machine, intType()))));
          read(jobs, array(n, block(job)));
          check(
              over(jobs)
                  .named("job")
                  .all(j -> over(j.get(steps)).named("step").all(step -> step.get(machine).lt(n))),
              "machine");
          check(distinct(jobs.at(0).get(machine)), "first");
        });
  }

  @Test
  void theDynamicFormsPrintAsTheTypedOnes() {
    var y = dynamic("t.y");
    prints(
        """
        t: choice {
          "a" => a {
            y: int
            check y > 0 "positive"
          }
          "b" => b {
            y: float
            check y * 2.0 > 0.0 "positive"
          }
        }
        u = 1 + 2
        """,
        () -> {
          Runnable arms =
              () -> {
                when(
                    "a",
                    "a",
                    () -> {
                      read(y, intType());
                      check(y.gt(0), "positive");
                    });
                when(
                    "b",
                    "b",
                    () -> {
                      read(y, floatType());
                      check(y.asFloat().times(2).gt(0), "positive");
                    });
              };
          read(variantField("t"), choice(arms));
          compute(dynamic("u"), lit(1).dynamic().plus(2));
        });
  }

  @Test
  void aHelperNamesFieldsBelowTheOpenRecord() {
    prints(
        """
        depot: {
          x: int
          y: int
        }
        x: int
        y: int
        """,
        () -> {
          read(recordField("depot"), block(PrintingTest::point));
          point();
        });
  }

  private static void point() {
    read(intField(path("x")), intType());
    read(intField(path("y")), intType());
  }

  /** Nested bodies recurse in the caller, and the printer does not. */
  @Test
  void deepNestingPrintsWithoutRecursion() {
    IntExpr sum = lit(1);
    for (int i = 0; i < 20_000; i++) {
      sum = lit(1).minus(sum);
    }
    IntExpr deep = sum;
    String source = builder(() -> compute(intField("x"), deep)).source();
    assertTrue(source.startsWith("x = 1 - (1 - (1 - ("));
    assertTrue(source.endsWith("))))\n"));
  }

  /** A program whose binders and indices have no names of their own. */
  private static String program() {
    var n = intField("n");
    var xs = int1("xs");
    return builder(
            () -> {
              read(n, intType());
              read(xs, array(n, intType()));
              read(int1("ys"), array(n, i -> range(0, i)));
              check(over(xs).all(a -> over(xs).sum(c -> a.times(c)).ge(0)), "non-negative");
            })
        .source();
  }

  @Test
  void theSameProgramPrintsTheSameText() throws InterruptedException, ExecutionException {
    String first = program();
    assertTrue(first.contains("all(x in xs: sum(x2 in xs: x * x2) >= 0)"), first);
    assertTrue(first.contains("[n as i]"), first);
    try (var executor = Executors.newVirtualThreadPerTaskExecutor()) {
      List<Callable<String>> programs = new ArrayList<>();
      for (int i = 0; i < 32; i++) {
        programs.add(PrintingTest::program);
      }
      for (var text : executor.invokeAll(programs)) {
        assertEquals(first, text.get());
      }
    }
  }
}
