package dev.gecode.iris;

import dev.gecode.iris.internal.access.Handles;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.SequencedMap;

/**
 * The values of a reader spec's parameters for a read, as names with text values, in the order they
 * were given.
 *
 * <p>The text is one complete token as the parameter's reader reads it from an input: {@code 0007}
 * is the int 7, and a text with a space is no word. A read refuses a value that does not fit, a
 * name that the reader spec does not declare and a missing value without a default, with {@link
 * ErrorCode#E_CALL_PARAMETER}. The order decides which unknown name it reports. A {@code Params} is
 * immutable.
 */
public final class Params {
  private static final Params NONE = new Params(new LinkedHashMap<>());

  private final SequencedMap<String, String> values;

  private Params(SequencedMap<String, String> values) {
    this.values = Collections.unmodifiableSequencedMap(values);
  }

  /** {@return no parameters} */
  public static Params of() {
    return NONE;
  }

  /**
   * Makes one parameter.
   *
   * @param name the name
   * @param value the text of the value
   * @return the parameter
   * @throws IllegalArgumentException if either has an unpaired surrogate, which is not text
   */
  public static Params of(String name, String value) {
    return NONE.with(name, value);
  }

  /**
   * Makes parameters from a map.
   *
   * @param values the names with their values, in the order of the parameters
   * @return the parameters
   * @throws IllegalArgumentException if a name or value has an unpaired surrogate, which is not
   *     text
   */
  public static Params of(Map<String, String> values) {
    var copy = new LinkedHashMap<String, String>();
    values.forEach((name, value) -> {
      Unicode.requireText(name);
      Unicode.requireText(value);
      copy.put(name, value);
    });
    return new Params(copy);
  }

  /**
   * Sets a parameter. A name already present keeps its position.
   *
   * @param name the name
   * @param value the text of the value
   * @return these parameters with the change, which leaves this object as it is
   * @throws IllegalArgumentException if either has an unpaired surrogate, which is not text
   */
  public Params with(String name, String value) {
    Unicode.requireText(name);
    Unicode.requireText(value);
    var copy = new LinkedHashMap<>(values);
    copy.put(name, value);
    return new Params(copy);
  }

  /**
   * Sets the parameter of a handle from a spec builder or a generated view.
   *
   * @param <T> the type of the value
   * @param parameter the handle
   * @param value the value
   * @return these parameters with the change, which leaves this object as it is
   * @throws IllegalArgumentException if a string has an unpaired surrogate, which is not text
   */
  public <T> Params with(Param<T> parameter, T value) {
    Handles.require(parameter);
    return with(parameter.name(), parameter.format(value));
  }

  /** {@return the parameters as an unmodifiable map, in the order they were given} */
  public SequencedMap<String, String> values() {
    return values;
  }
}
