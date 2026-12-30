package dev.gecode.iris.roundtrip;

import dev.gecode.iris.RecordReader;
import dev.gecode.iris.build.Builder;
import java.io.IOException;
import java.lang.reflect.Method;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * Runs the builder programs of the Java round trip, which {@code
 * rust/gecode-iris/tests/builder_round_trip_java.rs} generates: {@code Main PROGRAMS CASES OUT}.
 *
 * <p>Each program is a class {@code rt.NAME.SpecBuilder} under PROGRAMS with a method {@code
 * specBuilder()}. The handles of the program that are not private must be those of {@code
 * rt.NAME.View}, the view of the reader spec, and those of {@code rt.NAME.ProcessedHandles}, which
 * iris-processor writes for it. {@link Runner} does the rest.
 */
public final class Main {
  private Main() {}

  /**
   * Runs every program.
   *
   * @param args the directories of the programs, of their cases and for the results
   * @throws IOException if a directory cannot be read or a result written
   */
  public static void main(String[] args) throws IOException {
    Runner.run(Main::load, args);
  }

  private static Runner.Program load(String name) throws ReflectiveOperationException {
    Method method = Class.forName("rt." + name + ".SpecBuilder").getDeclaredMethod("specBuilder");
    method.setAccessible(true);
    Class<?> view = Class.forName("rt." + name + ".View");
    Class<?> processed = Class.forName("rt." + name + ".ProcessedHandles");
    return new Runner.Program(
        (Builder) method.invoke(null),
        Handles.of(method.getDeclaringClass()),
        Map.of("View", Handles.of(view), "ProcessedHandles", Handles.of(processed)),
        reader(processed));
  }

  /** The record reader of the processor's class, which a spec of too many fields lacks. */
  private static @Nullable RecordReader<?> reader(Class<?> processed)
      throws IllegalAccessException {
    try {
      var field = processed.getDeclaredField("reader");
      field.setAccessible(true);
      return field.get(null) instanceof RecordReader<?> reader ? reader : null;
    } catch (NoSuchFieldException _) {
      return null;
    }
  }
}
