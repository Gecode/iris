package client;

import static client.Checks.equal;
import static client.Checks.require;

import client.views.Jobshop;
import client.views.Qaplib;
import client.views.Wcnf;
import dev.gecode.iris.Field;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import dev.gecode.iris.build.BigIntField;
import dev.gecode.iris.build.BoolField;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.IntMatrixField;
import dev.gecode.iris.build.RecordField;
import dev.gecode.iris.build.StringField;
import java.io.File;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.lang.module.ModuleDescriptor;
import java.lang.module.ModuleFinder;
import java.lang.reflect.AnnotatedArrayType;
import java.lang.reflect.AnnotatedParameterizedType;
import java.lang.reflect.AnnotatedType;
import java.lang.reflect.Modifier;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.RecordComponent;
import java.lang.reflect.Type;
import java.math.BigInteger;
import java.net.URISyntaxException;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import java.util.jar.JarFile;
import java.util.stream.Collectors;
import org.jspecify.annotations.Nullable;

/** The names, nesting, types and presence that programs write, all listed by hand. */
final class Contract {
  private static final String STABLE = "dev.gecode.iris";

  /** The public types of the package that reads data. */
  private static final Set<String> TYPES =
      Set.of(
          "Catalog",
          "CatalogEntry",
          "Data",
          "ErrorClass",
          "ErrorCode",
          "Field",
          "FieldPath",
          "InstanceKey",
          "InstanceKey.IntKey",
          "InstanceKey.StringKey",
          "Instances",
          "IrisError",
          "IrisError.Witness",
          "IrisException",
          "Library",
          "NarrowingException",
          "Param",
          "Params",
          "PathElement",
          "PathElement.Index",
          "PathElement.Name",
          "ReadOptions",
          "RecordReader",
          "ResourceStopException",
          "Schema",
          "Schema.ArmSchema",
          "Schema.ArraySchema",
          "Schema.BigIntSchema",
          "Schema.BoolSchema",
          "Schema.FieldSchema",
          "Schema.FloatSchema",
          "Schema.IntSchema",
          "Schema.MatrixSchema",
          "Schema.OptionalSchema",
          "Schema.RecordSchema",
          "Schema.StringSchema",
          "Schema.VariantSchema",
          "Selector",
          "Selector.Index",
          "Selector.Key",
          "Span",
          "Spec",
          "Value",
          "Value.AbsentValue",
          "Value.ArrayValue",
          "Value.BigIntValue",
          "Value.BoolValue",
          "Value.FloatValue",
          "Value.IntValue",
          "Value.MatrixValue",
          "Value.RecordValue",
          "Value.StringValue",
          "Value.VariantValue");

  /** A handle of a generated class: its name in Java, its path in the data, and its type. */
  private record Handle(String name, String path, String type) {}

  private static final List<Handle> JOB_SHOP =
      List.of(
          new Handle("n", "n", "IntField<Long>"),
          new Handle("jobs", "jobs", "RecordField<List<Value.RecordValue>>"),
          new Handle("jobsM", "jobs.m", "IntField<long[]>"),
          new Handle("jobsSteps", "jobs.steps", "RecordField<List<List<Value.RecordValue>>>"),
          new Handle("jobsStepsMachine", "jobs.steps.machine", "IntField<List<long[]>>"),
          new Handle("jobsStepsDuration", "jobs.steps.duration", "IntField<List<long[]>>"));

  private static final List<Handle> SUITE =
      List.of(
          new Handle("count", "count", "IntField<Long>"),
          new Handle("name", "name", "StringField<String>"),
          new Handle("n", "n", "IntField<Long>"),
          new Handle("jobs", "jobs", "RecordField<List<Value.RecordValue>>"),
          new Handle("jobsM", "jobs.m", "IntField<long[]>"),
          new Handle("jobsSteps", "jobs.steps", "RecordField<List<List<Value.RecordValue>>>"),
          new Handle("jobsStepsMachine", "jobs.steps.machine", "IntField<List<long[]>>"),
          new Handle("jobsStepsDuration", "jobs.steps.duration", "IntField<List<long[]>>"));

  private static final List<Handle> QAPLIB =
      List.of(
          new Handle("n", "n", "IntField<Long>"),
          new Handle("a", "a", "IntMatrixField<Value.MatrixValue>"),
          new Handle("b", "b", "IntMatrixField<Value.MatrixValue>"));

