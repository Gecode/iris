package client;

import java.nio.file.Path;

/**
 * An independent client of the published Java artifacts.
 *
 * <p>It is written by hand, and spells out what a program relies on: the public types of the
 * module, and the name, the path, the type and the presence of every handle and record component
 * that {@code iris gen --lang java} and {@code @IrisSpec} generate for the reader specs in {@code
 * specs/}. It reads fixed inputs through the handles, the records and untyped access alike.
 *
 * <p>A change that breaks this client breaks programs. Until publication, update it with each
 * intentional change of the API or of the generated interfaces.
 */
public final class Main {
  private Main() {}

  /**
   * Runs every check.
   *
   * @param args the directory of the reader specs and their inputs
   */
  public static void main(String[] args) {
    var checks = new Checks(Path.of(args[0]));
    Contract.check();
    new JobShops(checks).check();
    new Suites(checks).check();
    new Formats(checks).check();
    String place = Main.class.getModule().isNamed() ? "module path" : "class path";
    System.out.println("Java client on the " + place + ": every check passed");
  }
}
