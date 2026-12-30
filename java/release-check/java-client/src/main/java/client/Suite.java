package client;

import dev.gecode.iris.processor.IrisSpec;

/** A file of several job shops, each with its name as the key. */
@IrisSpec(value = "specs/suite.iris", libraries = "specs/gecode.iris-library")
public final class Suite {
  private Suite() {}
}
