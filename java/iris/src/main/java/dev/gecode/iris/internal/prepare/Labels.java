package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Region;
import java.util.ArrayList;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** The rules that keep the labels of sections and their terminator apart. */
final class Labels {
  private Labels() {}

  /**
   * A label of an arm.
   *
   * @param text its normalized text
   * @param after whether it must be the whole line
   * @param region the quoted string
   */
  record Label(String text, boolean after, Region region) {}

  /** Returns the labels of {@code arms} in order. */
  static List<Label> of(List<Ast.Arm> arms) {
    List<Label> labels = new ArrayList<>();
    for (Ast.Arm arm : arms) {
      for (Ast.Literal label : arm.labels()) {
        labels.add(new Label(normalized(label.value()), arm.after(), label.region()));
      }
    }
    return labels;
  }

  /**
   * Returns {@code label} with one space for each run of spaces and tabs, and none at its ends or
   * beside a colon, where a match allows any number of them.
   */
  static String normalized(String label) {
    return collapsed(label).replaceAll("^ | $", "");
  }

  /** Returns {@code text} with one space for each run of blanks, and none beside a colon. */
  static String collapsed(String text) {
    return text.replaceAll("[ \\t]+", " ").replaceAll(" ?: ?", ":");
  }

  /** Returns the text of {@code label} up to its first space or colon. */
  static String firstWord(String label) {
    int end = 0;
    while (end < label.length() && label.charAt(end) != ' ' && label.charAt(end) != ':') {
      end++;
    }
    return label.substring(0, end);
  }

  /** Returns the first label that a line could match together with an earlier one, or null. */
  static @Nullable Region overlapping(List<Label> labels) {
    for (int k = 0; k < labels.size(); k++) {
      for (Label earlier : labels.subList(0, k)) {
        if (overlap(earlier, labels.get(k))) {
          return labels.get(k).region();
        }
      }
    }
    return null;
  }

  private static boolean overlap(Label one, Label other) {
    if (one.after() && other.after()) {
      return one.text().equals(other.text());
    }
    if (one.after() == other.after()) {
      return covers(one.text(), other.text()) || covers(other.text(), one.text());
    }
    // A line that is just the text of both belongs to the arm that reads after it.
    Label line = one.after() ? one : other;
    Label prefix = one.after() ? other : one;
    return !line.text().equals(prefix.text()) && covers(line.text(), prefix.text());
  }

  /** Returns whether each line that starts with the label {@code line} matches {@code prefix}. */
  private static boolean covers(String line, String prefix) {
    if (!line.startsWith(prefix)) {
      return false;
    }
    String rest = line.substring(prefix.length());
    return rest.isEmpty() || prefix.endsWith(":") || rest.startsWith(" ") || rest.startsWith(":");
  }

  /**
   * Returns the first label whose lines a terminator would end the sections at, or null.
   *
   * @param word the word that commits a line to the terminator, or null if an int does
   */
  static @Nullable Region closed(List<Label> labels, @Nullable String word) {
    for (Label label : labels) {
      String first = firstWord(label.text());
      if (word == null ? first.matches("[+-]?[0-9]+") : first.equals(word)) {
        return label.region();
      }
    }
    return null;
  }
}
