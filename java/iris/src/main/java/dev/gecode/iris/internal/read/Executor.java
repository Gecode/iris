package dev.gecode.iris.internal.read;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Span;
import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Prepared;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Region;
import dev.gecode.iris.internal.syntax.Text;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * Runs a prepared plan over one input, filling fresh columns.
 *
 * <p>Statements run in order. A counted array evaluates its count once, before its first element.
 * Checks run where they stand, after the fields before them. After the root block only separators,
 * line breaks and nothing else may remain.
 */
public final class Executor {
  private final Prepared prepared;
  private final Input input;
  private final Column[] values;
  private final Column[] offsets;

  /** The input span of each value of a column that a check can select as its witness. */
  private final @Nullable Column[] spans;

  /** The row of the record each block depth is reading. */
  private final int[] rows;

  /** The length of the result path where each block depth's record starts. */
  private final int[] pathLengths;

  private final PathStack path = new PathStack();

  private Executor(Prepared prepared, Text input) {
    this.prepared = prepared;
    this.input = new Input(input);
    this.values = new Column[prepared.valueColumns()];
    this.spans = new Column[prepared.valueColumns()];
    for (int k = 0; k < values.length; k++) {
      values[k] = new Column();
      spans[k] = prepared.spannedColumns().contains(k) ? new Column() : null;
    }
    this.offsets = new Column[prepared.offsetColumns()];
    for (int k = 0; k < offsets.length; k++) {
      offsets[k] = new Column();
      offsets[k].add(0);
    }
    this.rows = new int[prepared.depths()];
    this.pathLengths = new int[prepared.depths()];
  }

  /**
   * Reads {@code input} with {@code prepared}.
   *
   * @return the columns of the result
   * @throws IrisException for the first input, evaluation or check error
   */
  public static Storage run(Prepared prepared, Text input) {
    Executor executor = new Executor(prepared, input);
    executor.block(prepared.plan(), 0);
    executor.finish();
    return new Storage(executor.values, executor.offsets);
  }

  private void block(Plan.Block block, int row) {
    rows[block.depth()] = row;
    pathLengths[block.depth()] = path.size();
    for (Plan.Action action : block.actions()) {
      LargeStack.stopIfInterrupted();
      switch (action) {
        case Plan.ReadField(String name, Plan.Reader reader) -> {
          path.push(name);
          read(reader, row);
          path.pop();
        }
        case Plan.Check check -> check(check);
      }
    }
  }

  private void read(Plan.Reader reader, int row) {
    switch (reader) {
      case Plan.Scalar scalar -> scalar(scalar);
      case Plan.Block block -> block(block, row);
      case Plan.Line line -> line(line, row);
      case Plan.Counted counted -> counted(counted, row);
    }
  }

  private void scalar(Plan.Scalar scalar) {
    long low = scalar.low() == null ? Long.MIN_VALUE : value(scalar.low());
    Plan.Operand highOperand = scalar.high();
    boolean bounded = highOperand != null;
    long high = highOperand == null ? Long.MAX_VALUE : value(highOperand);
    int start = input.nextToken();
    if (start < 0) {
      throw inputError(
          ErrorCode.E_INPUT_MISSING,
          "expected an int",
          scalar.region(),
          input.limit(),
          input.limit());
    }
    int end = input.tokenEnd(start);
    byte[] bytes = input.text().bytes();
    int digits = bytes[start] == '+' || bytes[start] == '-' ? start + 1 : start;
    if (digits == end) {
      throw badToken(scalar, start, end);
    }
    for (int k = digits; k < end; k++) {
      if (bytes[k] < '0' || bytes[k] > '9') {
        throw badToken(scalar, start, end);
      }
    }
    long parsed;
    try {
      String text =
          new String(bytes, digits, end - digits, java.nio.charset.StandardCharsets.US_ASCII);
      parsed = Long.parseLong(bytes[start] == '-' ? "-" + text : text);
    } catch (NumberFormatException e) {
      throw inputError(
          ErrorCode.E_INPUT_OVERFLOW,
          "the int is not a signed 64-bit integer",
          scalar.region(),
          start,
          end);
    }
    boolean below = parsed < low;
    boolean above = bounded && (scalar.highExclusive() ? parsed >= high : parsed > high);
    if (below || above) {
      throw inputError(
          ErrorCode.E_INPUT_BOUNDS,
          "the int " + parsed + " is out of range",
          scalar.region(),
          start,
          end);
    }
    values[scalar.column()].add(parsed);
    Column columnSpans = spans[scalar.column()];
    if (columnSpans != null) {
      columnSpans.add(((long) start << 32) | end);
    }
    input.consume(end);
  }

