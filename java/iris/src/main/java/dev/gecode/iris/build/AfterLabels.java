package dev.gecode.iris.build;

/**
 * The labels of a section arm that reads from the line after the label's line on: {@code after
 * "NAME" | "Name"}, as {@link Iris#after after} makes them. What follows them is a {@link Reader},
 * so an arm with them takes no default and no {@code keyed}.
 *
 * @param labels the labels
 */
public record AfterLabels(Labels labels) {
  String text() {
    return "after " + labels.text();
  }
}
