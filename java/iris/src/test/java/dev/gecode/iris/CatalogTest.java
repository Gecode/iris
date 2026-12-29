package dev.gecode.iris;

import static java.nio.charset.StandardCharsets.UTF_8;
import static java.util.Objects.requireNonNull;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The public catalog API: what the conformance cases, which see only documents, cannot show. */
class CatalogTest {
  private static final Spec SPEC =
      Spec.parse(
          """
          instances key n {
            sections until "D" { optional n: "N" int }
            check present(n) "no number"
          }
          """);

  private static final String INPUT = "N 2\nD\nD\nN 2\nD\n";

  @Test
  void anEntryHasItsIndexKeyAndRejection() {
    Catalog catalog = SPEC.catalog(INPUT, "in");
    assertEquals(3, catalog.size());
    var two = new InstanceKey.IntKey(2);
    assertEquals(new CatalogEntry(0, two, null), catalog.get(0));
    assertEquals(new CatalogEntry(2, two, null), catalog.asList().getLast());
    CatalogEntry rejected = catalog.get(1);
    assertNull(rejected.key());
    assertEquals(1L, requireNonNull(rejected.rejection()).instance());
    int count = 0;
    for (CatalogEntry entry : catalog) {
      assertEquals(count++, entry.index());
    }
    assertThrows(IndexOutOfBoundsException.class, () -> catalog.get(3));
    assertThrows(UnsupportedOperationException.class, () -> catalog.asList().removeFirst());
  }

  @Test
  void theDocumentEmbedsTheErrorDocumentOfARejection() {
    Catalog catalog = SPEC.catalog(INPUT, "in");
    String rejection = requireNonNull(catalog.get(1).rejection()).toJson().strip();
    String key = "\"key\":{\"type\":\"int\",\"value\":2},\"rejection\":null}";
    assertEquals(
        "{\"iris\":\"1.0\",\"catalog\":[{\"index\":0,"
            + key
            + ",{\"index\":1,\"rejection\":"
            + rejection
            + "},{\"index\":2,"
            + key
            + "]}\n",
        catalog.toJson());
    Spec quoted = Spec.parse("instances key s { s: line rest }\n");
    assertEquals(
        "{\"iris\":\"1.0\",\"catalog\":[{\"index\":0,\"key\":{\"type\":\"string\","
            + "\"value\":\"a \\\"b\\\" å\"},\"rejection\":null}]}\n",
        quoted.catalog("a \"b\" å\n").toJson());
    assertEquals("{\"iris\":\"1.0\",\"catalog\":[]}\n", SPEC.catalog("").toJson());
  }

  @Test
  void keysOfDifferentTypesDiffer() {
    InstanceKey number = new InstanceKey.IntKey(2);
    InstanceKey text = new InstanceKey.StringKey("2");
    assertEquals(number.toString(), text.toString());
    assertTrue(!number.equals(text) && number.equals(new InstanceKey.IntKey(2)));
  }

  /** Each form of read, readAll and catalog reads the same input, with the origin it is given. */
  @Test
  void everyOperationTakesTheSameForms(@TempDir Path directory) throws IOException {
    Path file = Files.writeString(directory.resolve("input"), INPUT);
    byte[] bytes = INPUT.getBytes(UTF_8);
    ReadOptions none = ReadOptions.of();
    Selector last = Selector.index(2);
    for (Catalog catalog :
        List.of(
            SPEC.catalog(bytes),
            SPEC.catalog(bytes, "in"),
            SPEC.catalog(bytes, "in", none),
            SPEC.catalog(INPUT),
            SPEC.catalog(file),
            SPEC.catalog(file, none))) {
      assertEquals(3, catalog.size());
    }
    for (Data data :
        List.of(
            SPEC.read(bytes, last),
            SPEC.read(bytes, "in", last),
            SPEC.read(bytes, "in", last, none),
            SPEC.read(INPUT, last),
            SPEC.read(INPUT, "in", last),
            SPEC.read(file, last),
            SPEC.read(file, last, none))) {
      assertEquals(2, data.root().getLong("n"));
    }
    List<Runnable> all =
        List.of(
            () -> SPEC.readAll(bytes),
            () -> SPEC.readAll(bytes, "in"),
            () -> SPEC.readAll(bytes, "in", none),
            () -> SPEC.readAll(INPUT),
            () -> SPEC.readAll(INPUT, "in"),
            () -> SPEC.readAll(file),
            () -> SPEC.readAll(file, none));
    for (Runnable read : all) {
      IrisError error = assertThrows(IrisException.class, read::run).error();
      assertEquals("no number", error.message());
    }
  }

  @Test
  void theOriginIsTheNameOfTheInput(@TempDir Path directory) throws IOException {
    Path file = Files.writeString(directory.resolve("input"), "N x\n");
    List<Runnable> named =
        List.of(
            () -> SPEC.catalog(file),
            () -> SPEC.readAll(file),
            () -> SPEC.read(file, Selector.index(0)));
    for (Runnable read : named) {
      Span span = requireNonNull(assertThrows(IrisException.class, read::run).span());
      assertEquals(file.toString(), span.origin());
    }
    Span unnamed =
        requireNonNull(assertThrows(IrisException.class, () -> SPEC.catalog("N x\n")).span());
    assertNull(unnamed.origin());
    Path missing = directory.resolve("missing");
    assertThrows(UncheckedIOException.class, () -> SPEC.catalog(missing));
    assertThrows(UncheckedIOException.class, () -> SPEC.readAll(missing));
  }

  @Test
  void textWithoutAUtf8FormIsNoInput() {
    assertThrows(IllegalArgumentException.class, () -> SPEC.catalog("\ud83d"));
    assertThrows(IllegalArgumentException.class, () -> SPEC.readAll("\ud83d", "in"));
    assertThrows(IllegalArgumentException.class, () -> SPEC.read("\ud83d", Selector.index(0)));
  }

  @Test
  void deepReadersRunOnALargeStack() {
    int depth = 250;
    Spec deep =
        Spec.parse(
            "instances {\n" + "a: {\n".repeat(depth) + "x: int\n" + "}\n".repeat(depth) + "}");
    assertEquals(2, deep.catalog("1 2").size());
    assertTrue(deep.readAll("1 2").toJson().contains("\"x\":2"));
  }
}
