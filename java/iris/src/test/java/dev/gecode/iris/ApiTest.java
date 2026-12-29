package dev.gecode.iris;

import static java.util.Objects.requireNonNull;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import dev.gecode.iris.build.Iris;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.lang.module.ModuleDescriptor;
import java.lang.module.ModuleFinder;
import java.lang.reflect.Executable;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.net.URISyntaxException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.OptionalInt;
import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import org.jspecify.annotations.NullMarked;
import org.junit.jupiter.api.Test;

/** The shape of the exported package, and the parts of it that no other test reaches. */
class ApiTest {
  private static final String PACKAGE = "dev.gecode.iris";
  private static final String BUILD = PACKAGE + ".build";
  private static final Set<String> EXPORTED = Set.of(PACKAGE, BUILD);

  private static Path classes() throws URISyntaxException {
    return Path.of(Spec.class.getProtectionDomain().getCodeSource().getLocation().toURI());
  }

  private static ModuleDescriptor module() throws URISyntaxException {
    return ModuleFinder.of(classes()).find(PACKAGE).orElseThrow().descriptor();
  }

  /** Returns every public class of the exported packages, nested ones included. */
  private static List<Class<?>> publicClasses()
      throws IOException, URISyntaxException, ClassNotFoundException {
    List<Class<?>> found = new ArrayList<>();
    for (String exported : EXPORTED) {
      try (Stream<Path> files = Files.list(classes().resolve(exported.replace('.', '/')))) {
        for (Path file : files.toList()) {
          String name = file.getFileName().toString();
          if (name.endsWith(".class") && !name.equals("package-info.class")) {
            String binary = name.substring(0, name.length() - ".class".length());
            Class<?> candidate = Class.forName(exported + "." + binary);
            if (Modifier.isPublic(candidate.getModifiers())) {
              found.add(candidate);
            }
          }
        }
      }
    }
    return found;
  }

  @Test
  void theModuleExportsOnlyThePublicPackages() throws URISyntaxException {
    ModuleDescriptor module = module();
    assertEquals(
        EXPORTED,
        module.exports().stream()
            .map(ModuleDescriptor.Exports::source)
            .collect(Collectors.toSet()));
    assertTrue(module.exports().stream().noneMatch(ModuleDescriptor.Exports::isQualified));
    assertTrue(module.opens().isEmpty());
    for (String name : module.packages()) {
      assertTrue(EXPORTED.contains(name) || name.startsWith(PACKAGE + ".internal."), name);
    }
  }

  @Test
  void theModuleRequiresOnlyTheBaseAndStaticJspecify() throws URISyntaxException {
    Map<String, ModuleDescriptor.Requires> requires =
        module().requires().stream()
            .collect(Collectors.toMap(ModuleDescriptor.Requires::name, r -> r));
    assertEquals(Set.of("java.base", "org.jspecify"), requires.keySet());
    assertTrue(
        requireNonNull(requires.get("org.jspecify"))
            .modifiers()
            .contains(ModuleDescriptor.Requires.Modifier.STATIC));
  }

  @Test
  void theExportedPackagesAreNullMarked() {
    assertTrue(Spec.class.getPackage().isAnnotationPresent(NullMarked.class));
    assertTrue(Iris.class.getPackage().isAnnotationPresent(NullMarked.class));
  }

  /** Checks erased parameter and return types; type arguments are not inspected. */
  @Test
  void signaturesNameOnlyPublicTypes() throws Exception {
    for (Class<?> type : publicClasses()) {
      List<Executable> members = new ArrayList<>(List.of(type.getDeclaredConstructors()));
      members.addAll(List.of(type.getDeclaredMethods()));
      for (Executable member : members) {
        if (Modifier.isPublic(member.getModifiers()) && !member.isSynthetic()) {
          List<Class<?>> named = new ArrayList<>(List.of(member.getParameterTypes()));
          if (member instanceof Method method) {
            named.add(method.getReturnType());
          }
          named.forEach(used -> assertPublicType(used, member));
        }
      }
    }
  }

  private static void assertPublicType(Class<?> used, Executable member) {
    Class<?> element = used.isArray() ? used.componentType() : used;
    assertTrue(
        element.isPrimitive()
            || element.getPackageName().startsWith("java.")
            || EXPORTED.contains(element.getPackageName()),
        member.toString());
  }

  @Test
  void valuesAndSchemasAreSealed() {
    assertTrue(Value.class.isSealed());
    assertTrue(Schema.class.isSealed());
    assertTrue(PathElement.class.isSealed());
    assertTrue(Selector.class.isSealed());
    assertTrue(InstanceKey.class.isSealed());
    assertEquals(10, Value.class.getPermittedSubclasses().length);
    assertEquals(10, Schema.class.getPermittedSubclasses().length);
  }

  @Test
  void anExceptionNamesItsCodeLocationAndPath() {
    var failure = assertThrows(IrisException.class, () -> Spec.parse("n: int\n").read("x\n", "in"));
    assertEquals(ErrorCode.E_INPUT_TOKEN, failure.code());
    assertEquals(1L, failure.line());
    assertEquals(1L, failure.column());
    assertTrue(failure.getMessage().startsWith("E-INPUT-TOKEN: "), failure.getMessage());
    assertTrue(failure.getMessage().endsWith(" at in:1:1 (n)"), failure.getMessage());
  }

