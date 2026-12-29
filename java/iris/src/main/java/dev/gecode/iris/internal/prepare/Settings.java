package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Region;
import dev.gecode.iris.internal.syntax.Text;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * The settings of a reader spec, which say how the whole input is read.
 *
 * @param comments the prefixes of comment lines
 * @param stop the prefix of the line that ends the logical input, or null
 * @param separators the Unicode scalars that separate tokens besides space and tab
 * @param ignoreBlankLines whether blank lines are skipped at every line boundary
 */
public record Settings(
    List<String> comments,
    @Nullable String stop,
    List<Integer> separators,
    boolean ignoreBlankLines) {
  /** Copies the lists. */
  public Settings {
    comments = List.copyOf(comments);
    separators = List.copyOf(separators);
  }

  /** Collects the settings of a reader spec in source order and checks each one. */
  static final class Builder {
    private final Text spec;
    private final Set<Class<?>> seen = new HashSet<>();
    private final List<byte[]> comments = new ArrayList<>();
    private byte @Nullable [] stop;
    private List<Integer> separators = List.of();
    private boolean ignoreBlankLines;

    Builder(Text spec) {
      this.spec = spec;
    }

    /**
     * Adds {@code setting}.
     *
     * @param first whether nothing precedes it
     * @param late whether an executable statement precedes it
     */
    void add(Ast.Setting setting, boolean first, boolean late) {
      Region keyword = setting.keyword();
      if (!seen.add(setting.getClass())) {
        throw spec.sourceError(
            ErrorCode.E_SOURCE_DUPLICATE, "this setting is already given", keyword);
      }
      if (late) {
        throw spec.sourceError(
            ErrorCode.E_SOURCE_CONTEXT, "a setting must come before the first statement", keyword);
      }
      switch (setting) {
        case Ast.Format format -> {
          if (!first) {
            throw spec.sourceError(
                ErrorCode.E_SOURCE_CONTEXT, "the format must come first", keyword);
          }
        }
        case Ast.Comment(Region comment, List<Ast.Literal> prefixes) -> {
          for (Ast.Literal prefix : prefixes) {
            comments.add(prefix(prefix));
          }
        }
        case Ast.Stop(Region region, Ast.Literal prefix) -> stop = prefix(prefix);
        case Ast.Separators(Region region, Ast.Literal symbols) -> separators(symbols);
        case Ast.IgnoreBlankLines ignore -> ignoreBlankLines = true;
      }
    }

    /** Checks a comment or stop prefix against the empty prefix and the earlier ones. */
    private byte[] prefix(Ast.Literal literal) {
      byte[] prefix = literal.value().getBytes(StandardCharsets.UTF_8);
      if (prefix.length == 0) {
        throw spec.sourceError(
            ErrorCode.E_SOURCE_PATTERN, "a line prefix cannot be empty", literal.region());
      }
      List<byte[]> earlier = new ArrayList<>(comments);
      if (stop != null) {
        earlier.add(stop);
      }
      for (byte[] other : earlier) {
        if (startsWith(prefix, other) || startsWith(other, prefix)) {
          throw spec.sourceError(
              ErrorCode.E_SOURCE_DUPLICATE,
              "this prefix overlaps an earlier comment or stop prefix",
              literal.region());
        }
      }
      return prefix;
    }

    private static boolean startsWith(byte[] text, byte[] prefix) {
      return text.length >= prefix.length
          && Arrays.equals(text, 0, prefix.length, prefix, 0, prefix.length);
    }

    private void separators(Ast.Literal literal) {
      int[] scalars = literal.value().codePoints().toArray();
      if (scalars.length == 0) {
        throw spec.sourceError(
            ErrorCode.E_SOURCE_CONTEXT, "the separators cannot be empty", literal.region());
      }
      Set<Integer> distinct = new HashSet<>();
      for (int scalar : scalars) {
        if (!distinct.add(scalar)) {
          throw spec.sourceError(
              ErrorCode.E_SOURCE_DUPLICATE, "a separator is repeated", literal.region());
        }
      }
      separators = Arrays.stream(scalars).boxed().toList();
    }

    /** {@return whether {@code ignore blank lines} is given so far} */
    boolean ignoresBlankLines() {
      return ignoreBlankLines;
    }

    Settings build() {
      List<String> prefixes = new ArrayList<>();
      comments.forEach(prefix -> prefixes.add(new String(prefix, StandardCharsets.UTF_8)));
      byte[] stopPrefix = stop;
      return new Settings(
          prefixes,
          stopPrefix == null ? null : new String(stopPrefix, StandardCharsets.UTF_8),
          separators,
          ignoreBlankLines);
    }
  }
}
