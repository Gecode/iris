package dev.gecode.iris.build;

import dev.gecode.iris.build.BuildException.Kind;
import java.util.ArrayList;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** What a builder has recorded: the text as tokens, and the definitions in it. */
final class State {
  final List<Token> tokens = new ArrayList<>();

  /** The names of all definitions, which generated names avoid. */
  final List<String> names = new ArrayList<>();

  /** The handles of the result fields that statements define. */
  final List<Defined> defined = new ArrayList<>();

  /** The first failure of a statement, which {@link Builder#build} throws again. */
  @Nullable BuildException failure;

  /**
   * A definition of a result field.
   *
   * @param handle the handle that it reads into
   * @param arms the tags of the choice arms around it, outermost first
   * @param site the call of its statement
   */
  record Defined(Handle handle, List<String> arms, StackTraceElement site) {}

  /** What a name stands for. */
  enum Meaning {
    FIELD,
    LOCAL,
    PARAMETER,
    TYPE,
    INDEX
  }

  /**
   * A definition. Two are equal only if they are the same.
   *
   * <p>{@code name} is null for an index, which is named when the text is printed. {@code block} is
   * the block it is visible in, and {@code field} the field whose elements a local stands for, if
   * any.
   */
  static final class Definition {
    final @Nullable String name;
    final Meaning meaning;
    final Block block;
    final StackTraceElement site;
    private final @Nullable List<String> field;

    Definition(
        @Nullable String name,
        Meaning meaning,
        Block block,
        StackTraceElement site,
        @Nullable List<String> field) {
      this.name = name;
      this.meaning = meaning;
      this.block = block;
      this.site = site;
      this.field = field;
    }

    @Nullable List<String> field() {
      return field;
    }
  }

  /** Records and throws the failure of a check at {@code site}. */
  BuildException fail(Kind kind, String reason, StackTraceElement site) {
    return fail(kind, reason, site, null);
  }

  /** Records the failure of a check at {@code site}, which also concerns {@code other}. */
  BuildException fail(
      Kind kind, String reason, StackTraceElement site, @Nullable StackTraceElement other) {
    BuildException made = BuildException.check(kind, reason, site, other);
    if (failure == null) {
      failure = made;
    }
    return made;
  }
}
