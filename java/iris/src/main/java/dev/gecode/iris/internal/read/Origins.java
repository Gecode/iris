package dev.gecode.iris.internal.read;

import java.util.Arrays;
import org.jspecify.annotations.Nullable;

/** The place that each value of a computed column selects, or null for a derived value. */
final class Origins {
  private @Nullable Place[] places = new Place[4];

  void put(int row, @Nullable Place place) {
    if (row >= places.length) {
      places = Arrays.copyOf(places, row + (row >> 1) + 1);
    }
    places[row] = place;
  }

  @Nullable Place get(int row) {
    return row < places.length ? places[row] : null;
  }
}
