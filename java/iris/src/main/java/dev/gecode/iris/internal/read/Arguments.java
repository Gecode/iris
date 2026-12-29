package dev.gecode.iris.internal.read;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.internal.prepare.Numbers;
import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Prepared;
import dev.gecode.iris.internal.syntax.BigIntegers;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.OptionalLong;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * The values of a reader spec's parameters, admitted before the input is opened: what the slots and
 * pools of a read start with.
 */
public final class Arguments {
  private final long[] slots;
  private final List<String> strings;
  private final List<BigInteger> bigs;

  Arguments(long[] slots, List<String> strings, List<BigInteger> bigs) {
    this.slots = slots;
    this.strings = strings;
    this.bigs = bigs;
  }

  /** Returns the slots of a read, with the parameters set. */
  long[] slots() {
    return slots.clone();
  }

  /** {@return the string literals and arguments, which the pool of a read starts with} */
  List<String> strings() {
    return strings;
  }

  /** {@return the big integer literals and arguments, which the pool of a read starts with} */
  List<BigInteger> bigs() {
    return bigs;
  }

  /** Returns what a read of {@code prepared} starts with before any parameter has its value. */
  static Arguments none(Prepared prepared) {
    return new Arguments(
        new long[prepared.counts().slots()], prepared.literals(), prepared.bigLiterals());
  }

  /** Returns why {@code values} gives an argument that {@code prepared} has no parameter for. */
  static @Nullable IrisError unknown(Prepared prepared, Map<String, String> values) {
    Set<String> known = new HashSet<>();
    prepared.parameters().forEach(parameter -> known.add(parameter.name()));
    for (String name : values.keySet()) {
      if (!known.contains(name)) {
        return new IrisError(
            ErrorCode.E_CALL_PARAMETER,
            "the reader spec has no parameter '" + name + "'",
            null,
            null,
            null,
            null,
            List.of());
      }
    }
    return null;
  }

  /** Returns the failure of the argument or default of {@code parameter}. */
  static IrisException refused(Prepared prepared, Prepared.Parameter parameter, String message) {
    return new IrisException(
        new IrisError(
            ErrorCode.E_CALL_PARAMETER,
            message,
            prepared.spec().span(parameter.region()),
            null,
            null,
            null,
            List.of()));
  }

  /**
   * Converts {@code text} as one complete token of {@code reader}, without its bounds.
   *
   * @return the value, or empty if {@code text} is no such token
   */
  static OptionalLong convert(Executor executor, Plan.Scalar reader, String text) {
    byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
    executor.work().charge(bytes.length);
    if (!executor.isToken(text)) {
      return OptionalLong.empty();
    }
    return switch (reader.kind()) {
      case INT -> {
        if (Numbers.isInteger(bytes, 0, bytes.length)) {
          try {
            yield OptionalLong.of(Long.parseLong(text));
          } catch (NumberFormatException e) {
            // It is no signed 64-bit integer.
          }
        }
        yield OptionalLong.empty();
      }
      case BIGINT -> {
        if (!Numbers.isInteger(bytes, 0, bytes.length)) {
          yield OptionalLong.empty();
        }
        executor.work().chargeConversion(bytes.length);
        yield OptionalLong.of(executor.intern(BigIntegers.parse(text)));
      }
      case FLOAT -> {
        double value =
            Numbers.isNumber(bytes, 0, bytes.length, /* exponent= */ true)
                ? Double.parseDouble(text)
                : Double.NaN;
        yield Double.isFinite(value)
            ? OptionalLong.of(Double.doubleToRawLongBits(value))
            : OptionalLong.empty();
      }
      case WORD, CHOICE -> OptionalLong.of(executor.intern(text));
      case DECIMAL, REST, RAW, INDEX ->
          throw new IllegalStateException("no reader of a parameter: " + reader.kind());
    };
  }
}
