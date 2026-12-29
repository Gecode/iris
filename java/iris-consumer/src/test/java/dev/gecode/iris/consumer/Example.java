package dev.gecode.iris.consumer;

import dev.gecode.iris.Spec;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;

/** A reader spec and input of the Specification's examples or the format library. */
final class Example {
  private final Spec spec;
  private final byte[] input;

  private Example(Spec spec, byte[] input) {
    this.spec = spec;
    this.input = input;
  }

  /** Loads the example in {@code conformance/cases/1.0/spec-examples/NAME}. */
  static Example load(String name) {
    Path directory =
        Path.of(System.getProperty("iris.repository"), "conformance/cases/1.0/spec-examples", name);
    return load(directory.resolve("spec.iris"), directory.resolve("input.bin"));
  }

  /** Loads the reader {@code formats/FORMAT/FORMAT.iris} and the input of one of its cases. */
  static Example format(String format, String name) {
    Path directory = Path.of(System.getProperty("iris.repository"), "formats", format);
    return load(
        directory.resolve(format + ".iris"),
        directory.resolve("cases").resolve(name).resolve("input.txt"));
  }

  private static Example load(Path spec, Path input) {
    try {
      return new Example(Spec.parse(Files.readAllBytes(spec)), Files.readAllBytes(input));
    } catch (IOException e) {
      throw new UncheckedIOException(e);
    }
  }

  Spec spec() {
    return spec;
  }

  byte[] input() {
    return input.clone();
  }
}
