import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.build.Builder;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.IntParam;

final class SpecBuilder {
  static final IntField<Long> n = intField("n");
  static final IntField<long[]> values = int1("values");
  private static final IntParam limit = intParam("limit");

  private SpecBuilder() {}

  static Builder specBuilder() {
    return builder(SpecBuilder::body);
  }

  private static void body() {
    param(limit, atLeast(1).withDefault(library("Gecode", "max_int")));
    read(n, range(1, limit));
    read(values, array(n, intType()));
  }

  public static void main(String[] args) {
    System.out.print(specBuilder().source());
  }
}
