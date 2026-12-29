package dev.gecode.iris.build;

/** A reader of one of several labels, {@code one of "a" | "b"}. */
public final class OneOf extends Scalar<ValueKind.Text> {
  OneOf(Labels labels) {
    super(HandleType.STRING, (block, place, site) -> block.text("one of " + labels.text()));
  }

  /**
   * {@return a reader of the position of the label instead, {@code as indices from base}}
   *
   * @param base the position of the first label
   */
  public Scalar<ValueKind.Int> asIndicesFrom(long base) {
    return new Scalar<>(
        HandleType.INT,
        (block, place, site) -> {
          body.write(block, place, site);
          block.text(" as indices from " + base);
        });
  }
}
