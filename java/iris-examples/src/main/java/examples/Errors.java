package examples;

import dev.gecode.iris.ErrorClass;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.ReadOptions;
import dev.gecode.iris.ResourceStopException;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Objects;

public final class Errors {
  public static void main(String[] args) throws IOException {
    Spec cnf = load("formats/dimacs-cnf/dimacs-cnf.iris");
    String path = "formats/dimacs-cnf/cases/literal-out-of-range/input.txt";
    try {
      var _ = cnf.read(Files.readAllBytes(Path.of(path)), path);
    } catch (IrisException e) {
      System.out.println(e.code().text());
      System.out.println(e.code() == ErrorCode.E_INPUT_BOUNDS);
      System.out.println(e.line() + " " + e.column());
      describe(e.error());
      System.out.println(e.getMessage());
    }

    Spec jobshop = load("formats/jobshop/jobshop.iris");
    Path duplicate = Path.of("formats/jobshop/cases/duplicate-machine/input.txt");
    try {
      var _ = jobshop.read(duplicate, Selector.key("handmade-invalid"));
    } catch (IrisException e) {
      describe(e.error());
    }

    // A resource limit stops a read without a result. It is not an error of the input.
    try {
      var _ = jobshop.read(duplicate, ReadOptions.of().withMaxWork(1));
    } catch (ResourceStopException e) {
      System.out.println(e.getMessage());
    }
  }

  private static Spec load(String path) throws IOException {
    return Spec.parse(Files.readAllBytes(Path.of(path)), path);
  }

  private static void describe(IrisError error) {
    String kind =
        error.errorClass() == ErrorClass.CHECK ? "a check failed" : "the input does not match";
    String path = PathElement.text(Objects.requireNonNull(error.path()));
    System.out.println(kind + " at " + path + ": " + error.message());
  }
}