  private static final List<Handle> WCNF =
      List.of(
          new Handle("formula", "formula", "RecordField<Value.VariantValue>"),
          new Handle("formulaVars", "formula.vars", "IntField<@Nullable Long>"),
          new Handle("formulaN", "formula.n", "IntField<@Nullable Long>"),
          new Handle("formulaTop", "formula.top", "BigIntField<@Nullable BigInteger>"),
          new Handle("formulaClauses", "formula.clauses", "RecordField<List<Value.RecordValue>>"),
          new Handle(
              "formulaClausesWeight",
              "formula.clauses.weight",
              "BigIntField<@Nullable List<@Nullable BigInteger>>"),
          new Handle(
              "formulaClausesLiterals", "formula.clauses.literals", "IntField<List<long[]>>"),
          new Handle(
              "formulaClausesHard",
              "formula.clauses.hard",
              "BoolField<@Nullable List<@Nullable Boolean>>"),
          new Handle(
              "formulaClausesCost",
              "formula.clauses.cost",
              "RecordField<@Nullable List<@Nullable Value.VariantValue>>"),
          new Handle(
              "formulaClausesCostWeight",
              "formula.clauses.cost.weight",
              "BigIntField<@Nullable List<@Nullable BigInteger>>"));

  /** The declarations that a program writes for some handles, which javac and NullAway check. */
  private static final IntField<Long> SIZE = Jobshop.n;

  private static final IntField<List<long[]>> MACHINES = ShopHandles.jobsStepsMachine;
  private static final RecordField<List<List<Value.RecordValue>>> STEPS = Jobshop.jobsSteps;
  private static final StringField<String> NAME = SuiteHandles.name;
  private static final IntMatrixField<Value.MatrixValue> FLOWS = Qaplib.a;
  private static final IntField<@Nullable Long> VARIABLES = Wcnf.formulaVars;
  private static final BigIntField<@Nullable BigInteger> TOP = MaxSatHandles.formulaTop;
  private static final BoolField<@Nullable List<@Nullable Boolean>> HARD = Wcnf.formulaClausesHard;

  private Contract() {}

  static void check() {
    exports();
    handles(client.views.Jobshop.class, JOB_SHOP, "");
    handles(client.views.Suite.class, SUITE, "");
    handles(client.views.Qaplib.class, QAPLIB, "");
    handles(client.views.Wcnf.class, WCNF, "");
    handles(ShopHandles.class, JOB_SHOP, "RecordReader<ShopData>");
    handles(SuiteHandles.class, SUITE, "RecordReader<SuiteData>");
    handles(AssignmentHandles.class, QAPLIB, "RecordReader<AssignmentData>");
    handles(MaxSatHandles.class, WCNF, "RecordReader<MaxSatData>");

    components(ShopData.class, "long n", "List<ShopData.Jobs> jobs");
    components(ShopData.Jobs.class, "long m", "List<ShopData.JobsSteps> steps");
    components(ShopData.JobsSteps.class, "long machine", "long duration");
    components(SuiteData.class, "long count", "String name", "long n", "List<SuiteData.Jobs> jobs");
    components(SuiteData.Jobs.class, "long m", "List<SuiteData.JobsSteps> steps");
    components(SuiteData.JobsSteps.class, "long machine", "long duration");
    components(AssignmentData.class, "long n", "Value.MatrixValue a", "Value.MatrixValue b");
    components(MaxSatData.class, "Value.VariantValue formula");

    // The generated classes are public where the annotated type is.
    visible(true, ShopHandles.class, ShopData.class, SuiteHandles.class, SuiteData.class);
    visible(
        false,
        AssignmentHandles.class,
        AssignmentData.class,
        MaxSatHandles.class,
        MaxSatData.class);

    List<Field<?>> declared = List.of(SIZE, MACHINES, STEPS, NAME, FLOWS, VARIABLES, TOP, HARD);
    equal(
        "n, jobs.steps.machine, jobs.steps, name, a, formula.vars, formula.top,"
            + " formula.clauses.hard",
        declared.stream().map(Field::path).collect(Collectors.joining(", ")),
        "the paths of the declared handles");
  }

  /** Checks what the published jar exports: two packages, and the public types of the first. */
  private static void exports() {
    Path jar = jar();
    ModuleDescriptor module = ModuleFinder.of(jar).find(STABLE).orElseThrow().descriptor();
    require(!module.isAutomatic() && !module.isOpen(), "a named module that opens nothing");
    equal(
        Set.of("dev.gecode.iris", "dev.gecode.iris.build"),
        module.exports().stream()
            .map(exports -> exports.isQualified() ? exports.toString() : exports.source())
            .collect(Collectors.toSet()),
        "the exported packages");
    equal(new TreeSet<>(TYPES), publicTypes(jar), "the public types of " + STABLE);
    require(
        Field.class.getPackageName().equals(STABLE) && Modifier.isAbstract(modifiers(Field.class)),
        "the type of every handle");
    for (Class<?> handle :
        List.of(
            BigIntField.class,
            BoolField.class,
            IntField.class,
            IntMatrixField.class,
            RecordField.class,
            StringField.class)) {
      require(
          Field.class.isAssignableFrom(handle)
              && Modifier.isFinal(modifiers(handle))
              && handle.getConstructors().length == 0,
          "a handle class that views name, " + handle.getName());
    }
  }

