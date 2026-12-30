package dev.gecode.iris.kotlin.build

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
        val x = int0("x")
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
            compute(float0("y"), lit(2.0) * scale)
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
            read(int0("a"), int().subtract(1))
            read(int0("b"), below(5))
            read(int0("c"), atMost(5))
            read(int0("d"), atLeast(-3).below(3))
            read(bigint0("e"), bigint())
            read(int0("f"), decimal(2))
            read(int0("g"), decimal(2).le(500))
            read(int0("h"), decimal(1).within(atLeast(0).below(10)))
            read(string0("i"), word())
            read(string0("j"), oneOf("a", "b"))
            read(int0("k"), oneOf("x", "y").asIndicesFrom(1))
            read(string0("l"), line(rest()))
            read(int0("m"), decimal(3).lt(int0("a")))
        }
    }

    @Test
    fun rangeOperatorsReadTheTypeOfTheirEnds() {
        val n = int0("n")
        val lo = float0("lo")
        val big = bigint0("big")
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
            read(int0("a"), 0..n)
            read(int0("b"), 0..<n)
            read(int0("c"), n..n + 9)
            read(int0("d"), n..<9)
            read(int0("e"), n..any)
            read(int0("f"), 1L..<any)
            read(bigint0("g"), 0..big)
            read(bigint0("h"), 1L..<big)
            read(bigint0("i"), big..9)
            read(bigint0("j"), big..<big + 1)
            read(bigint0("k"), BigInteger.TWO..big)
            read(float0("l"), lo..1.5)
            read(float0("m"), 0.0..<lo)
            read(float0("o"), lo..<lo + 1.0)
            read(int0("p"), range(1, 9))
            read(bigint0("q"), bigintAtLeast(1).below(9))
            read(float0("r"), floatRange(0.5, 1.5))
            read(bigint0("s"), bigintAtLeast(big))
        }
    }

    @Test
    fun arraysAndTheirCounts() {
        val n = int0("n")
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

    /** The part of a reader before a block, from the outside in. */
    @Test
    fun openings() {
        val n = int0("n")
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
            read(record0("a")) {}
            read(record0("b"), line()) {}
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
            read(record0("m"), t)
            read(record1("o"), u)
        }
    }

    @Test
    fun matricesAndLayouts() {
        val n = int0("n")
        val layout = string0("layout")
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
            read(intMatrix0("a"), matrix(n, n, int()))
            read(floatMatrix0("b"), matrix(n, lit(2), float()).strict())
            read(intMatrix0("c"), matrix(2, 3, int()).wrapped())
            read(
                layout,
                layouts(
                    layout("FULL", Packing.FULL),
                    layout("LOWER_ROW", Packing.LOWER_DIAGONAL_BY_ROWS),
                ),
            )
            read(intMatrix0("d"), matrix(n, n, int()).layout(layout))
            read(bigintMatrix0("e"), matrix(n, n, bigint()))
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
                capture(int0("vars"), atLeast(0)),
                capture(int0("clauses"), atLeast(0)),
            )
            readLine(
                pattern(
                    "size={}x{} {{literal}} ...",
                    ignored(int()),
                    capture(int0("t"), int()),
                )
            )
            readLine {
                expect("q")
                read(int0("w"), int())
            }
            lineOf("*")
            read(record0("h"), line("a={}", capture(int0("h.a"), int())))
            read(record0("i"), line(pattern("{}", capture(int0("i.a"), int()))))
        }
    }

    @Test
    fun typesAndConditionals() {
        val flag = int0("flag")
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
            val z = block { read(string0("v.z"), word()) }
            read(record0("v"), ifThenElse(flag gt 3, z, z))
            read(record0("s"), line("{}", capture(int0("s.a"), size)))
        }
    }

    @Test
    fun keyedRowsAndChoices() {
        val n = int0("n")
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
            read(variant0("shape"), choice()) {
                whenLine("circle", "circle") { read(optionalFloat0("shape.r"), float()) }
                whenLine(pattern("box {}", capture(optionalInt0("shape.w"), int())), "box") {}
                otherwise("other") { read(optionalString0("shape.text"), line(raw())) }
            }
            read(
                variant0("last"),
                choice {
                    whenToken("a", "a") {}
                    whenToken(pattern("x{}", capture(optionalInt0("last.y"), int())), "x") {}
                },
            )
        }
    }

    @Test
    fun sectionsAndTheirArms() {
        val n = int0("n")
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
                arm(string0("name"), "NAME", rest())
                arm(optionalInt0("size"), labels("SIZE", "DIM"), int(), optional())
                arm(string1("note"), "NOTE", rest(), many())
                arm(int0("w"), "W", int().withDefault(0))
                arm(optionalRecord0("data"), "DATA", requiredWhen(n gt 0)) {
                    read(optionalInt1("data.values"), array(n, int()))
                }
                arm(string0("tail"), "TAIL", after(line(raw())))
                arm(optionalInt1("slot"), "SLOT", keyed(1..n, int()))
                arm(int1("full"), "FULL", keyed(1..n, int().withDefault(7)))
                arm(optionalRecord1("rows"), "ROW", keyed(1..n)) {
                    read(optionalInt1("rows.a"), int())
                }
                arm(record1("lines"), "LINES", after(array(2).line())) {}
                arm(record0("either"), labels("ONE", "UN"), after()) {}
                arm(variant0("kind"), "KIND", after(choice())) { whenToken("a", "a") {} }
                arm(intMatrix1("cells"), "CELLS", after(matrix(1, 2, int())), many())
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
                discardArm(labels("BOX", "BAG"), after(array(2, int())), optional())
                discardArm("DROP") {}
                discardArm(labels("D", "E"), many()) {}
                discardArm("LAST", after()) {}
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
            sections(untilEof()) { arm(int0("x"), "X", int()) }
        }
    }

    @Test
    fun instancesWithACountAndAKey() {
        val n = int0("n")
        val id = string0("id")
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
                read(int0("x"), int())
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
            instances { read(int0("x"), int()) }
        }
    }

    @Test
    fun operators() {
        val x = int0("x")
        val y = int0("y")
        val f = float0("f")
        val b = bigint0("b")
        val s = string0("s")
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
            """
        ) {
            read(x, int())
            read(y, int())
            read(f, float())
            read(b, bigint())
            read(s, word())
            compute(int0("c"), (x + y) * (x - y) % 3)
            compute(int0("d"), -(x + 1) / 2)
            compute(bool0("e"), (x lt y) and !((y eq 2) or (x ne 1)))
            compute(bigint0("k"), -b + 34)
            compute(bool0("l"), (s eq "a") or (s lt "b"))
            val twice = let("twice", x * 2)
            compute(int0("p"), twice / 2)
            compute(bool0("q"), (x lt y) eq (y gt 1))
            compute(bool0("r"), -f * 1.0 - (f + 0.5) ge 0.0)
            compute(bool0("t"), (b ne BigInteger.valueOf(12)) and (b le b) and (b gt 3))
            compute(bool0("u"), (x eq y) and (x ge 1) and (x le 9))
        }
    }

    @Test
    fun functionsIndicesAndComprehensions() {
        val x = int0("x")
        val f = float0("f")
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
            compute(int0("g"), floor(f) + ceil(f) + round(f / 2.0))
            compute(int0("h"), size(xs) + sum(xs) + min(xs) + max(xs))
            read(grid, array(x, array(x, int())))
            compute(bool0("i"), present(x) and distinct(flatten(grid)))
            compute(int0("j"), xs.at(x - 1) + xs.at(0))
            compute(bool0("m"), over(xs).filter { it gt 0 }.all { it lt x })
            compute(bool0("n"), over(xs).named("v").any { it eq x })
            compute(int0("o"), over(xs).sum { it * it })
        }
    }
}
