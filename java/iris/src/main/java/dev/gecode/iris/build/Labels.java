package dev.gecode.iris.build;

import java.util.List;
import java.util.stream.Collectors;

/**
 * The labels of a section arm, any of which starts it: {@code "NAME" | "Name"}.
 *
 * @param labels the labels, in order
 */
public record Labels(List<String> labels) {
  /** Copies the labels. */
  public Labels {
    labels = List.copyOf(labels);
    labels.forEach(Names::text);
  }

  String text() {
    return labels.stream().map(Text::quoted).collect(Collectors.joining(" | "));
  }
}
