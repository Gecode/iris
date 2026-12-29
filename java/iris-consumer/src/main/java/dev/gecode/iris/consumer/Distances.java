package dev.gecode.iris.consumer;

import dev.gecode.iris.Value;
import java.util.ArrayList;
import java.util.List;

/** The distances of a TSPLIB or CVRPLIB instance, which has either a matrix or coordinates. */
final class Distances {
  private Distances() {}

  /**
   * Returns the distances of the instance {@code root} by rows: its matrix as it is, or the rounded
   * distances between its nodes.
   *
   * @throws UnsupportedOperationException if {@code root} has a metric other than {@code EXPLICIT},
   *     {@code EUC_2D} and {@code CEIL_2D}
   */
  static List<List<Long>> of(Value.RecordValue root) {
    String metric = root.getString("metric");
    if (metric.equals("EXPLICIT")) {
      return Longs.rows(root.getMatrix("weights"));
    }
    double[] x = root.getArray("nodes").project("x").toDoubleArray();
    double[] y = root.getArray("nodes").project("y").toDoubleArray();
    List<List<Long>> rows = new ArrayList<>();
    for (int i = 0; i < x.length; i++) {
      List<Long> row = new ArrayList<>();
      for (int j = 0; j < x.length; j++) {
        double exact = Math.sqrt((x[i] - x[j]) * (x[i] - x[j]) + (y[i] - y[j]) * (y[i] - y[j]));
        row.add(
            switch (metric) {
              case "EUC_2D" -> (long) (exact + 0.5);
              case "CEIL_2D" -> (long) Math.ceil(exact);
              default -> throw new UnsupportedOperationException("the metric " + metric);
            });
      }
      rows.add(row);
    }
    return rows;
  }
}