  @Test
  void anExceptionFallsBackOnTheSpecSpan() {
    var failure = assertThrows(IrisException.class, () -> Spec.parse("n: int\nn: int\n", "s"));
    assertEquals(new Span("s", 7, 8, 2, 1), failure.span());
    assertTrue(failure.getMessage().endsWith(" at s:2:1"), failure.getMessage());
  }

  @Test
  void anExceptionWithoutASpanIsItsCodeAndMessage() {
    var error =
        new IrisError(ErrorCode.E_EVAL_COUNT, "too few", null, null, List.of(), null, List.of());
    var failure = new IrisException(error);
    assertEquals("E-EVAL-COUNT: too few", failure.getMessage());
    assertSame(error, failure.error());
    assertNull(failure.span());
    assertNull(failure.line());
    assertNull(failure.column());
  }

  @Test
  void anErrorWritesItsCanonicalDocument() {
    var witness =
        new IrisError.Witness(
            List.of(new PathElement.Name("x"), new PathElement.Index(2)),
            new Span(null, 0, 1, 1, 1));
    var error =
        new IrisError(
            ErrorCode.E_CHECK_FAILED,
            "say \"no\"\n",
            new Span("s", 3, 8, 1, 4),
            null,
            null,
            7L,
            List.of(witness));
    assertEquals(ErrorClass.CHECK, error.errorClass());
    assertEquals(
        "{\"iris\":\"1.0\",\"code\":\"E-CHECK-FAILED\",\"class\":\"check\","
            + "\"message\":\"say \\\"no\\\"\\n\",\"spec_span\":{\"origin\":\"s\",\"start\":3,"
            + "\"end\":8,\"line\":1,\"column\":4},\"input_span\":null,\"path\":null,"
            + "\"instance\":7,\"context\":[{\"path\":[\"x\",2],\"input_span\":{\"origin\":null,"
            + "\"start\":0,\"end\":1,\"line\":1,\"column\":1}}]}\n",
        error.toJson());
  }

  @Test
  void anErrorCopiesItsLists() {
    List<PathElement> path = new ArrayList<>(List.of(new PathElement.Name("x")));
    var error = new IrisError(ErrorCode.E_INPUT_TOKEN, "m", null, null, path, null, List.of());
    path.add(new PathElement.Index(0));
    assertEquals(List.of(new PathElement.Name("x")), error.path());
    List<PathElement> kept = requireNonNull(error.path());
    assertThrows(UnsupportedOperationException.class, () -> kept.add(new PathElement.Index(1)));
  }

  @Test
  void spansAndIndicesRejectImpossibleCoordinates() {
    assertThrows(IllegalArgumentException.class, () -> new Span(null, 2, 1, 1, 1));
    assertThrows(IllegalArgumentException.class, () -> new Span(null, -1, 1, 1, 1));
    assertThrows(IllegalArgumentException.class, () -> new Span(null, 0, 1, 0, 1));
    assertThrows(IllegalArgumentException.class, () -> new Span(null, 0, 1, 1, 0));
    assertThrows(IllegalArgumentException.class, () -> new PathElement.Index(-1));
  }

  @Test
  void aPathReadsAsInTheLanguage() {
    assertEquals(
        "jobs[0].steps[1].machine",
        PathElement.text(
            List.of(
                new PathElement.Name("jobs"),
                new PathElement.Index(0),
                new PathElement.Name("steps"),
                new PathElement.Index(1),
                new PathElement.Name("machine"))));
    assertEquals("", PathElement.text(List.of()));
  }

  @Test
  void anExceptionSurvivesSerialization() throws IOException, ClassNotFoundException {
    var failure =
        assertThrows(
            IrisException.class,
            () -> Spec.parse(OpeningJobShopTest.READER, "s").read("1\n2 0 4 0 3\n", "in"));
    var bytes = new ByteArrayOutputStream();
    try (var out = new ObjectOutputStream(bytes)) {
      out.writeObject(failure);
    }
    try (var in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
      IrisException copy = assertInstanceOf(IrisException.class, in.readObject());
      assertEquals(failure.error(), copy.error());
      assertEquals(failure.getMessage(), copy.getMessage());
    }
  }

  @Test
  void schemasWriteTheirCanonicalForm() {
    var schema =
        new Schema.RecordSchema(
            List.of(
                new Schema.FieldSchema("n", Schema.IntSchema.INSTANCE),
                new Schema.FieldSchema("xs", new Schema.ArraySchema(Schema.IntSchema.INSTANCE))));
    assertEquals("{\"record\":[[\"n\",\"int\"],[\"xs\",{\"array\":\"int\"}]]}", schema.toJson());
    assertEquals(Optional.of(Schema.IntSchema.INSTANCE), schema.field("n"));
    assertEquals(Optional.empty(), schema.field("m"));
    assertEquals(schema, Spec.parse("n: int\nxs: [n] int\n").schema());
    assertEquals("\"float\"", Schema.FloatSchema.INSTANCE.toJson());
    assertEquals(
        "{\"type\":\"int\",\"places\":0}", new Schema.IntSchema(OptionalInt.of(0)).toJson());
  }

  @Test
  void typedHandlesRefuseUntilTheyReadIrisOneZero() {
    Data data = Spec.parse("x: int\n").read("1");
    var refusal = assertThrows(UnsupportedOperationException.class, () -> data.get(Iris.int0("x")));
    assertTrue(String.valueOf(refusal.getMessage()).contains("v1-046"), refusal.getMessage());
  }
}
