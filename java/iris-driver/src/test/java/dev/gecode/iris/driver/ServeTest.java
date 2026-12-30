package dev.gecode.iris.driver;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class ServeTest {
  private static List<String> serve(String... requests) throws IOException {
    var answers = new ByteArrayOutputStream();
    byte[] lines = (String.join("\n", requests) + "\n").getBytes(UTF_8);
    Serve.serve(new ByteArrayInputStream(lines), answers);
    return answers.toString(UTF_8).lines().toList();
  }

  private static String quoted(Path path) {
    return "\"" + path.toString().replace("\\", "\\\\") + "\"";
  }

  @Test
  void answersEachRequestOnOneLine(@TempDir Path directory) throws IOException {
    checkAnswers(directory);
  }

  private static void checkAnswers(Path directory) throws IOException {
    String spec = quoted(Files.writeString(directory.resolve("\u00e9.iris"), "param k: word\n"));
    String input = quoted(Files.writeString(directory.resolve("input"), ""));
    String read =
        "[\"read\", " + spec + "," + input + ",\"--params\",\"{\\\"k\\\":\\\"\u00e5\\\"}\"]";
    List<String> answers = serve("[\"parse\"," + spec + "]", read, "[]", read);
    String parsed =
        "{\"status\":0,\"stdout\":\"{\\\"iris\\\":\\\"1.0\\\",\\\"parsed\\\":true}\\u000a\",\"stderr\":\"\"}";
    assertEquals(4, answers.size());
    assertEquals(parsed, answers.get(0));
    assertTrue(answers.get(1).startsWith("{\"status\":0,"), answers.get(1));
    assertTrue(answers.get(2).startsWith("{\"status\":2,\"stdout\":\"\","), answers.get(2));
    assertEquals(answers.get(1), answers.get(3));
  }

  /** A request is UTF-8 in any locale, such as that of Windows, which decodes the command line. */
  @Test
  void takesArgumentsAsSpelledInAnyLocale(@TempDir Path directory) throws IOException {
    String property = "sun.jnu.encoding";
    String encoding = System.getProperty(property);
    System.setProperty(property, "Cp1252");
    try {
      checkAnswers(directory);
    } finally {
      System.setProperty(property, encoding);
    }
  }

  @Test
  void rejectsLinesThatAreNoRequest() {
    for (String line : List.of("", "{}", "[1]", "[\"a\"", "[\"a\"] x", "[\"a\",]")) {
      assertThrows(IllegalArgumentException.class, () -> serve(line), line);
    }
  }
}
