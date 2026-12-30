package dev.gecode.iris.build;

import dev.gecode.iris.build.State.Definition;
import dev.gecode.iris.build.Token.Level;
import dev.gecode.iris.internal.access.CallSites;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * Prints what a builder recorded as {@code iris fmt} writes it with no line limit, and its
 * expressions with no more parentheses than they need.
 */
final class Printer {
  private static final int COMPARISON = 3;
  private static final int UNARY = 6;
  private static final int ATOM = 7;

  /**
   * The text of a reader spec.
   *
   * @param text the text
   * @param sites the call site of each line
   */
  record Printed(String text, CallSites sites) {}

  /** A printed operand with the precedence of its outermost operator. */
  private record Item(String text, int precedence) {
    String at(int minimum) {
      return precedence < minimum ? "(" + text + ")" : text;
    }
  }

  private final StringBuilder out = new StringBuilder();
  private final List<StackTraceElement> lines = new ArrayList<>();
  private final Deque<StackTraceElement> blocks = new ArrayDeque<>();
  private final Set<String> taken;
  private final Map<Object, String> generated = new HashMap<>();
  private boolean inString;

  private Printer(Set<String> taken) {
    this.taken = taken;
  }

  static Printed print(State state) {
    Set<String> taken = new HashSet<>(state.names);
    for (Token token : state.tokens) {
      if (token instanceof Token.Expression(List<Op> ops, Level level)) {
        ops.forEach(op -> names(op, taken));
      }
    }
    return new Printer(taken).print(state.tokens);
  }

  /** Adds the names that {@code op} writes, which generated names must not capture. */
  private static void names(Op op, Set<String> taken) {
    String written =
        switch (op) {
          case Op.Name(String name) -> name;
          case Op.Member(String name) -> name;
          case Op.Comprehension comprehension -> comprehension.name();
          default -> null;
        };
    if (written != null) {
      taken.addAll(List.of(written.split("\\.")));
    }
  }

  private Printed print(List<Token> tokens) {
    for (int k = 0; k < tokens.size(); k++) {
      switch (tokens.get(k)) {
        case Token.Statement(StackTraceElement site) -> {
          if (!out.isEmpty()) {
            line();
          }
          if (!inString) {
            lines.add(site);
          }
        }
        case Token.Text(String text) -> append(text);
        case Token.Expression(List<Op> ops, Level level) -> append(expression(ops, level));
        case Token.InString(boolean inside) -> inString = inside;
        case Token.Open open -> {
          append(out.charAt(out.length() - 1) == ' ' ? "{" : " {");
          if (tokens.get(k + 1) instanceof Token.Close) {
            append("}");
            k++;
          } else {
            blocks.push(lines.getLast());
          }
        }
        case Token.Close close -> {
          StackTraceElement site = blocks.pop();
          line();
          append("}");
          if (!inString) {
            lines.add(site);
          }
        }
      }
    }
    if (!out.isEmpty()) {
      out.append('\n');
    }
    return new Printed(out.toString(), new CallSites(lines));
  }

  private void line() {
    append("\n" + "  ".repeat(blocks.size()));
  }

  private void append(String text) {
    out.append(inString ? Text.escaped(text) : text);
  }

  /** A name for a binder or an index that nothing else in the text has. */
  private String fresh(Object identity, String base) {
    String known = generated.get(identity);
    if (known != null) {
      return known;
    }
    String name = base;
    for (int count = 2; !taken.add(name); count++) {
      name = base + count;
    }
    generated.put(identity, name);
    return name;
  }

  @CanIgnoreReturnValue
  private String binder(Object identity, @Nullable String name) {
    if (name != null) {
      generated.put(identity, name);
      return name;
    }
    return fresh(identity, "x");
  }

  private String expression(List<Op> ops, Level level) {
    // A binder is met before the comprehension that names it.
    for (Op op : ops) {
      if (op instanceof Op.Comprehension comprehension && comprehension.name() != null) {
        binder(comprehension.identity(), comprehension.name());
      }
    }
    Deque<Item> stack = new ArrayDeque<>();
    for (Op op : ops) {
      stack.push(item(op, stack));
    }
    String text = stack.pop().at(level.precedence);
    boolean key = level == Level.COUNT && text.matches("key([.\\[].*)?");
    return key ? "(" + text + ")" : text;
  }

  /** The item that {@code op} makes of the operands it pops. */
  private Item item(Op op, Deque<Item> stack) {
    return switch (op) {
      case Op.IntLiteral(long value) -> number(Long.toString(value));
      case Op.BigIntLiteral literal -> number(literal.value() + "n");
      case Op.FloatLiteral(double value) -> number(FloatText.of(value));
      case Op.StringLiteral(String value) -> new Item(Text.quoted(value), ATOM);
      case Op.BoolLiteral(boolean value) -> new Item(Boolean.toString(value), ATOM);
      case Op.Name(String name) -> new Item(name, ATOM);
      case Op.Local(Definition definition) -> new Item(fresh(definition, "i"), ATOM);
      case Op.Binder binder -> new Item(fresh(binder.identity(), "x"), ATOM);
      case Op.Unary(Op.Prefix prefix) -> new Item(prefix.text + stack.pop().at(UNARY), UNARY);
      case Op.Binary(Op.Operator operator) -> {
        int precedence = operator.precedence;
        // Comparisons do not chain.
        boolean comparison = precedence == COMPARISON;
        String right = stack.pop().at(precedence + 1);
        String left = stack.pop().at(comparison ? precedence + 1 : precedence);
        yield new Item(left + " " + operator.text + " " + right, precedence);
      }
      case Op.Is(String tag) -> new Item(stack.pop().at(COMPARISON + 1) + " is " + tag, COMPARISON);
      case Op.Member(String name) -> new Item(stack.pop().at(ATOM) + "." + name, ATOM);
      case Op.At at -> {
        String index = stack.pop().text();
        yield new Item(stack.pop().at(ATOM) + "[" + index + "]", ATOM);
      }
      case Op.Call(String function) -> new Item(function + "(" + stack.pop().text() + ")", ATOM);
      case Op.Comprehension comprehension -> {
        String body = stack.pop().text();
        String filter = comprehension.filtered() ? " where " + stack.pop().text() : "";
        String domain = stack.pop().text();
        String name = binder(comprehension.identity(), comprehension.name());
        yield new Item(
            comprehension.function() + "(" + name + " in " + domain + filter + ": " + body + ")",
            ATOM);
      }
      case Op.Ref ref -> throw new IllegalStateException("not resolved: " + ref);
      case Op.Parameter parameter -> throw new IllegalStateException("not resolved: " + parameter);
      case Op.Select select -> throw new IllegalStateException("not resolved: " + select);
    };
  }

  private static Item number(String text) {
    return new Item(text, text.startsWith("-") ? UNARY : ATOM);
  }
}
