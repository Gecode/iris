package dev.gecode.iris.build;

import dev.gecode.iris.build.BuildException.Kind;
import java.util.List;

/** Checks of the names that a caller gives. */
final class Names {
  private Names() {}

  /** Returns {@code name}, which must be an Iris name. */
  @CanIgnoreReturnValue
  static String check(String name) {
    if (!Text.isName(name)) {
      throw unprintable("'" + name + "' is not a name; names are identifiers other than `_`");
    }
    return name;
  }

  /** Returns {@code text}, which must be Unicode text. */
  @CanIgnoreReturnValue
  static String text(String text) {
    if (text.codePoints()
        .anyMatch(c -> c >= Character.MIN_SURROGATE && c <= Character.MAX_SURROGATE)) {
      throw unprintable("a string with an unpaired surrogate is no text");
    }
    return text;
  }

  /** {@code text} as a string literal. */
  static String quoted(String text) {
    return Text.quoted(text(text));
  }

  static BuildException unprintable(String reason) {
    return BuildException.check(Kind.PRINTABLE, reason, Site.caller(), null);
  }

  /** The names of {@code path}, which has points between them. */
  static List<String> path(String path) {
    List<String> names = List.of(path.split("\\.", -1));
    names.forEach(Names::check);
    return names;
  }
}
