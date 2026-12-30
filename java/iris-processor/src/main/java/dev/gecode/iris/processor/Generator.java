package dev.gecode.iris.processor;

import static dev.gecode.iris.processor.Layout.MEMBER_COLUMN;
import static dev.gecode.iris.processor.Layout.at;

import dev.gecode.iris.processor.Layout.Call;
import dev.gecode.iris.processor.Layout.Expression;
import dev.gecode.iris.processor.Layout.Select;
import dev.gecode.iris.processor.Layout.Text;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.SequencedSet;
import java.util.Set;
import java.util.TreeSet;
import java.util.regex.Pattern;

/**
 * Writes the classes that {@link IrisSpec} generates for one annotated type: the handles class and
 * the record, with those nested in it, laid out as google-java-format lays them out, through {@link
 * Layout}.
 *
 * <p>The classes name the types of {@code java.lang} by their qualified names, so that a class of
 * the same simple name in the annotated type's package cannot take their place. No handle is named
 * {@code java}, which would hide the package in the expressions that build the spec's text.
 *
 * @param packageName the package of the annotated type, empty for the unnamed package
 * @param handlesClass the simple name of the handles class
 * @param publicClasses whether the annotated type, and so the generated classes, are public
 * @param path the path of the reader spec as the annotation gives it, its origin in messages
 * @param annotated the qualified name of the annotated type
 * @param text the text of the reader spec
 * @param libraries the library declarations that the spec names
 * @param handles the handles of its fields
 * @param records the record and those nested in it, empty if the fields do not fit one
 */
