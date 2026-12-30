package dev.gecode.iris.bench;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;

class ReaderPhasesTest {
  private static final byte[] INPUT = "p cnf 3 2\n1 -2 0\n3 0\n".getBytes(UTF_8);

  private static String run(String phase, String mode) throws Exception {
    Path formats = Path.of(System.getProperty("iris.formats"));
    byte[] spec = Files.readAllBytes(formats.resolve("dimacs-cnf/dimacs-cnf.iris"));
    return ReaderPhases.run(spec, INPUT, "dimacs", phase, mode);
  }

  @Test
  void bothWaysToReadAColumnGiveItsSum() throws Exception {
    assertEquals("5\n", run("column", "print"));
    assertEquals("5\n", run("handles", "print"));
  }

  @Test
  void aCountGivesTheBytesOfOneOperation() throws Exception {
    String line = run("read", "count");
    assertTrue(line.matches("\\{.*\"bytes\":[1-9][0-9]*,\"retained_bytes\":-?[0-9]+}}\n"), line);
  }

  @Test
  void aMeasurementHasEverySample() throws Exception {
    String line = run("prepare", "2");
    assertTrue(
        line.matches("\\{.*\"wall_ns\":\\[[^,]+,[^,]+],\"cpu_ns\":\\[[^,]+,[^,]+]}\n"), line);
  }
}
