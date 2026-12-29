package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Region;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.Deque;
import java.util.List;
import java.util.regex.Pattern;
import java.util.stream.IntStream;
import org.jspecify.annotations.Nullable;

/** The rules that keep the labels of sections and their terminator apart. */
final class Labels {
  private static final Pattern BLANKS = Pattern.compile("[ \\t]+");
  private static final Pattern COLON = Pattern.compile(" ?: ?");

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
    String collapsed = collapsed(label);
    int start = collapsed.startsWith(" ") ? 1 : 0;
    int end = collapsed.length();
    return collapsed.substring(start, end > start && collapsed.endsWith(" ") ? end - 1 : end);
  }

  /** Returns {@code text} with one space for each run of blanks, and none beside a colon. */
  static String collapsed(String text) {
    return COLON.matcher(BLANKS.matcher(text).replaceAll(" ")).replaceAll(":");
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
    // The labels that a label starts with sort before it, and those between them and it start with
    // them too, so the inline ones among them form a stack.
    int[] sorted =
        IntStream.range(0, labels.size())
            .boxed()
            .sorted(Comparator.comparing(place -> labels.get(place).text()))
            .mapToInt(Integer::intValue)
            .toArray();
    Deque<Integer> starts = new ArrayDeque<>();
    String lastAfter = null;
    int first = labels.size();
    for (int place : sorted) {
      Label label = labels.get(place);
      while (!starts.isEmpty() && !label.text().startsWith(labels.get(starts.peek()).text())) {
        starts.pop();
      }
      for (int start : starts) {
        if (covers(label, labels.get(start).text())) {
          first = Math.min(first, Math.max(start, place));
        }
      }
      if (!label.after()) {
        starts.push(place);
      } else {
        // Of equal labels, the earlier one comes first.
        if (label.text().equals(lastAfter)) {
          first = Math.min(first, place);
        }
        lastAfter = label.text();
      }
    }
    return first < labels.size() ? labels.get(first).region() : null;
  }

  /**
   * Returns whether each line that matches {@code label} also matches the inline label {@code
   * prefix}, with which it starts. A line that is just the text of both belongs to an arm that
   * reads after it.
   */
  private static boolean covers(Label label, String prefix) {
    String rest = label.text().substring(prefix.length());
    return rest.isEmpty()
        ? !label.after()
        : prefix.endsWith(":") || rest.startsWith(" ") || rest.startsWith(":");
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