record Generator(
    String packageName,
    String handlesClass,
    boolean publicClasses,
    String path,
    String annotated,
    String text,
    List<Declaration> libraries,
    List<Handle> handles,
    List<RecordType> records) {
  /**
   * The declaration of a library.
   *
   * @param path its path as the annotation gives it
   * @param text its text
   */
  record Declaration(String path, String text) {}

  /** The most literals in one call of {@code String.join}, which keeps a method's code small. */
  private static final int LITERALS_PER_METHOD = 1000;

  /** The classes that the type of a handle can name, by their simple names. */
  private static final Map<String, String> HANDLE_IMPORTS =
      Map.ofEntries(
          Map.entry("BigInteger", "java.math.BigInteger"),
          Map.entry("List", "java.util.List"),
          Map.entry("Nullable", "org.jspecify.annotations.Nullable"),
          Map.entry("Value", "dev.gecode.iris.Value"),
          field("BigIntField"),
          field("BigIntMatrixField"),
          field("BoolField"),
          field("DynField"),
          field("FloatField"),
          field("FloatMatrixField"),
          field("IntField"),
          field("IntMatrixField"),
          field("RecordField"),
          field("StringField"),
          field("Values"));

  private static final Pattern WORD = Pattern.compile("\\w+");

  /** The method that joins the literals of the spec's text. */
  private static final String JOIN = "java.lang.String.join";

  private static Map.Entry<String, String> field(String name) {
    return Map.entry(name, "dev.gecode.iris.build." + name);
  }

  /** {@return the source of the handles class} */
  String handlesSource() {
    List<List<String>> methods = new ArrayList<>();
    List<Expression> parse = new ArrayList<>();
    parse.add(textOf(text, methods));
    parse.add(new Text(Literals.quoted(path)));
    if (!libraries.isEmpty()) {
      List<Expression> parsed = new ArrayList<>();
      for (Declaration library : libraries) {
        parsed.add(
            new Call(
                "Library.parse",
                List.of(
                    textOf(library.text(), methods), new Text(Literals.quoted(library.path())))));
      }
      parse.add(new Call("List.of", parsed));
    }
    List<String> members = new ArrayList<>();
    members.addAll(
        Layout.javadoc(
            MEMBER_COLUMN,
            "The reader spec, parsed from the text that the file had at compile time."));
    members.addAll(
        Layout.field("public static final ", "Spec", "spec", new Call("Spec.parse", parse)));
    for (Handle handle : handles) {
      members.add("");
      members.addAll(
          Layout.javadoc(
              MEMBER_COLUMN, "The field {@code " + Literals.javadoc(handle.path()) + "}."));
      Expression made =
          new Call(
              handle.factory(), handle.arguments().stream().<Expression>map(Text::new).toList());
      members.addAll(
          Layout.field(
              "public static final ",
              handle.type(),
              handle.identifier(),
              handle.whole() ? new Call("optional", List.of(made)) : made));
    }
    if (!records.isEmpty()) {
      String recordClass = records.getFirst().name();
      members.add("");
      members.addAll(Layout.javadoc(MEMBER_COLUMN, "Reads data into {@link " + recordClass + "}."));
      members.addAll(
          Layout.field(
              "public static final ",
              "RecordReader<" + recordClass + ">",
              "reader",
              new Call(
                  "spec.reader",
                  List.of(new Select(recordClass, "class"), new Text("MethodHandles.lookup()")))));
    }
    members.add("");
    members.addAll(Layout.modified(MEMBER_COLUMN, "private ", handlesClass + "() {}"));
    for (int method = 0; method < methods.size(); method++) {
      members.add("");
      members.add(at(MEMBER_COLUMN, "private static java.lang.String text" + method + "() {"));
      members.addAll(
          Layout.expression("return ", joined(methods.get(method)), ";", 2 * MEMBER_COLUMN));
      members.add(at(MEMBER_COLUMN, "}"));
    }

    SequencedSet<String> types = new TreeSet<>(List.of("dev.gecode.iris.Spec"));
    if (!libraries.isEmpty()) {
      types.add("dev.gecode.iris.Library");
      types.add("java.util.List");
    }
    if (!records.isEmpty()) {
      types.add("dev.gecode.iris.RecordReader");
      types.add("java.lang.invoke.MethodHandles");
    }
    handles.forEach(handle -> addImports(handle.type(), HANDLE_IMPORTS, types));
    List<String> out = header();
    if (!handles.isEmpty()) {
      out.add("import static dev.gecode.iris.build.Iris.*;");
      out.add("");
    }
    types.forEach(name -> out.add("import " + name + ";"));
    out.add("");
    out.addAll(
        Layout.javadoc(
            0,
            "The reader spec {@code "
                + Literals.javadoc(path)
                + "} and a typed handle for each field that it reads, generated for {@link "
                + simpleName(annotated)
                + "}."));
    out.addAll(Layout.modified(0, visibility() + "final ", "class " + handlesClass + " {"));
    out.addAll(members);
    out.add("}");
    return lines(out);
  }

  /** {@return the source of the record, with the records nested in it} */
  String recordSource() {
    SequencedSet<String> types = new TreeSet<>();
    for (RecordType record : records) {
      for (RecordType.Component component : record.components()) {
        addImports(component.type(), RecordType.IMPORTS, types);
        if (component.annotation() != null) {
          types.add("dev.gecode.iris.FieldPath");
        }
      }
    }
    List<String> out = header();
    types.forEach(name -> out.add("import " + name + ";"));
    if (!types.isEmpty()) {
      out.add("");
    }
    out.addAll(
        Layout.javadoc(
            0,
            "What the reader spec {@code "
                + Literals.javadoc(path)
                + "} reads, as {@link "
                + handlesClass
                + "#reader} gives it."));
    out.add("@java.lang.SuppressWarnings(\"ArrayRecordComponent\")");
    RecordType root = records.getFirst();
    List<RecordType> nested = records.subList(1, records.size());
    out.addAll(Layout.recordHeader(0, visibility(), root, nested.isEmpty() ? ") {}" : ") {"));
    for (RecordType record : nested) {
      if (!record.equals(nested.getFirst())) {
        out.add("");
      }
      // A link, since Error Prone takes a word in {@code} that is close to the name of a component
      // for a misspelt one.
      String field = Names.handle(record.path().replace('.', '_'));
      out.addAll(
          Layout.javadoc(MEMBER_COLUMN, "A record of {@link " + handlesClass + "#" + field + "}."));
      out.addAll(Layout.recordHeader(MEMBER_COLUMN, visibility(), record, ") {}"));
    }
    if (!nested.isEmpty()) {
      out.add("}");
    }
    return lines(out);
  }

  /** Adds the classes of {@code imports} that {@code type} names to {@code types}. */
  private static void addImports(String type, Map<String, String> imports, Set<String> types) {
    WORD.matcher(type)
        .results()
        .map(word -> imports.get(word.group()))
        .filter(Objects::nonNull)
        .forEach(types::add);
  }

  /** {@return the comment that names the generator, and the package} */
  private List<String> header() {
    List<String> out =
        new ArrayList<>(
            Layout.lineComment(
                "// Generated by iris-processor for "
                    + annotated
                    + " from "
                    + Literals.quoted(path)
                    + "."));
    if (!packageName.isEmpty()) {
      out.add("package " + packageName + ";");
    }
    out.add("");
    return out;
  }

  private String visibility() {
    return publicClasses ? "public " : "";
  }

  /**
   * {@return an expression that makes {@code text}: its lines joined, or the results of methods
   * that join so many of them each, which this adds to {@code methods}}
   */
  private static Expression textOf(String text, List<List<String>> methods) {
    List<String> literals = Literals.lines(text);
    if (literals.size() <= LITERALS_PER_METHOD) {
      return joined(literals);
    }
    List<Expression> parts = new ArrayList<>();
    parts.add(new Text("\"\""));
    for (int from = 0; from < literals.size(); from += LITERALS_PER_METHOD) {
      parts.add(new Text("text" + methods.size() + "()"));
      methods.add(literals.subList(from, Math.min(from + LITERALS_PER_METHOD, literals.size())));
    }
    return new Call(JOIN, parts);
  }

  /** {@return {@code literals} as one expression: a literal alone, or joined} */
  private static Expression joined(List<String> literals) {
    if (literals.isEmpty()) {
      return new Text("\"\"");
    }
    if (literals.size() == 1) {
      return new Text(literals.getFirst());
    }
    List<Expression> arguments = new ArrayList<>();
    arguments.add(new Text("\"\""));
    literals.forEach(literal -> arguments.add(new Text(literal)));
    return new Call(JOIN, arguments);
  }

  /** {@return {@code lines}, each ended by a line break} */
  private static String lines(List<String> lines) {
    var out = new StringBuilder();
    lines.forEach(line -> out.append(line).append('\n'));
    return out.toString();
  }

  private static String simpleName(String qualified) {
    return qualified.substring(qualified.lastIndexOf('.') + 1);
  }
}
