package dev.gecode.iris.build;

import java.util.ArrayList;
import java.util.List;

/**
 * The pattern of a line, a section terminator or the branch of a choice: text with captures in it.
 *
 * <p>It is written as a template, in which each {@code {}} stands for the next capture: {@code
 * pattern("p cnf {} {}", capture(n, atLeast(0)), capture(m, atLeast(0)))}. A brace that is text is
 * doubled, <code>{{</code> or <code>}}</code>, as in Iris.
 */
public final class Pattern {
  /** The text before, between and after the captures, one more than there are captures. */
  private final List<String> texts;

  private final List<Capture> captures;

  private Pattern(List<String> texts, List<Capture> captures) {
    this.texts = texts;
    this.captures = captures;
  }

  static Pattern of(String template, Capture... captures) {
    Names.text(template);
    List<String> texts = new ArrayList<>();
    StringBuilder text = new StringBuilder();
    int k = 0;
    while (k < template.length()) {
      char c = template.charAt(k);
      if (c != '{' && c != '}') {
        text.append(c);
        k++;
        continue;
      }
      char next = k + 1 < template.length() ? template.charAt(k + 1) : '\0';
      if (next == c) {
        text.append(c);
      } else if (c == '{' && next == '}') {
        texts.add(text.toString());
        text.setLength(0);
      } else {
        throw Names.unprintable(
            "a pattern has a `" + c + "` that is neither doubled nor part of a `{}`");
      }
      k += 2;
    }
    texts.add(text.toString());
    if (texts.size() != captures.length + 1) {
      throw Names.unprintable(
          "the pattern has "
              + count(texts.size() - 1, "`{}`")
              + " and "
              + count(captures.length, "capture"));
    }
    for (String between : texts.subList(1, Math.max(1, texts.size() - 1))) {
      if (between.isEmpty()) {
        throw Names.unprintable("a pattern cannot have two captures without text between them");
      }
    }
    return new Pattern(List.copyOf(texts), List.of(captures));
  }

  private static String count(int count, String noun) {
    return count == 1 ? "1 " + noun : count + " " + noun + "s";
  }

  /** Writes the pattern, whose captures become fields of {@code block}. */
  void write(Block block, StackTraceElement site) {
    block.text("\"" + literal(texts.getFirst()));
    for (int k = 0; k < captures.size(); k++) {
      Capture capture = captures.get(k);
      String name = capture.handle == null ? "_" : block.fieldName(capture.handle, site);
      block.text("{" + name + ":");
      block.inString(true);
      capture.scalar.body.write(block, block.place(), site);
      block.inString(false);
      block.text("}" + literal(texts.get(k + 1)));
      if (capture.handle != null) {
        block.field(capture.handle, site);
      }
    }
    block.text("\"");
  }

  private static String literal(String text) {
    return Text.escaped(text.replace("{", "{{").replace("}", "}}"));
  }
}
