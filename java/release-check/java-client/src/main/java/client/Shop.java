package client;

import dev.gecode.iris.processor.IrisSpec;

/** The opening job shop, bounded by Gecode's integers. */
@IrisSpec(value = "specs/jobshop.iris", libraries = "specs/gecode.iris-library")
public final class Shop {
  private Shop() {}
}
