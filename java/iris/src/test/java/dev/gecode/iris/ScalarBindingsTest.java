package dev.gecode.iris;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * A local value bound to a scalar field or element, and a binder over an array of scalars, read as
 * that scalar, and a failed check through them selects the scalar's witness.
 */
class ScalarBindingsTest {
  private static List<PathElement> path(Object... elements) {
    return Arrays.stream(elements)
        .map(element ->
            element instanceof String name
                ? (PathElement) new PathElement.Name(name)
                : new PathElement.Index((Integer) element))
        .toList();
  }

  private static IrisError failure(String spec, String input) {
    return assertThrows(IrisException.class, () -> Spec.parse(spec).read(input, "in")).error();
  }

  @Test
  void aLocalValueBoundToAFieldIsThatScalar() {
    Data data = Spec.parse("a: int\nlet u = a\nb = u + 1\n").read("4\n");
    assertEquals(5, data.root().getLong("b"));
  }

  @Test
  void aLocalValueBoundToAnElementIsThatScalar() {
    Data data = Spec.parse("xs: [2] int\nlet u = xs[1]\nb = u\n").read("4 5\n");
    assertEquals(5, data.root().getLong("b"));
  }

  @Test
  void aFailedCheckOnALocalAliasSelectsTheAliasedInput() {
    IrisError field = failure("a: int\nlet u = a\ncheck u > 9 \"u\"\n", "4\n");
    assertEquals(ErrorCode.E_CHECK_FAILED, field.code());
    assertEquals(path("a"), field.path());
    assertEquals(new Span("in", 0, 1, 1, 1), field.inputSpan());

    IrisError element = failure("xs: [3] int\nlet u = xs[1]\ncheck u > 1 \"u\"\n", "2 1 3\n");
    assertEquals(path("xs", 1), element.path());
    assertEquals(new Span("in", 2, 3, 1, 3), element.inputSpan());
    assertEquals(List.of(), element.context());
  }

  @Test
  void binderAggregatesFoldArraysOfScalars() {
    Spec spec =
        Spec.parse(
            """
            xs: [3] int
            check all(x in xs: x > 0) "pos"
            b = any(x in xs: x > 2)
            c = all(x in xs: all(y in xs: x + y > 1))
            s = sum(x in xs where x > 1: x)
            m = max(xs)
            n = 0 - min(xs)
            """);
    Value.RecordValue root = spec.read("1 2 3\n").root();
    assertTrue(root.getBoolean("b"));
    assertTrue(root.getBoolean("c"));
    assertEquals(5, root.getLong("s"));
    assertEquals(3, root.getLong("m"));
    assertEquals(-1, root.getLong("n"));
    assertFalse(
        Spec.parse("xs: [3] int\nb = any(x in xs: x > 3)\n")
            .read("1 2 3\n")
            .root()
            .getBoolean("b"));
  }

  @Test
  void aFailedAllOverScalarsSelectsTheFirstFailingElement() {
    IrisError error = failure("xs: [3] int\ncheck all(x in xs: x > 1) \"big\"\n", "2 1 3\n");
    assertEquals(ErrorCode.E_CHECK_FAILED, error.code());
    assertEquals("big", error.message());
    assertEquals(path("xs", 1), error.path());
    assertEquals(new Span("in", 2, 3, 1, 3), error.inputSpan());
    assertEquals(List.of(), error.context());
  }

  @Test
  void aFailedNestedAllCarriesTheOuterElementAsContext() {
    IrisError error =
        failure(
            "xs: [3] int\ncheck all(x in xs: all(y in xs: x >= y)) \"first is greatest\"\n",
            "3 1 2\n");
    assertEquals(path("xs", 0), error.path());
    assertEquals(new Span("in", 0, 1, 1, 1), error.inputSpan());
    assertEquals(
        List.of(new IrisError.Witness(path("xs", 1), new Span("in", 2, 3, 1, 3))), error.context());
  }

  @Test
  void aFailedCheckOnAComputedFieldNamesTheFieldAtTheStartOfItsRecord() {
    IrisError inRow =
        failure("row: [2] { a: int, len = a + 1\ncheck len < 5 \"short\" }\n", "3\n  9\n");
    assertEquals(path("row", 1, "len"), inRow.path());
    assertEquals(new Span("in", 4, 4, 2, 3), inRow.inputSpan());
    assertEquals(List.of(), inRow.context());

    IrisError inBinder =
        failure(
            "row: [2] { a: int, len = a + 1 }\ncheck all(r in row: r.len < 5) \"short\"\n",
            "3\n  9\n");
    assertEquals(path("row", 1, "len"), inBinder.path());
    assertEquals(new Span("in", 4, 4, 2, 3), inBinder.inputSpan());
    assertEquals(
        List.of(new IrisError.Witness(path("row", 1), new Span("in", 4, 4, 2, 3))),
        inBinder.context());
  }
}
