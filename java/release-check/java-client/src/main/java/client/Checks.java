package client;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/** What the parts of the client share: the files of specs/ and the checks. */
final class Checks {
  private final Path specs;

  Checks(Path specs) {
    this.specs = specs;
  }

  Path path(String name) {
    return specs.resolve(name);
  }

  String text(String name) {
    try {
      return Files.readString(path(name));
    } catch (IOException failure) {
      throw new UncheckedIOException(failure);
    }
  }

  /** Requires {@code actual} to equal {@code expected}, arrays by their elements. */
  static void equal(@Nullable Object expected, @Nullable Object actual, String what) {
    if (!Objects.deepEquals(expected, actual)) {
      throw new AssertionError(what + ": " + actual + ", not " + expected);
    }
  }

  static void require(boolean condition, String what) {
    if (!condition) {
      throw new AssertionError(what);
    }
  }

  /** Returns the exception of type {@code type} that {@code call} throws. */
  static <X extends RuntimeException> X thrown(Class<X> type, Runnable call) {
    try {
      call.run();
    } catch (RuntimeException exception) {
      if (type.isInstance(exception)) {
        return type.cast(exception);
      }
      throw exception;
    }
    throw new AssertionError("no " + type.getSimpleName());
  }

  /** Returns the language error that {@code call} throws, which must have {@code code}. */
  static IrisException error(ErrorCode code, Runnable call) {
    IrisException error = thrown(IrisException.class, call);
    if (error.code() != code) {
      throw new AssertionError("not " + code, error);
    }
    return error;
  }
}
