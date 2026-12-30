package dev.gecode.iris.build;

import dev.gecode.iris.IrisException;
import dev.gecode.iris.Library;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.BuildException.Kind;
import dev.gecode.iris.build.Printer.Printed;
import dev.gecode.iris.internal.access.Access;
import java.util.List;

/**
 * The statements of a reader spec, from {@link Iris#builder}. {@link #source} prints them and
 * {@link #build} prepares them for reads.
 */
public final class Builder {
  /** The origin of the emitted text in errors. */
  static final String ORIGIN = "builder";

  private final State state;

  Builder(State state) {
    this.state = state;
  }

  /**
   * {@return the text of the reader spec, as {@code iris fmt} writes it with no line limit}
   *
   * @throws BuildException if a statement failed a check
   */
  public String source() {
    return printed().text();
  }

  /**
   * Builds the reader spec.
   *
   * @return the prepared reader spec, whose errors name the call of their statement
   * @throws BuildException if a check fails or the language rejects the reader spec
   */
  @CanIgnoreReturnValue
  public Spec build() {
    return build(List.of());
  }

  /**
   * Builds the reader spec with libraries.
   *
   * @param libraries the libraries whose constants it can use
   * @return the prepared reader spec, whose errors name the call of their statement
   * @throws BuildException if a check fails or the language rejects the reader spec
   * @throws IrisException if a library cannot be registered
   */
  @CanIgnoreReturnValue
  public Spec build(List<Library> libraries) {
    Printed printed = printed();
    Spec spec;
    try {
      spec = Access.parse(printed.text(), ORIGIN, libraries, printed.sites());
    } catch (IrisException failure) {
      int line = Math.toIntExact(BuildException.line(failure));
      if (line == 0) {
        throw failure;
      }
      throw BuildException.language(failure, printed.text(), printed.sites().at(line));
    }
    for (State.Defined defined : state.defined) {
      Fit.Misfit misfit = Fit.check(defined.handle(), spec.schema(), defined.arms());
      if (misfit != null) {
        Kind kind = misfit.presence() ? Kind.PRESENCE : Kind.HANDLE;
        throw BuildException.result(kind, misfit.reason(), defined.site(), printed.text());
      }
    }
    return spec;
  }

  Printed printed() {
    if (state.failure != null) {
      throw state.failure;
    }
    return Printer.print(state);
  }
}
