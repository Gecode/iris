package dev.gecode.iris.driver;

import static java.nio.charset.StandardCharsets.ISO_8859_1;
import static java.nio.charset.StandardCharsets.US_ASCII;
import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.ByteArrayOutputStream;
import java.nio.file.NoSuchFileException;
import org.junit.jupiter.api.Test;

class CommandLineTest {
  private static final String ASCII = "ANSI_X3.4-1968";
  private static final String RAW = "{\"p\":\"é😀\"}";

  /** What the JVM gives {@code main} for {@link #RAW} in the C locale. */
  private static final String DECODED = new String(RAW.getBytes(UTF_8), US_ASCII);

  /** A command line as {@code /proc/self/cmdline} spells it. */
  private static CommandLine.Source cmdline(String... entries) {
    return () -> {
      var bytes = new ByteArrayOutputStream();
      for (String entry : entries) {
        bytes.writeBytes(entry.getBytes(UTF_8));
        bytes.write(0);
      }
      return bytes.toByteArray();
    };
  }

  private static CommandLine.Source none() {
    return () -> {
      throw new NoSuchFileException("/proc/self/cmdline");
    };
  }

  @Test
  void keepsWhatTheJvmCouldNotHaveChanged() {
    String[] args = {"read", "s", "i", "--params", RAW};
    assertEquals(RAW, CommandLine.utf8(args, 4, "UTF-8", none()));
    String[] escaped = {"read", "s", "i", "--params", "{\"p\":\"\\u00e9\"}"};
    assertEquals(escaped[4], CommandLine.utf8(escaped, 4, ASCII, none()));
  }

  @Test
  void recoversTheBytesOfTheCommandLine() {
    String[] args = {"read", "s", "i", "--params", DECODED, "--version", "0.1"};
    var source =
        cmdline(
            "java", "-cp", "lib", "Main", "read", "s", "i", "--params", RAW, "--version", "0.1");
    assertEquals(RAW, CommandLine.utf8(args, 4, ASCII, source));
    String latin1 = new String(RAW.getBytes(UTF_8), ISO_8859_1);
    String[] decoded = {"read", "s", "i", "--params", latin1};
    var tail = cmdline("java", "Main", "read", "s", "i", "--params", RAW);
    assertEquals(RAW, CommandLine.utf8(decoded, 4, "ISO-8859-1", tail));
  }

  @Test
  void refusesWhatItCannotRecover() {
    String[] args = {"read", "s", "i", "--params", DECODED};
    assertThrows(IllegalStateException.class, () -> CommandLine.utf8(args, 4, ASCII, none()));
    var other = cmdline("java", "Main", "read", "t", "i", "--params", RAW);
    assertThrows(IllegalStateException.class, () -> CommandLine.utf8(args, 4, ASCII, other));
    var shorter = cmdline("--params", RAW);
    assertThrows(IllegalStateException.class, () -> CommandLine.utf8(args, 4, ASCII, shorter));
    String[] invalid = {"read", "s", "i", "--params", "\uFFFD"};
    CommandLine.Source latin1 =
        () ->
            new byte[] {
              'r',
              'e',
              'a',
              'd',
              0,
              's',
              0,
              'i',
              0,
              '-',
              '-',
              'p',
              'a',
              'r',
              'a',
              'm',
              's',
              0,
              (byte) 0xe9,
              0
            };
    assertThrows(IllegalStateException.class, () -> CommandLine.utf8(invalid, 4, ASCII, latin1));
    assertThrows(
        IllegalStateException.class,
        () -> CommandLine.utf8(args, 4, "no-such-charset", cmdline(args)));
  }
}
