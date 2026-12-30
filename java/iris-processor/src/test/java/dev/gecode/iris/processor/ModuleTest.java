package dev.gecode.iris.processor;

import static java.nio.charset.StandardCharsets.UTF_8;
import static java.util.Objects.requireNonNull;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import java.io.IOException;
import java.lang.module.ModuleDescriptor;
import java.lang.module.ModuleFinder;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;
import java.util.jar.JarFile;
import java.util.stream.Collectors;
import javax.annotation.processing.Processor;
import org.junit.jupiter.api.Test;

/** The module of the published jar. */
class ModuleTest {
  private static final Path JAR = Path.of(requireNonNull(System.getProperty("iris.processorJar")));

  @Test
  void theJarIsANamedModuleThatExportsTheAnnotation() {
    ModuleDescriptor module =
        ModuleFinder.of(JAR).find("dev.gecode.iris.processor").orElseThrow().descriptor();
    assertFalse(module.isAutomatic());
    assertEquals(
        Set.of("dev.gecode.iris.processor"),
        module.exports().stream()
            .map(ModuleDescriptor.Exports::source)
            .collect(Collectors.toSet()));
    assertEquals(
        Set.of("dev.gecode.iris", "java.base", "java.compiler", "jdk.compiler"),
        module.requires().stream()
            .map(ModuleDescriptor.Requires::name)
            .collect(Collectors.toSet()));
  }

  /** javac finds the processor in the descriptor on a module path, and in the file otherwise. */
  @Test
  void theDescriptorAndTheServiceFileNameTheProcessor() throws IOException {
    ModuleDescriptor module =
        ModuleFinder.of(JAR).find("dev.gecode.iris.processor").orElseThrow().descriptor();
    List<String> provided =
        module.provides().stream()
            .filter(service -> service.service().equals(Processor.class.getName()))
            .flatMap(service -> service.providers().stream())
            .toList();
    assertEquals(List.of(IrisSpecProcessor.class.getName()), provided);
    try (var jar = new JarFile(JAR.toFile())) {
      var file = jar.getInputStream(jar.getEntry("META-INF/services/" + Processor.class.getName()));
      assertEquals(provided.getFirst(), new String(file.readAllBytes(), UTF_8).strip());
    }
  }
}
