package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.stream.IntStream;
import java.util.stream.Stream;
import org.junit.jupiter.api.DynamicTest;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.TestFactory;

/**
 * Every form in which a reader spec nests reads at the 256 levels of the maximum and stops one
 * deeper. The forms are those of {@code conformance/nesting.toml}, which the tests of the other
 * languages read too. The caller has a small stack, so that all deep work runs on the stacks of the
 * library.
 */
class NestingTest {
  private static final long CALLER_STACK = 512 * 1024;

  /** A form of nesting: the values of its table by their keys. */
  private record Form(Map<String, String> values) {
    String text(String key) {
      return values.getOrDefault(key, "");
    }

    int deepest() {
      return Integer.parseInt(text("deepest"));
    }

    /** Returns the reader spec nested {@code depth} deep. */
    String spec(int depth) {
      return part("before", 0, depth)
          + repeated("open", depth)
          + part("inner", 0, depth)
          + repeated("close", depth)
          + part("after", 0, depth)
          + repeated("again", depth)
          + part("end", 0, depth);
    }

    private String repeated(String key, int depth) {
      var text = new StringBuilder();
      IntStream.rangeClosed(1, depth).forEach(k -> text.append(part(key, k, depth)));
      return text.toString();
    }

    private String part(String key, int number, int depth) {
      return text(key)
          .replace("$i", Integer.toString(number))
          .replace("$p", Integer.toString(number - 1))
          .replace("$n", Integer.toString(depth));
    }

    /** Returns the input of the reader spec nested {@code depth} deep. */
    String input(int depth) {
      return text("header").repeat(depth) + text("input");
    }
  }

  /** Reads the forms of the table, whose comment describes the part of TOML that it uses. */
  private static List<Form> forms() throws IOException {
    Path table = Path.of(System.getProperty("iris.repository"), "conformance/nesting.toml");
    List<Form> forms = new ArrayList<>();
    for (String line : Files.readAllLines(table, UTF_8)) {
      if (line.isEmpty() || line.startsWith("#")) {
        continue;
      }
      if (line.equals("[[form]]")) {
        forms.add(new Form(new HashMap<>()));
        continue;
      }
      int equals = line.indexOf(" = ");
      assertTrue(equals > 0, line);
      forms.getLast().values().put(line.substring(0, equals), unquoted(line.substring(equals + 3)));
    }
    return forms;
  }

  private static String unquoted(String value) {
    if (!value.startsWith("\"")) {
      return value;
    }
    assertTrue(value.length() > 1 && value.endsWith("\""), value);
    // The table escapes line breaks, quotes and backslashes as Java does.
    return value.substring(1, value.length() - 1).translateEscapes();
  }

  /** Runs {@code work} on a thread with a small stack. */
  private static void onASmallStack(Runnable work) throws InterruptedException {
    var task = new FutureTask<>(work, null);
    var thread = new Thread(null, task, "small-stack", CALLER_STACK);
    thread.start();
    try {
      task.get();
    } catch (ExecutionException e) {
      throw new AssertionError(e.getCause());
    } finally {
      thread.join();
    }
  }

  @TestFactory
  Stream<DynamicTest> readsEachFormAtItsDeepestAndStopsOneDeeper() throws IOException {
    List<Form> forms = forms();
    assertFalse(forms.isEmpty());
    return forms.stream()
        .map(form -> DynamicTest.dynamicTest(form.text("name"), () -> onASmallStack(check(form))));
  }

  private static Runnable check(Form form) {
    return () -> {
      int deepest = form.deepest();
      readDeepest(form, form.spec(deepest), form.input(deepest));
      assertStops(form.spec(deepest + 1));
      assertStops(form.spec(2000));
    };
  }

  /** Reads {@code form} at its deepest, and uses what it reads. */
  private static void readDeepest(Form form, String source, String input) {
    String result = form.text("result");
    if (result.startsWith("E-")) {
      var failure = assertThrows(IrisException.class, () -> Spec.parse(source));
      assertEquals(result, failure.error().code().text());
      return;
    }
    Spec spec = Spec.parse(source);
    if (result.equals("reads all")) {
      assertFalse(spec.readAll(input).toJson().isEmpty());
      return;
    }
    Data data = spec.read(input);
    assertFalse(data.toJson().isEmpty());
    // Most of the data has no dzn form, which must not take the stack either.
    ends(data::toDzn);
    // A read that fails unwinds from the innermost reader.
    ends(() -> spec.read(input + " 1 z"));
    if (!input.isEmpty()) {
      ends(() -> spec.read(input.substring(0, input.length() - 1) + "z"));
    }
  }

  /** Runs {@code work}, which may fail with an error of the language and in no other way. */
  private static void ends(Runnable work) {
    try {
      work.run();
    } catch (IrisException e) {
      assertFalse(e.getMessage().isEmpty());
    }
  }

  private static void assertStops(String source) {
    var stop = assertThrows(ResourceStopException.class, () -> Spec.parse(source));
    assertEquals("the reader spec nests too deeply, beyond 256 levels", stop.getMessage());
    // The count stopped it, and not the end of a stack.
    assertNull(stop.getCause());
  }

  @Test
  void aLongChainOfNamedTestsNestsNoExpression() throws InterruptedException {
    var chain = new StringBuilder("k: int\nlet b0 = k == 1\n");
    for (int k = 1; k <= 20_000; k++) {
      chain.append("let b%d = b%d && b0\n".formatted(k, k - 1));
    }
    chain.append("sections until eof {\n  required when b20000 a: \"a\" int\n}\n");
    onASmallStack(() -> {
      Spec spec = Spec.parse(chain.toString());
      assertEquals(2, spec.read("2\n").root().getLong("k"));
      assertThrows(IrisException.class, () -> spec.read("1\n"));
    });
  }

  @Test
  void theSignOfAZeroIsALevel() {
    // The uses of named readers put 254 levels around the bound, which holds two more.
    String bound = "type T0 = %s..9\n";
    var uses = new StringBuilder();
    IntStream.rangeClosed(1, 126)
        .forEach(k -> uses.append("type T%d = [1] T%d\n".formatted(k, k - 1)));
    uses.append("x: T126\n");
    assertFalse(Spec.parse(bound.formatted("((0))") + uses).read("5").toJson().isEmpty());
    assertFalse(Spec.parse(bound.formatted("(-0)") + uses).read("5").toJson().isEmpty());
    assertStops(bound.formatted("((-0))") + uses);
  }
}
