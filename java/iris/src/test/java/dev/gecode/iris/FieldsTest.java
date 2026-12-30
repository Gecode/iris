package dev.gecode.iris;

import static dev.gecode.iris.Fields.*;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import dev.gecode.iris.build.DynField;
import dev.gecode.iris.build.Iris;
import java.lang.reflect.AnnotatedParameterizedType;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.Arrays;
import java.util.List;
import java.util.TreeMap;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/** The handles that read data, without the spec builder. */
class FieldsTest {
  private static final Spec SPEC =
      Spec.parse(
          """
          n: int
          xs: [n] int
          rows: [n] choice { "a" => a { w: float }, "b" => b { name: word } }
          sections until eof {
            optional best: after "BEST" int
            optional order: after "ORDER" [n] int
          }
          """);

  @Test
  void handlesReadTheirTypes() {
    Data data = SPEC.read("2 5 6 a 1.5 b q");
    long n = data.get(intField("n"));
    assertEquals(2, n);
    long[] xs = data.get(int1("xs"));
    assertArrayEquals(new long[] {5, 6}, xs);
    List<Value.VariantValue> rows = data.get(variant1("rows"));
    assertEquals("b", rows.getLast().tag());
    @Nullable List<@Nullable Double> weights = data.get(optionalFloat1("rows.w"));
    assertEquals(Arrays.asList(1.5, null), weights);
    Values names = data.get(stringN("rows.name", 1));
    assertFalse(names.get(0).isPresent());
    assertEquals("null,q", names.get(0) + "," + names.get(1));
    assertEquals("[5,6]", data.get(dynamic("xs")).toString());
  }

  @Test
  void anOptionalHandleIsNullWhereTheFieldIsAbsent() {
    Field<@Nullable Long> best = optional(intField("best"));
    Field<long @Nullable []> order = optional(int1("order"));
    Data absent = SPEC.read("0");
    assertNull(absent.get(best));
    assertNull(absent.get(order));
    Data present = SPEC.read("3 1 2 3 a 1 a 1 a 1\nBEST\n7\nORDER\n3 2 1");
    assertEquals(7L, present.get(best));
    long[] values = present.get(order);
    assertNotNull(values);
    assertArrayEquals(new long[] {3, 2, 1}, values);
  }

  @Test
  void optionalTakesEachKindOnceAndNoOpenHandle() {
    for (Field<?> field :
        List.of(
            optional(intField("a")),
            optional(bigint1("a")),
            optional(float2("a")),
            optional(boolField("a")),
            optional(string1("a")),
            optional(recordField("a")),
            optional(variantField("a")),
            optional(intMatrixField("a")),
            optional(bigintMatrixField("a")),
            optional(floatMatrixField("a")))) {
      assertEquals("a", field.path());
    }
    for (Field<Values> open : List.of(dynamic("a"), intN("a", 1))) {
      var failure = assertThrows(IllegalArgumentException.class, () -> optional(open));
      assertEquals("the handle of 'a' is optional already", failure.getMessage());
    }
  }

  @Test
  void aPathIsNamesWithPointsBetweenThem() {
    for (String path : List.of("a", "_a", "a.b_1.C", "__")) {
      assertEquals(path, int1(path).path());
    }
    for (String path :
        List.of(
            "", ".", "a.", ".a", "a..b", "_", "a._", "_.a", "1a", "a-b", "a b", "\u00e4", "a\n")) {
      var failure = assertThrows(IllegalArgumentException.class, () -> intField(path));
      assertTrue(failure.toString().contains("'" + path + "' is not a path; "), path);
    }
  }

  @Test
  void theBuilderHasAFactoryOfEachNameWithTheSameValues() throws NoSuchMethodException {
    var ours = new TreeMap<String, String>();
    var builders = new TreeMap<String, String>();
    for (Method factory : Fields.class.getDeclaredMethods()) {
      if (Modifier.isPublic(factory.getModifiers()) && !factory.getName().equals("optional")) {
        ours.put(factory.getName(), values(factory));
        builders.put(
            factory.getName(),
            values(Iris.class.getMethod(factory.getName(), factory.getParameterTypes())));
      }
    }
    assertEquals(81, ours.size());
    assertEquals(builders, ours);
  }

  /** The type of the values of the handles that {@code factory} makes. */
  private static String values(Method factory) {
    return factory.getAnnotatedReturnType() instanceof AnnotatedParameterizedType handle
        ? handle.getAnnotatedActualTypeArguments()[0].toString()
        : factory.getReturnType() == DynField.class
            ? Values.class.getName()
            : factory.getReturnType().getName();
  }
}
