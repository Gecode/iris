package dev.gecode.iris.processor;

/** Two fields of a reader spec would give their handles one name. */
final class NameClashException extends Exception {
  private static final long serialVersionUID = 1;

  NameClashException(String first, String second, String identifier) {
    super(
        "the handles of '"
            + first
            + "' and '"
            + second
            + "' would both be named '"
            + identifier
            + "'; rename one of the fields");
  }
}
