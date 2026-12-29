package dev.gecode.iris.processor;

import static java.nio.charset.StandardCharsets.UTF_8;

import com.sun.source.util.TreePath;
import com.sun.source.util.Trees;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Library;
import dev.gecode.iris.ResourceStopException;
import dev.gecode.iris.Schema;
import dev.gecode.iris.Spec;
import java.io.IOException;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.InvalidPathException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import javax.annotation.processing.AbstractProcessor;
import javax.annotation.processing.Messager;
import javax.annotation.processing.RoundEnvironment;
import javax.lang.model.SourceVersion;
import javax.lang.model.element.AnnotationMirror;
import javax.lang.model.element.AnnotationValue;
import javax.lang.model.element.Element;
import javax.lang.model.element.Modifier;
import javax.lang.model.element.NestingKind;
import javax.lang.model.element.PackageElement;
import javax.lang.model.element.TypeElement;
import javax.tools.Diagnostic.Kind;
import org.jspecify.annotations.Nullable;

/**
 * Generates the handles class and the record of each type annotated {@link IrisSpec}, as the
 * annotation's documentation describes.
 *
 * <p>A missing or unreadable file, a reader spec or library declaration that is invalid, two fields
 * whose handles would have one name, a nested type, and a generated class that exists already are
 * errors, reported at the path in the annotation or at the annotated type. A spec whose fields
 * would take more than 254 parameter slots, the most that a record's canonical constructor can
 * take, gets no record and no reader, with a note; its handles class is generated all the same. The
 * generated classes are laid out as google-java-format lays them out.
 */
public final class IrisSpecProcessor extends AbstractProcessor {
  /** The processor option that names the directory that relative paths resolve against. */
  public static final String ROOT_OPTION = "iris.root";

  private static final String ANNOTATION = IrisSpec.class.getCanonicalName();

  /** Creates the processor, which the compiler does through the service loader. */
  public IrisSpecProcessor() {}

  @Override
  public Set<String> getSupportedAnnotationTypes() {
    return Set.of(ANNOTATION);
  }

  @Override
  public Set<String> getSupportedOptions() {
    return Set.of(ROOT_OPTION);
  }

  @Override
  public SourceVersion getSupportedSourceVersion() {
    return SourceVersion.latestSupported();
  }

  @Override
  public boolean process(Set<? extends TypeElement> annotations, RoundEnvironment round) {
    for (Element element : round.getElementsAnnotatedWith(IrisSpec.class)) {
      if (element instanceof TypeElement type) {
        generate(type);
      }
    }
    // Claiming the annotation would hide it from other processors.
    return false;
  }

  /** An error to report at a member of the annotation. */
  private static final class Refusal extends Exception {
    private static final long serialVersionUID = 1;

    Refusal(String message) {
      super(message);
    }
  }

  /** Generates the classes of {@code type}, or reports why it cannot. */
  private void generate(TypeElement type) {
    Messager messager = processingEnv.getMessager();
    AnnotationMirror mirror = mirror(type);
    if (type.getNestingKind() != NestingKind.TOP_LEVEL) {
      messager.printMessage(Kind.ERROR, "@IrisSpec applies only to a top-level type", type, mirror);
      return;
    }
    IrisSpec annotation = type.getAnnotation(IrisSpec.class);
    List<Generator.Declaration> declarations = new ArrayList<>();
    List<Library> libraries = new ArrayList<>();
    try {
      for (String path : annotation.libraries()) {
        byte[] declaration = read(type, path, "library declaration");
        try {
          libraries.add(Library.parse(declaration, path));
        } catch (IrisException e) {
          throw new Refusal("the library declaration is invalid: " + e.getMessage());
        }
        declarations.add(new Generator.Declaration(path, new String(declaration, UTF_8)));
      }
    } catch (Refusal e) {
      messager.printMessage(Kind.ERROR, e.getMessage(), type, mirror, value(mirror, "libraries"));
      return;
    }
    AnnotationValue value = value(mirror, "value");
    String path = annotation.value();
    String text;
    Schema.RecordSchema schema;
    List<Handle> handles;
    try {
      byte[] source = read(type, path, "reader spec");
      text = new String(source, UTF_8);
      schema = Spec.parse(source, path, libraries).schema();
      handles = Handle.of(schema);
    } catch (IrisException e) {
      messager.printMessage(
          Kind.ERROR, "the reader spec is invalid: " + e.getMessage(), type, mirror, value);
      return;
    } catch (ResourceStopException e) {
      messager.printMessage(
          Kind.ERROR, "cannot prepare the reader spec: " + e.getMessage(), type, mirror, value);
      return;
    } catch (Refusal | NameClashException e) {
      messager.printMessage(Kind.ERROR, e.getMessage(), type, mirror, value);
      return;
    }
    String name = type.getSimpleName().toString();
    List<RecordType> records = RecordType.of(name + "Data", schema);
    if (records.isEmpty()) {
      messager.printMessage(
          Kind.NOTE,
          "the fields of '"
              + path
              + "' take more than "
              + RecordType.MOST_SLOTS
              + " parameter slots, so "
              + name
              + "Data and the reader are not generated",
          type,
          mirror,
          value);
    }
    String packageName = packageName(type);
    var generator =
        new Generator(
            packageName,
            name + "Handles",
            type.getModifiers().contains(Modifier.PUBLIC),
            path,
            type.getQualifiedName().toString(),
            text,
            declarations,
            handles,
            records);
    write(type, mirror, packageName, generator.handlesClass(), generator.handlesSource());
    if (!records.isEmpty()) {
      write(type, mirror, packageName, records.getFirst().name(), generator.recordSource());
    }
  }

