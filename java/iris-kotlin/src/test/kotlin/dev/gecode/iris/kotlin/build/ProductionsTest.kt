package dev.gecode.iris.kotlin.build

import dev.gecode.iris.build.IntExpr
import dev.gecode.iris.build.Layout.Packing
import java.math.BigInteger
import org.junit.jupiter.api.Test

/** The text of every production. */
@Suppress("LargeClass") // One test for each group of productions.
class ProductionsTest {
    @Test
    fun settingsAndParameters() {
        val k = intParam("k")
        val scale = floatParam("scale")
        val x = intField("x")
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
            """
        ) {
            format("demo")
            comment("#", "%")
            stop("EOF")
            ignoreBlankLines()
            separators(",;")
            param(k, int())
            param(scale, float().withDefault(1.5))
            param(bigintParam("big"), bigint().withDefault(3))
            param(stringParam("mode"), oneOf("a", "b").withDefault("a"))
            param(intParam("level"), range(1, 9).withDefault(2))
            read(x, 0..k)
            compute(floatField("y"), 2.0 * scale)
            check(x le k, "too big")
        }
    }

    @Test
    fun scalars() {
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
            m: decimal places 3 < a
            """
        ) {
            read(intField("a"), int().subtract(1))
            read(intField("b"), below(5))
            read(intField("c"), atMost(5))
            read(intField("d"), atLeast(-3).below(3))
            read(bigintField("e"), bigint())
            read(intField("f"), decimal(2))
            read(intField("g"), decimal(2).le(500))
            read(intField("h"), decimal(1).within(atLeast(0).below(10)))
            read(stringField("i"), word())
            read(stringField("j"), oneOf("a", "b"))
            read(intField("k"), oneOf("x", "y").asIndicesFrom(1))
            read(stringField("l"), line(rest()))
            read(intField("m"), decimal(3).lt(intField("a")))
        }
    }

    @Test
    fun rangeOperatorsReadTheTypeOfTheirEnds() {
        val n = intField("n")
        val lo = floatField("lo")
        val big = bigintField("big")
        val any = dynamic("n")
        prints(
            """
            n: int
            lo: float
            big: bigint
            a: 0..n
            b: 0..<n
            c: n..n + 9
            d: n..<9
            e: n..n
            f: 1..<n
            g: 0n..big
            h: 1n..<big
            i: big..9n
            j: big..<big + 1n
            k: 2n..big
            l: lo..1.5
            m: 0.0..<lo
            o: lo..<lo + 1.0
            p: 1..9
            q: 1n..<9n
            r: 0.5..1.5
            s: big..
            """
        ) {
            read(n, int())
            read(lo, float())
            read(big, bigint())
            read(intField("a"), 0..n)
            read(intField("b"), 0..<n)
            read(intField("c"), n..n + 9)
            read(intField("d"), n..<9)
            read(intField("e"), n..any)
            read(intField("f"), 1L..<any)
            read(bigintField("g"), 0..big)
            read(bigintField("h"), 1L..<big)
            read(bigintField("i"), big..9)
            read(bigintField("j"), big..<big + 1)
            read(bigintField("k"), BigInteger.TWO..big)
            read(floatField("l"), lo..1.5)
            read(floatField("m"), 0.0..<lo)
            read(floatField("o"), lo..<lo + 1.0)
            read(intField("p"), range(1, 9))
            read(bigintField("q"), bigintAtLeast(1).below(9))
            read(floatField("r"), floatRange(0.5, 1.5))
            read(bigintField("s"), bigintAtLeast(big))
        }
    }

    @Test
    fun arraysAndTheirCounts() {
        val n = intField("n")
        prints(
            """
            n: int
            a: [n] [n as i2] 0..i2
            b: [0..] int
            c: [] line raw
            d: [until blank] line raw
            e: [until blank or eof] line raw
            f: [until "END"] word
            g: [until -1] int
            h: [until 0n] bigint
            i: line chars
            j: line chars "ab" as indices from 0
            k: [3] [n + 1] int
            l: [2 as row] 0..row
            m: [2 as i3] 0..i3
            """
        ) {
            read(n, int())
            read(int2("a"), array(n, array(n) { i -> 0..i }))
            read(int1("b"), array(atLeast(0), int()))
            read(string1("c"), openArray(line(raw())))
            read(string1("d"), arrayUntilBlank(line(raw())))
            read(string1("e"), arrayUntilBlankOrEof(line(raw())))
            read(string1("f"), arrayUntil("END", word()))
            read(int1("g"), arrayUntil(-1, int()))
            read(bigint1("h"), arrayUntil(BigInteger.ZERO, bigint()))
            read(string1("i"), line(chars()))
            read(int1("j"), line(chars("ab").asIndicesFrom(0)))
            read(int2("k"), array(3, array(n + 1, int())))
            read(int1("l"), array(lit(2), "row") { row -> 0..row })
            read(int1("m"), array(2) { 0..it })
        }
    }

    /** An opening whose block takes the index of an array. */
    @Test
    fun indexedOpenings() {
        val n = intField("n")
        prints(
            """
            n: int
            type T = [2 as i] {
              x: 0..i
            }
            a: [n as i2] {
              v: 0..i2
            }
            b: [n as job] line {
              v: 0..job
            }
            c: [2 as i3] line [] {
              v: 0..i3
            }
            d: [3] [n as i4] [2] [1..] {
              v: 0..i4
            }
            e: [1 as i5] [until blank] line {
              v: 0..i5
            }
            f: [1 as i6] [until blank or eof] line {
              v: 0..i6
            }
            _: [n as i7] line {
              x: 0..i7
            }
            """
        ) {
            read(n, int())
            defineType("T", arrayIndexed(2)) { i -> read(intField("x"), 0..i) }
            read(record1("a"), arrayIndexed(n)) { i -> belowIndex("a", i) }
            read(record1("b"), arrayIndexed(n, "job").line()) { i -> belowIndex("b", i) }
            read(record2("c"), arrayIndexed(2).line().openArray()) { i -> belowIndex("c", i) }
            read(dynamic("d"), array(3).arrayIndexed(n).array(2).array(atLeast(1))) { i ->
                belowIndex("d", i)
            }
            read(record2("e"), arrayIndexed(1).arrayUntilBlank().line()) { i ->
                belowIndex("e", i)
            }
            read(record2("f"), arrayIndexed(1).arrayUntilBlankOrEof().line()) { i ->
                belowIndex("f", i)
            }
            discard(arrayIndexed(n).line()) { i -> read(intField("x"), 0..i) }
        }
    }

    @Test
    fun indexedOpeningsOfArms() {
        val n = intField("n")
        prints(
            """
            n: int
            sections until eof {
              g: after "G" [n as i] line {
                v: 0..i
              }
              optional _: after "H" [n as i2] line {
                x: 0..i2
              }
            }
            """
        ) {
            read(n, int())
            sections(untilEof()) {
                arm(record1("g"), after("G"), arrayIndexed(n).line()) { i -> belowIndex("g", i) }
                discardArm(after("H"), arrayIndexed(n).line(), optional()) { i ->
                    read(intField("x"), 0..i)
                }
            }
        }
    }

    /** The part of a reader before a block, from the outside in. */
    @Test
    fun openings() {
        val n = intField("n")
        prints(
            """
            n: int
            a: {}
            b: line {}
            c: [n] {}
            d: [2] line {}
            e: [n] [2] {}
            f: [1..] line {
              expect "v"
            }
            g: [until blank] line {
              expect "v"
            }
            h: [until blank or eof] line {
              expect "v"
            }
            j: line [] {
              expect "v"
            }
            k: [2] choice {
              "x" => x {}
            }
            l: line [2] {}
            """
        ) {
            read(n, int())
            read(recordField("a")) {}
            read(recordField("b"), line()) {}
            read(record1("c"), array(n)) {}
            read(record1("d"), array(2).line()) {}
            read(record2("e"), array(n).array(2)) {}
            read(record1("f"), array(atLeast(1)).line()) { expect("v") }
            read(record1("g"), arrayUntilBlank().line()) { expect("v") }
            read(record1("h"), arrayUntilBlankOrEof().line()) { expect("v") }
            read(record1("j"), line().openArray()) { expect("v") }
            read(variant1("k"), array(2).choice()) { whenToken("x", "x") {} }
            read(record1("l"), line().array(2)) {}
        }
    }

    @Test
    fun openingsOfDiscardsAndTypes() {
        prints(
            """
            _: {}
            _: [2] line {}
            type T = {}
            type U = [2] {}
            m: T
            o: U
            """
        ) {
            discard {}
            discard(array(2).line()) {}
            val t = defineType("T") {}
            val u = defineType("U", array(2)) {}
            read(recordField("m"), t)
            read(record1("o"), u)
        }
    }

    @Test
    fun matricesAndLayouts() {
        val n = intField("n")
        val layout = stringField("layout")
        prints(
            """
            n: int
            a: matrix[n, n] int
            b: matrix[n, 2] float strict
            c: matrix[2, 3] int wrapped
            layout: layouts {
              "FULL" => full
              "LOWER_ROW" => lower diagonal by rows
            }
            d: matrix[n, n] int layout layout
            e: matrix[n, n] bigint
            """
        ) {
            read(n, int())
            read(intMatrixField("a"), matrix(n, n, int()))
            read(floatMatrixField("b"), matrix(n, lit(2), float()).strict())
            read(intMatrixField("c"), matrix(2, 3, int()).wrapped())
            read(
                layout,
                layouts(
                    layout("FULL", Packing.FULL),
                    layout("LOWER_ROW", Packing.LOWER_DIAGONAL_BY_ROWS),
                ),
            )
            read(intMatrixField("d"), matrix(n, n, int()).layout(layout))
            read(bigintMatrixField("e"), matrix(n, n, bigint()))
        }
    }

    @Test
    fun lineStatementsAndPatterns() {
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
            i: line "{a:int}"
            """
        ) {
            expect("p")
            skipBlankLines()
            readLine(
                "p cnf {} {}",
                capture(intField("vars"), atLeast(0)),
                capture(intField("clauses"), atLeast(0)),
            )
            readLine(
                pattern(
                    "size={}x{} {{literal}} ...",
                    ignored(int()),
                    capture(intField("t"), int()),
                )
            )
            readLine {
                expect("q")
                read(intField("w"), int())
            }
            lineOf("*")
            read(recordField("h"), line("a={}", capture(intField("h.a"), int())))
            read(recordField("i"), line(pattern("{}", capture(intField("i.a"), int()))))
        }
    }

    @Test
    fun typesAndConditionals() {
        val flag = intField("flag")
        prints(
            """
            type Size = 1..<37
            type Row = [3] int
            flag: Size
            r: Row
            _: int
            v: if flag > 3 then {
              z: word
            } else {
              z: word
            }
            s: line "{a:Size}"
            """
        ) {
            val size = defineType("Size", atLeast(1).below(37))
            val row = defineType("Row", array(3, int()))
            read(flag, size)
            read(int1("r"), row)
            discard(int())
            val z = block { read(stringField("v.z"), word()) }
            read(recordField("v"), ifThenElse(flag gt 3, z, z))
            read(recordField("s"), line("{}", capture(intField("s.a"), size)))
        }
    }

    @Test
    fun keyedRowsAndChoices() {
        val n = intField("n")
        val id = int1("rows.id")
        prints(
            """
            n: int
            rows: keyed n by id from 1 line {
              id: int
            }
            more: keyed 2 by id from 0 line {
              id: int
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
            last: choice {
              "a" => a {}
              "x{y:int}" => x {}
            }
            """
        ) {
            read(n, int())
            read(record1("rows"), keyed(n, by = id, from = 1)) { read(id, int()) }
            read(
                record1("more"),
                keyed(2, int1("more.id"), 0) { read(int1("more.id"), int()) },
            )
            read(variantField("shape"), choice()) {
                whenLine("circle", "circle") { read(optional(floatField("shape.r")), float()) }
                whenLine(pattern("box {}", capture(optional(intField("shape.w")), int())), "box") {}
                otherwise("other") { read(optional(stringField("shape.text")), line(raw())) }
            }
            read(
                variantField("last"),
                choice {
                    whenToken("a", "a") {}
                    whenToken(pattern("x{}", capture(optional(intField("last.y")), int())), "x") {}
                },
            )
        }
    }

    @Test
    fun sectionsAndTheirArms() {
        val n = intField("n")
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
              lines: after "LINES" [2] line {}
              either: after "ONE" | "UN" {}
              kind: after "KIND" choice {
                "a" => a {}
              }
              many cells: after "CELLS" matrix[1, 2] int
            }
            """
        ) {
            read(n, int())
            sections(until("END"), skipOther = true) {
                arm(stringField("name"), "NAME", rest())
                arm(optional(intField("size")), labels("SIZE", "DIM"), int(), optional())
                arm(string1("note"), "NOTE", rest(), many())
                arm(intField("w"), "W", int().withDefault(0))
                arm(optional(recordField("data")), "DATA", requiredWhen(n gt 0)) {
                    read(optionalInt1("data.values"), array(n, int()))
                }
                arm(stringField("tail"), after("TAIL"), line(raw()))
                arm(optionalInt1("slot"), "SLOT", keyed(1..n, int()))
                arm(int1("full"), "FULL", keyed(1..n, int().withDefault(7)))
                arm(optionalRecord1("rows"), "ROW", keyed(1..n)) {
                    read(optionalInt1("rows.a"), int())
                }
                arm(record1("lines"), after("LINES"), array(2).line()) {}
                arm(recordField("either"), after("ONE", "UN")) {}
                arm(variantField("kind"), after("KIND"), choice()) { whenToken("a", "a") {} }
                arm(intMatrix1("cells"), after("CELLS"), matrix(1, 2, int()), many())
            }
        }
    }

    /** Without `after` an arm takes every opening for the rest of the label's line. */
    @Test
    fun armsThatReadTheRestOfTheLabelLine() {
        prints(
            """
            sections until eof {
              size: "SIZE" [2] int
              many boxes: "BOX" [] {
                w: int
              }
              move: "MOVE" | "GO" choice {
                "go" => go {}
              }
              rows: "ROWS" [2 as i] {
                x: 0..i
              }
              more: "MORE" | "ALSO" [2 as j] {
                y: 0..j
              }
              slot: "SLOT" keyed 1..2 of [2] int
              _: "SKIP" [2] {}
              _: "OLD" [2 as k] {
                _: 0..k
              }
              _: "OLDER" | "OLDEST" [2 as l] {
                _: 0..l
              }
            }
            """
        ) {
            sections(untilEof()) {
                arm(int1("size"), "SIZE", array(2, int()))
                arm(record2("boxes"), "BOX", openArray(), many()) { read(int2("boxes.w"), int()) }
                arm(variantField("move"), labels("MOVE", "GO"), choice()) {
                    whenToken("go", "go") {}
                }
                arm(record1("rows"), "ROWS", arrayIndexed(2, "i")) { i ->
                    read(int1("rows.x"), 0..i)
                }
                arm(record1("more"), labels("MORE", "ALSO"), arrayIndexed(2, "j")) { j ->
                    read(int1("more.y"), 0..j)
                }
                arm(optionalInt2("slot"), "SLOT", keyed(range(1, 2), array(2, int())))
                discardArm("SKIP", array(2)) {}
                discardArm("OLD", arrayIndexed(2, "k")) { k -> discard(0..k) }
                discardArm(labels("OLDER", "OLDEST"), arrayIndexed(2, "l")) { l ->
                    discard(0..l)
                }
            }
        }
    }

    @Test
    fun discardedArms() {
        prints(
            """
            sections until eof {
              _: "TYPE" word
              many _: "MORE" word
              optional _: after "BOX" | "BAG" [2] int
              _: "DROP" {}
              many _: "D" | "E" {}
              _: after "LAST" {}
            }
            """
        ) {
            sections(untilEof()) {
                discardArm("TYPE", word())
                discardArm("MORE", word(), many())
                discardArm(after("BOX", "BAG"), array(2, int()), optional())
                discardArm("DROP") {}
                discardArm(labels("D", "E"), many()) {}
                discardArm(after("LAST")) {}
            }
        }
    }

    @Test
    fun sectionsUntilTheEndOfTheFile() {
        prints(
            """
            sections until eof {
              x: "X" int
            }
            """
        ) {
            sections(untilEof()) { arm(intField("x"), "X", int()) }
        }
    }

    @Test
    fun instancesWithACountAndAKey() {
        val n = intField("n")
        val id = stringField("id")
        prints(
            """
            n: int
            instances n key id {
              id: word
              x: int
            }
            """
        ) {
            read(n, int())
            instances(count = n, key = id) {
                read(id, word())
                read(intField("x"), int())
            }
        }
        prints(
            """
            instances key id {
              id: word
            }
            """
        ) {
            instances(key = id) { read(id, word()) }
        }
        prints(
            """
            instances {
              x: int
            }
            """
        ) {
            instances { read(intField("x"), int()) }
        }
    }

    @Test
    fun operators() {
        val x = intField("x")
        val y = intField("y")
        val f = floatField("f")
        val b = bigintField("b")
        val s = stringField("s")
        prints(
            """
            x: int
            y: int
            f: float
            b: bigint
            s: word
            c = (x + y) * (x - y) % 3
            d = -(x + 1) / 2
            e = x < y && !(y == 2 || x != 1)
            k = -b + 34n
            l = s == "a" || s < "b"
            let twice = x * 2
            p = twice / 2
            q = (x < y) == (y > 1)
            r = -f * 1.0 - (f + 0.5) >= 0.0
            t = b != 12n && b <= b && b > 3n
            u = x == y && x >= 1 && x <= 9
            v = x > 0 && (y == 1 || y > 2 && y < 9) && e
            w = e || x > 0 && y > 0
            z = e
            """
        ) {
            read(x, int())
            read(y, int())
            read(f, float())
            read(b, bigint())
            read(s, word())
            compute(intField("c"), (x + y) * (x - y) % 3)
            compute(intField("d"), -(x + 1) / 2)
            compute(boolField("e"), (x lt y) and !((y eq 2) or (x ne 1)))
            compute(bigintField("k"), -b + 34)
            compute(boolField("l"), (s eq "a") or (s lt "b"))
            val twice = let("twice", x * 2)
            compute(intField("p"), twice / 2)
            compute(boolField("q"), (x lt y) eq (y gt 1))
            compute(boolField("r"), -f * 1.0 - (f + 0.5) ge 0.0)
            compute(boolField("t"), (b ne BigInteger.valueOf(12)) and (b le b) and (b gt 3))
            compute(boolField("u"), (x eq y) and (x ge 1) and (x le 9))
            val either = anyOf(y eq 1, allOf(y gt 2, y lt 9))
            compute(boolField("v"), allOf(x gt 0, either, name("e")))
            compute(boolField("w"), anyOf(name("e"), allOf(x gt 0, y gt 0)))
            compute(boolField("z"), anyOf(name("e")))
        }
    }

    @Test
    fun numbersOnTheLeft() {
        val x = intField("x")
        val b = bigintField("b")
        val f = floatField("f")
        val large = 1L shl 40
        prints(
            """
            x: int
            b: bigint
            f: float
            c = 1 + x - (2 - x) * (3 * x) + 100 / x % (7 % x)
            d = 1099511627776 + x - (1099511627776 - x)
            e = 1099511627776 * x + 1099511627776 / x + 1099511627776 % x
            g = 1n + b - (2n - b)
            h = 1099511627776n + b - (1099511627776n - b)
            i = 10n + b - (10n - b)
            j = 1.0 + f - (2.0 - f) * (0.5 * f) / (1.0 / f)
            k = 2 * x
            l = -1 + x
            m = 0.5 * f
            """
        ) {
            read(x, int())
            read(b, bigint())
            read(f, float())
            compute(intField("c"), 1 + x - (2 - x) * (3 * x) + 100 / x % (7 % x))
            compute(intField("d"), large + x - (large - x))
            compute(intField("e"), large * x + large / x + large % x)
            compute(bigintField("g"), 1 + b - (2 - b))
            compute(bigintField("h"), large + b - (large - b))
            compute(bigintField("i"), BigInteger.TEN + b - (BigInteger.TEN - name("b")))
            compute(floatField("j"), 1.0 + f - (2.0 - f) * (0.5 * f) / (1.0 / f))
            compute(intField("k"), 2 * name("x"))
            compute(intField("l"), -1 + x)
            compute(floatField("m"), 0.5 * name("f"))
        }
    }

    @Test
    fun intVariables() {
        val x = intField("x")
        val b = bigintField("b")
        val u = name("x")
        val two = 2
        prints(
            """
            x: 2..9
            b: bigint
            _: x..2
            _: x..<2
            _: b..2n
            _: b..<2n
            _: [2] x..9
            c = x < 2 || x <= 2 || x > 2 || x >= 2 || x == 2 || x != 2
            d = b < 2n || b <= 2n || b > 2n || b >= 2n || b == 2n || b != 2n
            e = x < 2 || x <= 2 || x > 2 || x >= 2 || x == 2 || x != 2
            f = 2 + (x + 2 - 2) * 2 / 2 % 2
            g = b + 2n - 2n
            h = 2 - (x + 2 - 2) * 2 / 2 % 2
            """
        ) {
            read(x, lit(two)..9)
            read(b, bigint())
            discard(x..two)
            discard(x..<two)
            discard(b..two)
            discard(b..<two)
            discard(array(lit(two), x..9))
            compute(
                boolField("c"),
                anyOf(x lt two, x le two, x gt two, x ge two, x eq two, x ne two),
            )
            compute(
                boolField("d"),
                anyOf(b lt two, b le two, b gt two, b ge two, b eq two, b ne two),
            )
            compute(
                boolField("e"),
                anyOf(u lt two, u le two, u gt two, u ge two, u eq two, u ne two),
            )
            compute(intField("f"), two + (x + two - two) * two / two % two)
            compute(bigintField("g"), b + two - two)
            compute(intField("h"), two - (u + two - two) * two / two % two)
        }
    }

    @Test
    fun functionsIndicesAndComprehensions() {
        val x = intField("x")
        val f = floatField("f")
        val xs = int1("xs")
        val grid = int2("grid")
        prints(
            """
            x: int
            f: float
            xs: [x] int
            g = floor(f) + ceil(f) + round(f / 2.0)
            h = size(xs) + sum(xs) + min(xs) + max(xs)
            grid: [x] [x] int
            i = present(x) && distinct(flatten(grid))
            j = xs[x - 1] + xs[0]
            m = all(x2 in xs where x2 > 0: x2 < x)
            n = any(v in xs: v == x)
            o = sum(x3 in xs: x3 * x3)
            """
        ) {
            read(x, int())
            read(f, float())
            read(xs, array(x, int()))
            compute(intField("g"), floor(f) + ceil(f) + round(f / 2.0))
            compute(intField("h"), size(xs) + sum(xs) + min(xs) + max(xs))
            read(grid, array(x, array(x, int())))
            compute(boolField("i"), present(x) and distinct(flatten(grid)))
            compute(intField("j"), xs.at(x - 1) + xs.at(0))
            compute(boolField("m"), over(xs).filter { it gt 0 }.all { it lt x })
            compute(boolField("n"), over(xs).named("v").any { it eq x })
            compute(intField("o"), over(xs).sum { it * it })
        }
    }

    private fun StatementScope.belowIndex(record: String, index: IntExpr) {
        read(dynamic("$record.v"), 0..index)
    }
}
