package dev.gecode.iris.internal.prepare;

import java.util.Arrays;
import java.util.Comparator;
import java.util.List;
import java.util.stream.IntStream;

/**
 * The literal texts with which the headers of {@code sections} or the patterns of a choice start,
 * sorted, each with its place in the reader spec.
 *
 * <p>Reading finds the texts that a line or token starts with by walking the input once, however
 * many the reader spec lists. The texts are normalized: a space stands for one or more spaces and
 * tabs, none is beside a colon, and a colon stands for itself with any blanks around it.
 */
public final class Prefixes {
  /** The places of the texts, in the order of the bytes of the texts and then of the places. */
  private final int[] places;

  /** The texts in that order. */
  private final byte[][] texts;

  /** Sorts {@code texts}, each of which has its index as its place. */
  Prefixes(List<byte[]> texts) {
    this.places =
        IntStream.range(0, texts.size())
            .boxed()
            .sorted(Comparator.comparing(texts::get, Arrays::compareUnsigned))
            .mapToInt(Integer::intValue)
            .toArray();
    this.texts = Arrays.stream(places).mapToObj(texts::get).toArray(byte[][]::new);
  }

  /** Receives the texts that an input starts with. */
  @FunctionalInterface
  public interface Found {
    /**
     * Receives one text.
     *
     * @param place the place of the text
     * @param end where the text ends in the input
     */
    void text(int place, int end);
  }

  /**
   * Finds each text that the input from {@code start} up to {@code end} starts with, shorter texts
   * first.
   *
   * @return the number of bytes compared
   */
  public long walk(byte[] input, int start, int end, Found found) {
    // The texts from `from` up to `to` have the same first `depth` bytes, which end at `at`.
    int from = 0;
    int to = texts.length;
    int depth = 0;
    int at = start;
    long compared = 0;
    boolean afterColon = false;
    while (true) {
      // The texts that end here sort before those that go on.
      while (from < to && texts[from].length == depth) {
        found.text(places[from], at);
        compared++;
        from++;
      }
      if (from == to) {
        return compared;
      }
      int next = at;
      while (next < end && (input[next] == ' ' || input[next] == '\t')) {
        next++;
      }
      compared += next - at + 1;
      byte wanted = ' ';
      if (next == at || afterColon || (next < end && input[next] == ':')) {
        if (next == end) {
          return compared;
        }
        wanted = input[next];
        next++;
      }
      at = next;
      afterColon = wanted == ':';
      if (texts[from][depth] != wanted || texts[to - 1][depth] != wanted) {
        compared += 2L * (Integer.SIZE - Integer.numberOfLeadingZeros(to - from));
        int key = Byte.toUnsignedInt(wanted);
        from = firstAtLeast(from, to, depth, key);
        to = firstAtLeast(from, to, depth, key + 1);
      }
      depth++;
    }
  }

  /** Returns the first text from {@code from} on whose byte at {@code depth} is not below a key. */
  private int firstAtLeast(int from, int to, int depth, int key) {
    int low = from;
    int high = to;
    while (low < high) {
      int middle = (low + high) >>> 1;
      if (Byte.toUnsignedInt(texts[middle][depth]) < key) {
        low = middle + 1;
      } else {
        high = middle;
      }
    }
    return low;
  }
}
