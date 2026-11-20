package dev.gecode.iris.driver;

import static java.nio.charset.StandardCharsets.UTF_8;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.Charset;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Optional;

/**
 * Gives an argument as the bytes on the command line spell it in UTF-8.
 *
 * <p>The JVM decodes {@code main}'s arguments with {@code sun.jnu.encoding}, the locale's encoding,
 * before {@code main} runs, so only ASCII is sure to survive outside a UTF-8 locale. On Linux the
 * kernel keeps the original bytes in {@code /proc/self/cmdline}: the launcher's arguments, then
 * {@code main}'s, each ended by a NUL byte. The start script runs the JVM in {@code C.UTF-8} in
 * place of an ASCII locale, where no non-ASCII path could open anyway. Other locales, such as
 * ISO-8859-1, stay, as the paths of the request are in their encoding, and so does the locale of a
 * JVM started directly.
 *
 * <p>On Windows {@code java} reads its command line in the ANSI code page, whatever the console's
 * code page is. Characters outside that code page have become other characters, often {@code ?},
 * before the driver sees them, so it only catches those inside the code page.
 */
final class CommandLine {
  private static final Path PROC_CMDLINE = Path.of("/proc/self/cmdline");

  private CommandLine() {}

  /**
   * Returns {@code args[index]} as UTF-8, recovering it from {@code /proc/self/cmdline} when the
   * JVM may have changed it.
   *
   * @throws IllegalStateException when the argument may have changed and cannot be recovered
   */
  static String utf8(String[] args, int index) {
    String encoding = System.getProperty("sun.jnu.encoding", UTF_8.name());
    return utf8(args, index, encoding, () -> Files.readAllBytes(PROC_CMDLINE));
  }

  /** Reads the raw command line, failing where the platform keeps none. */
  @FunctionalInterface
  interface Source {
    byte[] read() throws IOException;
  }

  /**
   * Returns {@code args[index]} as UTF-8, given the encoding the JVM decoded {@code args} in and
   * the raw command line. The raw command line is used only when each of its last {@code
   * args.length} entries decodes in {@code encoding} to the matching argument, so it is known to be
   * the one that {@code args} came from.
   *
   * @throws IllegalStateException when the argument may have changed and cannot be recovered
   */
  static String utf8(String[] args, int index, String encoding, Source source) {
    String argument = args[index];
    if (UTF_8.name().equalsIgnoreCase(encoding) || argument.chars().allMatch(c -> c < 0x80)) {
      return argument;
    }
    return recover(args, index, encoding, source)
        .orElseThrow(() ->
            new IllegalStateException(
                "non-ASCII --params needs a UTF-8 locale, Linux or JSON escapes; this locale"
                    + " uses "
                    + encoding));
  }

  private static Optional<String> recover(
      String[] args, int index, String encoding, Source source) {
    List<byte[]> entries;
    Charset platform;
    try {
      entries = entries(source.read());
      platform = Charset.forName(encoding);
    } catch (IOException | IllegalArgumentException e) {
      return Optional.empty();
    }
    int first = entries.size() - args.length;
    if (first < 0) {
      return Optional.empty();
    }
    for (int k = 0; k < args.length; k++) {
      if (!new String(entries.get(first + k), platform).equals(args[k])) {
        return Optional.empty();
      }
    }
    try {
      return Optional.of(UTF_8.newDecoder().decode(ByteBuffer.wrap(entries.get(first + index))))
          .map(CharSequence::toString);
    } catch (CharacterCodingException e) {
      return Optional.empty();
    }
  }

  /** Splits a command line into its NUL-ended entries. */
  private static List<byte[]> entries(byte[] commandLine) {
    List<byte[]> entries = new ArrayList<>();
    int start = 0;
    for (int k = 0; k < commandLine.length; k++) {
      if (commandLine[k] == 0) {
        entries.add(Arrays.copyOfRange(commandLine, start, k));
        start = k + 1;
      }
    }
    return entries;
  }
}
