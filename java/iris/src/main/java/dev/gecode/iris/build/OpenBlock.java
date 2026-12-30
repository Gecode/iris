package dev.gecode.iris.build;

import dev.gecode.iris.build.BuildException.Kind;

/**
 * The block that was open when this was made, for a layer over this package whose blocks are
 * objects, such as the receivers of a Kotlin builder.
 *
 * <p>The statements of {@link Iris} go to the open block, so a call on the object of a block around
 * it would silently land in the wrong place. Such a layer keeps the {@link #current current} block
 * in each object and calls {@link #require} before a statement.
 *
 * @see TrackCaller
 */
public final class OpenBlock {
  private final Block block;

  private OpenBlock(Block block) {
    this.block = block;
  }

  /**
   * {@return the open block}
   *
   * @throws IllegalStateException if no reader spec is being built
   */
  public static OpenBlock current() {
    return new OpenBlock(Iris.open());
  }

  /**
   * Checks that this is the open block.
   *
   * @throws BuildException of {@link Kind#SCOPE} if another block is open
   * @throws IllegalStateException if no reader spec is being built
   */
  public void require() {
    Block open = Iris.open();
    if (open != block) {
      String reason = "a statement of a block that is not the innermost open one";
      throw open.state().fail(Kind.SCOPE, reason, Site.caller());
    }
  }
}