  private IrisException badToken(Plan.Scalar scalar, int start, int end) {
    return inputError(ErrorCode.E_INPUT_TOKEN, "expected an int", scalar.region(), start, end);
  }

  private void line(Plan.Line line, int row) {
    int extra = input.finishLine();
    if (extra >= 0) {
      throw extraToken(line, extra);
    }
    if (input.atEnd()) {
      int end = input.text().bytes().length;
      throw inputError(ErrorCode.E_INPUT_MISSING, "expected a line", line.keyword(), end, end);
    }
    input.startLine();
    read(line.body(), row);
    extra = input.extraInLine();
    if (extra >= 0) {
      throw extraToken(line, extra);
    }
    input.endLine();
  }

  private IrisException extraToken(Plan.Line line, int start) {
    return inputError(
        ErrorCode.E_INPUT_LINE_EXTRA,
        "unexpected extra content on the line",
        line.keyword(),
        start,
        input.tokenEnd(start));
  }

  private void counted(Plan.Counted counted, int row) {
    long count = value(counted.count());
    if (count < 0) {
      throw new IrisException(
          new IrisError(
              ErrorCode.E_EVAL_COUNT,
              "the count " + count + " is negative",
              prepared.spec().span(counted.countRegion()),
              null,
              path.toList(),
              null,
              List.of()));
    }
    Column ends = offsets[counted.offsets()];
    long base = ends.get(row);
    for (long k = 0; k < count; k++) {
      LargeStack.stopIfInterrupted();
      path.push(k);
      read(counted.element(), Math.toIntExact(base + k));
      path.pop();
    }
    ends.add(base + count);
  }

  private long value(Plan.Operand operand) {
    return switch (operand) {
      case Plan.Constant(long value) -> value;
      case Plan.FieldValue(int depth, List<String> names, int column) ->
          values[column].get(rows[depth]);
    };
  }

  private void check(Plan.Check check) {
    switch (check.condition()) {
      case Plan.Comparison(Plan.Operand left, var operator, Plan.Operand right) -> {
        if (!operator.holds(value(left), value(right))) {
          Plan.FieldValue witness =
              left instanceof Plan.FieldValue field ? field : (Plan.FieldValue) right;
          List<PathElement> at = path.prefix(pathLengths[witness.depth()]);
          witness.names().forEach(name -> at.add(new PathElement.Name(name)));
          int row = rows[witness.depth()];
          throw checkFailed(check, at, witness.column(), row);
        }
      }
      case Plan.Distinct distinct -> {
        int row = rows[distinct.depth()];
        Column ends = offsets[distinct.offsets()];
        int start = (int) ends.get(row);
        int end = (int) ends.get(row + 1);
        Column column = values[distinct.column()];
        Set<Long> seen = new HashSet<>();
        for (int element = start; element < end; element++) {
          if (!seen.add(column.get(element))) {
            List<PathElement> at = path.prefix(pathLengths[distinct.depth()]);
            distinct.before().forEach(name -> at.add(new PathElement.Name(name)));
            at.add(new PathElement.Index(element - start));
            distinct.after().forEach(name -> at.add(new PathElement.Name(name)));
            throw checkFailed(check, at, distinct.column(), element);
          }
        }
      }
    }
  }

  private IrisException checkFailed(Plan.Check check, List<PathElement> at, int column, int row) {
    Column columnSpans = spans[column];
    Span span = null;
    if (columnSpans != null) {
      long packed = columnSpans.get(row);
      span = input.text().span((int) (packed >>> 32), (int) packed);
    }
    return new IrisException(
        new IrisError(
            ErrorCode.E_CHECK_FAILED,
            check.message(),
            prepared.spec().span(check.keyword()),
            span,
            at,
            null,
            List.of()));
  }

  private IrisException inputError(
      ErrorCode code, String message, Region region, int start, int end) {
    return new IrisException(
        new IrisError(
            code,
            message,
            prepared.spec().span(region),
            input.text().span(start, end),
            path.toList(),
            null,
            List.of()));
  }

  /** Requires that nothing but separators and line breaks remains. */
  private void finish() {
    int start = input.nextToken();
    if (start >= 0) {
      throw new IrisException(
          new IrisError(
              ErrorCode.E_TRAILING_INPUT,
              "unexpected input after the last reader",
              null,
              input.text().span(start, input.tokenEnd(start)),
              List.of(),
              null,
              List.of()));
    }
  }
}