  private static int modifiers(Class<?> type) {
    return type.getModifiers();
  }

  private static Path jar() {
    try {
      return Path.of(Spec.class.getProtectionDomain().getCodeSource().getLocation().toURI());
    } catch (URISyntaxException failure) {
      throw new AssertionError(failure);
    }
  }

  private static Set<String> publicTypes(Path jar) {
    String directory = STABLE.replace('.', '/') + "/";
    try (var file = new JarFile(new File(jar.toUri()))) {
      return file.stream()
          .map(entry -> entry.getName())
          .filter(name -> name.startsWith(directory) && name.endsWith(".class"))
          .filter(name -> name.indexOf('/', directory.length()) < 0)
          .filter(name -> !name.endsWith("package-info.class"))
          .map(name -> type(name.substring(0, name.length() - ".class".length())))
          .filter(Contract::isVisible)
          .map(Contract::simple)
          .collect(Collectors.toCollection(TreeSet::new));
    } catch (IOException failure) {
      throw new UncheckedIOException(failure);
    }
  }

  private static Class<?> type(String binary) {
    try {
      return Class.forName(binary.replace('/', '.'), false, Spec.class.getClassLoader());
    } catch (ClassNotFoundException failure) {
      throw new AssertionError(failure);
    }
  }

  /** Whether a program can name {@code type}: it and the types around it are public. */
  private static boolean isVisible(Class<?> type) {
    Class<?> outer = type.getEnclosingClass();
    return Modifier.isPublic(type.getModifiers())
        && !type.isAnonymousClass()
        && (outer == null || isVisible(outer));
  }

  /**
   * Checks that {@code generated} has {@code handles} and no other public field, but the spec and
   * the reader if {@code reader} names its type.
   */
  private static void handles(Class<?> generated, List<Handle> handles, String reader) {
    Set<String> expected =
        handles.stream()
            .map(handle -> handle.type() + " " + handle.name() + " = " + handle.path())
            .collect(Collectors.toCollection(TreeSet::new));
    if (!reader.isEmpty()) {
      expected.add("Spec spec");
      expected.add(reader + " reader");
    }
    Set<String> actual =
        Arrays.stream(generated.getFields())
            .map(field -> {
              int modifiers = field.getModifiers();
              require(
                  Modifier.isStatic(modifiers) && Modifier.isFinal(modifiers),
                  field + " is static and final");
              String name = text(field.getAnnotatedType()) + " " + field.getName();
              return value(field) instanceof Field<?> handle ? name + " = " + handle.path() : name;
            })
            .collect(Collectors.toCollection(TreeSet::new));
    equal(expected, actual, "the handles of " + generated.getName());
    require(generated.getConstructors().length == 0, generated + " has no constructor");
  }

  private static void visible(boolean expected, Class<?>... types) {
    for (Class<?> type : types) {
      equal(expected, isVisible(type), type + " is public");
    }
  }

  private static Object value(java.lang.reflect.Field field) {
    try {
      return field.get(null);
    } catch (IllegalAccessException failure) {
      throw new AssertionError(failure);
    }
  }

  private static void components(Class<? extends Record> type, String... components) {
    equal(
        List.of(components),
        Arrays.stream(type.getRecordComponents()).map(Contract::component).toList(),
        "the components of " + type.getName());
  }

  private static String component(RecordComponent component) {
    return text(component.getAnnotatedType()) + " " + component.getName();
  }

  /** Writes a type as a program does, with {@code @Nullable} where it stands. */
  private static String text(AnnotatedType type) {
    String nullable = type.isAnnotationPresent(Nullable.class) ? "@Nullable " : "";
    return switch (type) {
      case AnnotatedParameterizedType generic ->
          nullable
              + simple(((ParameterizedType) generic.getType()).getRawType())
              + Arrays.stream(generic.getAnnotatedActualTypeArguments())
                  .map(Contract::text)
                  .collect(Collectors.joining(", ", "<", ">"));
      case AnnotatedArrayType array -> text(array.getAnnotatedGenericComponentType()) + "[]";
      default -> nullable + simple(type.getType());
    };
  }

  private static String simple(Type type) {
    Class<?> named = (Class<?>) type;
    Class<?> outer = named.getEnclosingClass();
    return (outer == null ? "" : simple(outer) + ".") + named.getSimpleName();
  }
}
