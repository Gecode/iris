package examples

import dev.gecode.iris.Params
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.NumField
import dev.gecode.iris.build.StringField
import dev.gecode.iris.kotlin.build.IrisSpec
import dev.gecode.iris.kotlin.build.and
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.gt
import dev.gecode.iris.kotlin.build.irisSpec
import dev.gecode.iris.kotlin.build.le
import dev.gecode.iris.kotlin.build.num
import dev.gecode.iris.kotlin.build.rangeTo
import dev.gecode.iris.kotlin.build.string0
import java.nio.file.Path

/**
 * An OR-Library bin packing reader. A file holds several problems, and each is an instance named by
 * its identifier, such as `u120_00`.
 */
val binpack: IrisSpec<BinPacking> =
    irisSpec("binpack") {
        // A file starts with the number of problems; each problem is an instance.
        val problems by capture(atLeast(1))
        line(problems)
        instances {
            // The identifier, such as u120_00, is the instance's name.
            val name = string0("name")
            line(name)
            // The triplet files write the capacity and the sizes with one decimal, so both are
            // num: int in the uniform files and float in the triplet files.
            val capacity by capture(num())
            val nItems by capture(atLeast(1), name = "n_items")
            val bestBins by capture(1..nItems, name = "best_bins")
            line(capacity, " ", nItems, " ", bestBins)
            val size =
                repeat(nItems) {
                    val size by capture(num())
                    line(size)
                    check(
                        (size gt 0) and (size le capacity),
                        "an item must be larger than 0 and fit in a bin",
                    )
                    size
                }
            BinPacking(name, capacity, nItems, bestBins, size)
        }
    }

/** The handles of a bin packing problem: the bin capacity and the size of each item. */
class BinPacking(
    val name: StringField<String>,
    val capacity: NumField<Number>,
    val nItems: IntField<Long>,
    val bestBins: IntField<Long>,
    val size: NumField<List<Number>>,
)

fun main() {
    val (spec, packing) = binpack
    val examples =
        listOf("uniform-by-name" to Params.of("instance", "u8_01"), "triplets" to Params.of())
    for ((example, params) in examples) {
        val data = spec.read(Path.of("formats/binpack/cases/$example/input.txt"), params)
        println("${data[packing.name]}: ${data[packing.nItems]} items")
        println("  capacity ${data[packing.capacity]}, at best ${data[packing.bestBins]} bins")
        println("  sizes ${data[packing.size]}")
    }
}
