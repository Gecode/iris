package dev.gecode.iris.consumer;

import dev.gecode.iris.Spec;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;

/** A reader spec and input of the Specification's examples, from the repository. */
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
    try {
      return new Example(
          Spec.parse(Files.readAllBytes(directory.resolve("spec.iris"))),
          Files.readAllBytes(directory.resolve("input.bin")));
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