  /** Returns the bytes of the file at {@code path}, which holds {@code what}. */
  private byte[] read(TypeElement type, String path, String what) throws Refusal {
    Path file;
    try {
      file = resolve(type, path);
    } catch (InvalidPathException e) {
      throw new Refusal("'" + path + "' is not a path: " + e.getReason());
    }
    if (file == null) {
      throw new Refusal(
          "cannot resolve the relative path '"
              + path
              + "': the source file of "
              + type.getSimpleName()
              + " is unknown; set the processor option -A"
              + ROOT_OPTION
              + "=DIR");
    }
    try {
      return Files.readAllBytes(file);
    } catch (IOException e) {
      throw new Refusal("cannot read the " + what + " '" + path + "' at " + file + ": " + e);
    }
  }

  /**
   * Returns the file at {@code path}: as it is if absolute, else against the {@code iris.root}
   * option or the directory of {@code type}'s source file, or null if neither is known.
   */
  private @Nullable Path resolve(TypeElement type, String path) {
    Path given = Path.of(path);
    if (given.isAbsolute()) {
      return given;
    }
    String root = processingEnv.getOptions().get(ROOT_OPTION);
    if (root != null) {
      return Path.of(root).resolve(given);
    }
    Path directory = sourceDirectory(type);
    return directory == null ? null : directory.resolve(given);
  }

  /** Returns the directory of {@code type}'s source file, or null if the compiler cannot tell. */
  private @Nullable Path sourceDirectory(TypeElement type) {
    try {
      TreePath tree = Trees.instance(processingEnv).getPath(type);
      if (tree == null) {
        return null;
      }
      Path source = Path.of(tree.getCompilationUnit().getSourceFile().toUri());
      return source.getParent();
    } catch (IllegalArgumentException | UnsupportedOperationException e) {
      // Another compiler than javac, or a source that is not a file.
      return null;
    }
  }

  private void write(
      TypeElement type, AnnotationMirror mirror, String packageName, String name, String source) {
    String qualified = packageName.isEmpty() ? name : packageName + "." + name;
    try (Writer writer = processingEnv.getFiler().createSourceFile(qualified, type).openWriter()) {
      writer.write(source);
    } catch (IOException e) {
      processingEnv
          .getMessager()
          .printMessage(Kind.ERROR, "cannot generate " + qualified + ": " + e, type, mirror);
    }
  }

  private String packageName(TypeElement type) {
    PackageElement element = processingEnv.getElementUtils().getPackageOf(type);
    return element.isUnnamed() ? "" : element.getQualifiedName().toString();
  }

  /** Returns the annotation on {@code type}, for messages at its position. */
  private static AnnotationMirror mirror(TypeElement type) {
    return type.getAnnotationMirrors().stream()
        .filter(m -> m.getAnnotationType().toString().equals(ANNOTATION))
        .findFirst()
        .orElseThrow();
  }

  /** Returns the member {@code name} of {@code mirror}, for messages at its position. */
  private static AnnotationValue value(AnnotationMirror mirror, String name) {
    return mirror.getElementValues().entrySet().stream()
        .filter(e -> e.getKey().getSimpleName().contentEquals(name))
        .map(Map.Entry::getValue)
        .findFirst()
        .orElseThrow();
  }
}
