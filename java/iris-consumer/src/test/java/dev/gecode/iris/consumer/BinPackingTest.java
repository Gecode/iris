package dev.gecode.iris.consumer;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import dev.gecode.iris.Data;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.Instances;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Schema;
import dev.gecode.iris.Selector;
import java.nio.ByteBuffer;
import java.util.List;
import java.util.Optional;
import java.util.OptionalInt;
import org.junit.jupiter.api.Test;

/** Reads counted bin packing instances with exact sizes in tenths, through the public module. */
class BinPackingTest {
  private static final Example UNIFORM = Example.format("binpack", "uniform-by-name");
  private static final Example TRIPLETS = Example.format("binpack", "triplets");

  @Test
  void sizesAreExactTenths() {
    // 36.60 is 366 tenths, with a last place of 0 that the reader drops.
    Instances all = TRIPLETS.spec().readAll("1\n t \n 200 3 1\n36.60\n0.1\n163.3\n");
    var tenths = new Schema.IntSchema(OptionalInt.of(1));
    assertEquals(Optional.of(tenths), all.schema().field("capacity"));
    assertEquals(Optional.of(new Schema.ArraySchema(tenths)), all.schema().field("sizes"));
    BinPacking instance = BinPacking.of(all.get(0));
    assertEquals(new BinPacking("t", 2000, 1, List.of(366L, 1L, 1633L)), instance);
    assertEquals(2000, instance.sizes().stream().mapToLong(Long::longValue).sum());
  }

  @Test
  void aNameSelectsAnInstance() {
    BinPacking second = BinPacking.of(UNIFORM.spec().read(UNIFORM.input(), Selector.key("u8_01")));
    assertEquals(1500, second.capacity());
    assertEquals(210, second.sizes().getFirst());
  }

  @Test
  void theCountOfInstancesIsExact() {
    String input = "2\na\n1 1 1\n1\nb\n1 1 1\n1\n";
    assertEquals(2, UNIFORM.spec().readAll(input).size());
    var more =
        assertThrows(IrisException.class, () -> UNIFORM.spec().readAll(input + "c\n1 1 1\n1\n"));
    assertEquals(ErrorCode.E_TRAILING_INPUT, more.code());
    var fewer =
        assertThrows(IrisException.class, () -> UNIFORM.spec().readAll("3" + input.substring(1)));
    assertEquals(ErrorCode.E_INPUT_MISSING, fewer.code());
    assertEquals(2L, fewer.error().instance());
  }

  /** The sizes of all instances together do not fit in the heap of this test. */
  @Test
  void aSelectionKeepsOneInstance() {
    int count = 14;
    int items = 500_000;
    byte[] sizes = "1\n".repeat(items).getBytes(UTF_8);
    ByteBuffer input = ByteBuffer.allocate(count * (sizes.length + 40));
    input.put((count + "\n").getBytes(UTF_8));
    for (int k = 0; k < count; k++) {
      input.put(("b" + k + "\n1 " + items + " " + items + "\n").getBytes(UTF_8)).put(sizes);
    }
    while (input.hasRemaining()) {
      input.put((byte) '\n');
    }
    byte[] bytes = input.array();
    Data last = UNIFORM.spec().read(bytes, Selector.key("b" + (count - 1)));
    assertEquals(items, last.root().getArray("sizes").size());
    assertEquals(count, UNIFORM.spec().catalog(bytes).size());
  }
}
