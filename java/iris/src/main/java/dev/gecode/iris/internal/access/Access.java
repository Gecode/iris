package dev.gecode.iris.internal.access;

import dev.gecode.iris.Library;
import dev.gecode.iris.Spec;
import java.lang.invoke.MethodHandles;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * How a spec builder makes a {@link Spec} whose errors name the calls of its statements. The public
 * API does not show it; {@link Spec} grants it when it is initialized.
 */
public final class Access {
  private Access() {}

  /** What {@link Spec} grants. */
  @FunctionalInterface
  public interface Grant {
    /**
     * Parses {@code text} as {@link Spec#parse(String, String, List)} does and keeps {@code sites},
     * so that every error with a place in the reader spec names the call site of its statement.
     */
    Spec parse(String text, String origin, List<Library> libraries, CallSites sites);
  }

  private static volatile @Nullable Grant grant;

  /**
   * Records what {@link Spec} grants.
   *
   * @throws IllegalStateException if something was granted already
   */
  public static void grant(Grant granted) {
    synchronized (Access.class) {
      if (grant != null) {
        throw new IllegalStateException("access is granted once");
      }
      grant = granted;
    }
  }

  /** Parses the text of a spec builder, as {@link Grant#parse} says. */
  public static Spec parse(String text, String origin, List<Library> libraries, CallSites sites) {
    Grant granted = grant;
    if (granted == null) {
      try {
        MethodHandles.lookup().ensureInitialized(Spec.class);
      } catch (IllegalAccessException e) {
        throw new IllegalStateException(e);
      }
      granted = grant;
    }
    if (granted == null) {
      throw new IllegalStateException("Spec grants no access");
    }
    return granted.parse(text, origin, libraries, sites);
  }
}
