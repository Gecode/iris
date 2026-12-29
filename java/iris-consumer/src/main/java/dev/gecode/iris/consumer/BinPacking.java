package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import java.util.List;

/**
 * One bin packing instance of an OR-Library file, read with the reader in {@code formats/binpack}.
 *
 * @param name the name of the instance
 * @param capacity the size of a bin, in tenths
 * @param bestBins the number of bins of the best known solution
 * @param sizes the size of each item, in tenths
 */
public record BinPacking(String name, long capacity, long bestBins, List<Long> sizes) {
  /** Copies the sizes, so that the instance is immutable. */
  public BinPacking {
    sizes = List.copyOf(sizes);
  }

  /**
   * Copies read data.
   *
   * @param data an instance that the bin packing reader read
   * @return the instance
   */
  public static BinPacking of(Data data) {
    return new BinPacking(
        data.root().getString("name"),
        data.root().getLong("capacity"),
        data.root().getLong("best_bins"),
        Longs.of(data.root().getArray("sizes")));
  }
}
