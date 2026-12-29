package dev.gecode.iris.internal.read;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Span;
import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Prepared;
import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Region;
import dev.gecode.iris.internal.syntax.Text;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * Runs a prepared plan over one input, filling fresh columns.
 *
 * <p>Statements run in order. An array evaluates or reads its count once, before its first element,
 * and grows its columns only as elements are read. Within a scalar read, bounds are evaluated
 * first, then the token is located and converted, a sentinel tested, the range checked and the
 * adjustment applied. Checks run where they stand, after the fields before them. After the root
 * block only separators, line breaks and comment lines may remain.
 */
public final class Executor {
  private final Prepared prepared;
  private final Input input;
  private final byte[] bytes;
  private final Column[] values;
  private final Column[] offsets;

  /** The input span of each value of a column that a check can select as its witness. */
  private final @Nullable Column[] spans;

  /** Where each record or array starts, if the reader spec has checks. */
  private final @Nullable Column[] starts;

  /** The place that each value of a computed column selects, if the reader spec has checks. */
  private final @Nullable Origins[] origins;

  private final List<String> strings;

  /** The row of the record each block depth is reading. */
  private final int[] rows;

  private final PathStack path = new PathStack();
  private final Evaluator evaluator;
  private final Witnesses witnesses;

  /** The start columns and rows of the records and arrays being read, outermost first. */
  private int[] pendingColumns = new int[8];

  private int[] pendingRows = new int[8];
  private int pending;

  /** The number of pending starts already set by a token. */
  private int started;

  /** The start column and row of the record whose checks run now. */
  private int recordStarts = -1;

  private int recordRow;

  private Executor(Prepared prepared, Text input) {
    this.prepared = prepared;
    this.input = new Input(input, prepared.settings());
    this.bytes = input.bytes();
    Prepared.Counts counts = prepared.counts();
    this.values = new Column[counts.values()];
    this.spans = new Column[counts.values()];
    for (int k = 0; k < values.length; k++) {
      values[k] = new Column();
      spans[k] = prepared.spannedColumns().contains(k) ? new Column() : null;
    }
    this.offsets = new Column[counts.offsets()];
    for (int k = 0; k < offsets.length; k++) {
      offsets[k] = new Column();
      offsets[k].add(0);
    }
    this.starts = new Column[prepared.tracksStarts() ? counts.starts() : 0];
    for (int k = 0; k < starts.length; k++) {
      starts[k] = new Column();
    }
    this.origins = new Origins[counts.values()];
    this.strings = new ArrayList<>(prepared.literals());
    this.rows = new int[counts.depths()];
    this.evaluator = new Evaluator(this, counts.slots());
    this.witnesses = new Witnesses(this, evaluator, counts.slots());
  }

  /**
   * Reads {@code input} with {@code prepared}.
   *
   * @return the columns of the result
   * @throws IrisException for the first input, structure, evaluation or check error
   */
  public static Storage run(Prepared prepared, Text input) {
    Executor executor = new Executor(prepared, input);
    executor.block(prepared.plan(), 0);
    executor.finish();
    return new Storage(executor.values, executor.offsets, executor.strings);
  }

  // State that the evaluator reads.

  int row(int depth) {
    return rows[depth];
  }

  long value(int column, int row) {
    return values[column].get(row);
  }

  int offset(int column, int row) {
    return (int) offsets[column].get(row);
  }

  String string(long index) {
    return strings.get((int) index);
  }

  /** Returns the array of offsets column {@code column} that holds element {@code row}. */
  int arrayOf(int column, int row) {
    int low = 0;
    int high = offsets[column].size() - 1;
    while (low < high) {
      int middle = (low + high + 1) >>> 1;
      if (offsets[column].get(middle) <= row) {
        low = middle;
      } else {
        high = middle - 1;
      }
    }
    return low;
  }

  IrisException evaluationError(ErrorCode code, String message, Region region) {
    return new IrisException(
        new IrisError(
            code, message, prepared.spec().span(region), null, path.toList(), null, List.of()));
  }

  /** Returns the place that the value at {@code place} selects: its own, unless it is computed. */
  Place origin(Place place) {
    if (place.shape() instanceof Shape.ScalarShape scalar) {
      Origins places = origins[scalar.column()];
      Place selected = places == null ? null : places.get(place.row());
      return selected == null ? place : selected;
    }
    return place;
  }

  /** Returns the result path and effective input source of the value at {@code place}. */
  Witnesses.Located located(Place place) {
    return new Witnesses.Located(
        Paths.of(this, prepared.plan(), place), source(place.shape(), place.row()));
  }

  private @Nullable Span source(Shape shape, int row) {
    return switch (shape) {
      case Shape.ScalarShape scalar -> {
        Column columnSpans = spans[scalar.column()];
        if (columnSpans != null && row < columnSpans.size()) {
          long packed = columnSpans.get(row);
          yield input.text().span((int) (packed >>> 32), (int) packed);
        }
        yield start(scalar.starts(), row);
      }
      case Shape.ArrayShape array -> start(array.starts(), row);
      case Shape.RecordShape record -> start(record.starts(), row);
    };
  }

  private @Nullable Span start(int column, int row) {
    if (column < 0 || column >= starts.length) {
      return null;
    }
    Column columnStarts = starts[column];
    if (columnStarts == null || row >= columnStarts.size()) {
      return null;
    }
    int at = (int) columnStarts.get(row);
    return input.text().span(at, at);
  }

  /** Returns the location of the record whose checks run now. */
  Witnesses.Located currentRecord() {
    return new Witnesses.Located(path.toList(), start(recordStarts, recordRow));
  }

  // Starts of records and arrays.

  private void beginStart(int column, int row) {
    if (column < 0 || column >= starts.length) {
      return;
    }
    Column columnStarts = starts[column];
    if (columnStarts != null) {
      columnStarts.put(row, input.position());
    }
    if (pending == pendingColumns.length) {
      pendingColumns = Arrays.copyOf(pendingColumns, pending * 2);
      pendingRows = Arrays.copyOf(pendingRows, pending * 2);
    }
    pendingColumns[pending] = column;
    pendingRows[pending++] = row;
  }

  private void endStart(int column) {
    if (column >= 0 && column < starts.length) {
      pending--;
      started = Math.min(started, pending);
    }
  }

  /** Records that the records and arrays not yet started start at {@code at}. */
  private void started(int at) {
    for (; started < pending; started++) {
      Column columnStarts = starts[pendingColumns[started]];
      if (columnStarts != null) {
        columnStarts.put(pendingRows[started], at);
      }
    }
  }

  // Statements.

  private void block(Plan.Block block, int row) {
    int depth = block.depth();
    rows[depth] = row;
    int outerStarts = recordStarts;
    int outerRow = recordRow;
    if (block.starts() >= 0) {
      recordStarts = block.starts();
      recordRow = row;
    }
    beginStart(block.starts(), row);
    for (Plan.Action action : block.actions()) {
      LargeStack.stopIfInterrupted();
      action(action, row);
    }
    endStart(block.starts());
    recordStarts = outerStarts;
    recordRow = outerRow;
  }

  /** Extends the result path with a field, unless its value is discarded. */
  private void enter(@Nullable String name) {
    if (name != null) {
      path.push(name);
    }
  }

  private void leave(@Nullable String name) {
    if (name != null) {
      path.pop();
    }
  }

  private void action(Plan.Action action, int row) {
    switch (action) {
      case Plan.ReadField(String name, Plan.Reader reader) -> {
        enter(name);
        read(reader, row);
        leave(name);
      }
      case Plan.Compute(String name, Plan.Expr value, int column) -> {
        path.push(name);
        values[column].put(row, evaluator.scalar(value));
        if (prepared.tracksStarts()) {
          Origins places = origins[column];
          if (places == null) {
            places = new Origins();
            origins[column] = places;
          }
          places.put(row, witnesses.select(value));
        }
        path.pop();
      }
      case Plan.Local(String name, Plan.Expr value, int slot) -> {
        path.push(name);
        evaluator.assign(slot, value);
        if (prepared.tracksStarts()) {
          witnesses.bind(slot, value);
        }
        path.pop();
      }
      case Plan.Check check -> {
        if (!evaluator.test(check.condition())) {
          throw checkFailed(check);
        }
      }
      case Plan.Expect(Region literal, byte[] token) -> expect(literal, token);
      case Plan.LineOf line -> lineOf(line);
      case Plan.SkipBlankLines(Region keyword) -> {
        int extra = input.finishLine();
        if (extra >= 0) {
          throw extraToken(keyword, extra);
        }
        input.skipBlankLines();
      }
      case Plan.Run(Plan.Reader reader) -> read(reader, row);
    }
  }

  private IrisException checkFailed(Plan.Check check) {
    List<IrisError.Witness> context = new ArrayList<>();
    Witnesses.Located witness = witnesses.witness(check.condition(), context);
    return new IrisException(
        new IrisError(
            ErrorCode.E_CHECK_FAILED,
            check.message(),
            prepared.spec().span(check.keyword()),
            witness.span(),
            witness.path(),
            null,
            context));
  }

  private void expect(Region literal, byte[] token) {
    int start = input.nextToken();
    if (start < 0) {
      throw missing(literal, "expected '" + new String(token, StandardCharsets.UTF_8) + "'");
    }
    int end = input.tokenEnd(start);
    if (!Arrays.equals(bytes, start, end, token, 0, token.length)) {
      throw inputError(
          ErrorCode.E_INPUT_LITERAL,
          "expected '" + new String(token, StandardCharsets.UTF_8) + "'",
          literal,
          start,
          end);
    }
    started(start);
    input.consume(end);
  }

  private void lineOf(Plan.LineOf line) {
    startLine(line.keyword());
    int start = PatternMatcher.trimStart(bytes, input.position(), input.limit());
    int end = PatternMatcher.trimEnd(bytes, start, input.limit());
    byte[] symbol = line.symbol();
    boolean matches = end > start && (end - start) % symbol.length == 0;
    for (int at = start; matches && at < end; at += symbol.length) {
      matches = Arrays.equals(bytes, at, at + symbol.length, symbol, 0, symbol.length);
    }
    if (!matches) {
      throw inputError(
          ErrorCode.E_INPUT_LITERAL,
          "expected a line of '" + new String(symbol, StandardCharsets.UTF_8) + "'",
          line.literal(),
          start,
          end);
    }
    input.consume(input.limit());
    input.endLine();
  }

  // Readers.

  private void read(Plan.Reader reader, int row) {
    switch (reader) {
      case Plan.Scalar scalar -> {
        store(scalar, row, scalar(scalar));
        span(scalar, row, lastStart, lastEnd);
      }
      case Plan.Block block -> block(block, row);
      case Plan.Line line -> line(line, row);
      case Plan.PatternLine pattern -> pattern(pattern, row);
      case Plan.Repeat repeat -> repeat(repeat, row);
    }
  }

  /** Stores the value of a scalar read whose token ended where the cursor is. */
  private void store(Plan.Scalar scalar, int row, long value) {
    if (scalar.column() >= 0) {
      values[scalar.column()].put(row, value);
    }
  }

  private void span(Plan.Scalar scalar, int row, int start, int end) {
    if (scalar.column() >= 0) {
      Column columnSpans = spans[scalar.column()];
      if (columnSpans != null) {
        columnSpans.put(row, ((long) start << 32) | end);
      }
    }
  }

  /** The bounds of an int reader and what it subtracts, evaluated on entry. */
  private record Bounds(long low, long high, boolean bounded, long subtract) {}

  private Bounds bounds(Plan.Scalar scalar) {
    Plan.Expr low = scalar.low();
    Plan.Expr high = scalar.high();
    Plan.Adjustment adjustment = scalar.adjustment();
    return new Bounds(
        low == null ? Long.MIN_VALUE : evaluator.scalar(low),
        high == null ? Long.MAX_VALUE : evaluator.scalar(high),
        high != null,
        adjustment == null ? 0 : evaluator.scalar(adjustment.amount()));
  }

  /** Reads a scalar from the input at the cursor and returns its value. */
  private long scalar(Plan.Scalar scalar) {
    return switch (scalar.kind()) {
      case INT -> {
        Bounds bounds = bounds(scalar);
        int start = locate(scalar);
        int end = input.tokenEnd(start);
        long value = finishInt(scalar, bounds, parseInt(scalar, start, end), start, end);
        started(start);
        input.consume(end);
        spanLast(start, end);
        yield value;
      }
      case WORD -> {
        int start = locate(scalar);
        int end = input.tokenEnd(start);
        started(start);
        input.consume(end);
        spanLast(start, end);
        yield intern(start, end);
      }
      case REST -> {
        int start = PatternMatcher.trimStart(bytes, input.position(), input.limit());
        int end = PatternMatcher.trimEnd(bytes, start, input.limit());
        started(start);
        input.consume(input.limit());
        spanLast(start, end);
        yield intern(start, end);
      }
      case RAW -> {
        int start = input.position();
        int end = input.limit();
        started(start);
        input.consume(end);
        spanLast(start, end);
        yield intern(start, end);
      }
    };
  }

  /** The input span of the last scalar read, which its caller stores at the row of the value. */
  private int lastStart;

  private int lastEnd;

  private void spanLast(int start, int end) {
    lastStart = start;
    lastEnd = end;
  }

  /** Returns the start of the next token for {@code scalar}, which must exist. */
  private int locate(Plan.Scalar scalar) {
    int start = input.nextToken();
    if (start < 0) {
      throw missing(scalar.region(), "expected " + spelling(scalar));
    }
    return start;
  }

  private static String spelling(Plan.Scalar scalar) {
    return scalar.kind() == Plan.ScalarKind.INT ? "an int" : "a word";
  }

  private long intern(int start, int end) {
    strings.add(new String(bytes, start, end - start, StandardCharsets.UTF_8));
    return strings.size() - 1L;
  }

  /** Parses the int token from {@code start} up to {@code end}. */
  private long parseInt(Plan.Scalar scalar, int start, int end) {
    int digits = bytes[start] == '+' || bytes[start] == '-' ? start + 1 : start;
    if (digits == end) {
      throw badToken(scalar, start, end);
    }
    long value = 0;
    boolean negative = bytes[start] == '-';
    boolean overflow = false;
    for (int k = digits; k < end; k++) {
      int digit = bytes[k] - '0';
      if (digit < 0 || digit > 9) {
        throw badToken(scalar, start, end);
      }
      if (!overflow) {
        long next = value * 10 - digit;
        overflow = value < Long.MIN_VALUE / 10 || next > value * 10;
        value = next;
      }
    }
    if (overflow || (!negative && value == Long.MIN_VALUE)) {
      throw inputError(
          ErrorCode.E_INPUT_OVERFLOW,
          "the int is not a signed 64-bit integer",
          scalar.region(),
          start,
          end);
    }
    return negative ? value : -value;
  }

  /** Checks a converted int against its bounds and applies its adjustment. */
  private long finishInt(Plan.Scalar scalar, Bounds bounds, long value, int start, int end) {
    boolean above =
        bounds.bounded()
            && (scalar.highExclusive() ? value >= bounds.high() : value > bounds.high());
    if (value < bounds.low() || above) {
      throw inputError(
          ErrorCode.E_INPUT_BOUNDS,
          "the int " + value + " is out of range",
          scalar.region(),
          start,
          end);
    }
    long amount = bounds.subtract();
    long result = value - amount;
    Plan.Adjustment adjustment = scalar.adjustment();
    if (adjustment != null && ((value ^ amount) & (value ^ result)) < 0) {
      throw evaluationError(
          ErrorCode.E_EVAL_OVERFLOW,
          "the adjusted int is not a signed 64-bit integer",
          adjustment.keyword());
    }
    return result;
  }

  private IrisException badToken(Plan.Scalar scalar, int start, int end) {
    return inputError(ErrorCode.E_INPUT_TOKEN, "expected an int", scalar.region(), start, end);
  }

  private void startLine(Region keyword) {
    int extra = input.finishLine();
    if (extra >= 0) {
      throw extraToken(keyword, extra);
    }
    if (!input.nextLine()) {
      throw missing(keyword, "expected a line");
    }
    input.startLine();
    started(input.position());
  }

  private void line(Plan.Line line, int row) {
    startLine(line.keyword());
    read(line.body(), row);
    int extra = input.extraInLine();
    if (extra >= 0) {
      throw extraToken(line.keyword(), extra);
    }
    input.endLine();
  }

  private IrisException extraToken(Region keyword, int start) {
    return new IrisException(
        new IrisError(
            ErrorCode.E_INPUT_LINE_EXTRA,
            "unexpected extra content on the line",
            prepared.spec().span(keyword),
            input.text().span(start, input.tokenEnd(start)),
            path.toList(),
            null,
            List.of()));
  }

  private void pattern(Plan.PatternLine pattern, int row) {
    startLine(pattern.keyword());
    int depth = pattern.depth();
    rows[depth] = row;
    beginStart(pattern.starts(), row);
    int start = PatternMatcher.trimStart(bytes, input.position(), input.limit());
    int end = PatternMatcher.trimEnd(bytes, start, input.limit());
    started(start);
    int[] slices = PatternMatcher.match(bytes, start, end, pattern.parts());
    if (slices == null) {
      throw inputError(
          ErrorCode.E_INPUT_LITERAL,
          "the line does not match the pattern",
          pattern.literal(),
          start,
          end);
    }
    int capture = 0;
    for (Plan.Part part : pattern.parts()) {
      if (part instanceof Plan.Capture(String name, Plan.Scalar scalar, byte[] delimiter)) {
        int sliceStart = slices[capture++];
        int sliceEnd = slices[capture++];
        enter(name);
        long value;
        if (scalar.kind() == Plan.ScalarKind.INT) {
          Bounds bounds = bounds(scalar);
          value =
              finishInt(
                  scalar, bounds, parseInt(scalar, sliceStart, sliceEnd), sliceStart, sliceEnd);
        } else {
          value = intern(sliceStart, sliceEnd);
        }
        store(scalar, row, value);
        span(scalar, row, sliceStart, sliceEnd);
        leave(name);
      }
    }
    endStart(pattern.starts());
    input.consume(input.limit());
    input.endLine();
  }

  private void repeat(Plan.Repeat repeat, int row) {
    Column ends = offsets[repeat.offsets()];
    int base = (int) ends.get(row);
    beginStart(repeat.starts(), row);
    int count =
        switch (repeat.count()) {
          case Plan.Times times -> times(repeat, times, base);
          case Plan.ReadCount(Plan.Scalar scalar) -> {
            long read = scalar(scalar);
            yield elements(repeat, read, base);
          }
          case Plan.Open open -> open(repeat, open, base);
          case Plan.UntilBlank until -> untilBlank(repeat, until, base);
          case Plan.UntilSentinel until -> untilSentinel(repeat, until, base);
        };
    ends.add((long) base + count);
    endStart(repeat.starts());
  }

  private int times(Plan.Repeat repeat, Plan.Times times, int base) {
    long count = evaluator.scalar(times.count());
    if (count < 0) {
      throw new IrisException(
          new IrisError(
              ErrorCode.E_EVAL_COUNT,
              "the count " + count + " is negative",
              prepared.spec().span(times.region()),
              null,
              path.toList(),
              null,
              List.of()));
    }
    return elements(repeat, count, base);
  }

  /** Reads {@code count} elements, which is not negative. */
  private int elements(Plan.Repeat repeat, long count, int base) {
    for (long k = 0; k < count; k++) {
      element(repeat, k, base);
    }
    return (int) count;
  }

  private void element(Plan.Repeat repeat, long index, int base) {
    LargeStack.stopIfInterrupted();
    if ((long) base + index >= Integer.MAX_VALUE - 8) {
      throw new IllegalStateException("resource stop: a column of the result is full");
    }
    path.push(index);
    if (repeat.index() >= 0) {
      evaluator.set(repeat.index(), index);
    }
    read(repeat.element(), base + (int) index);
    path.pop();
  }

  private int open(Plan.Repeat repeat, Plan.Open open, int base) {
    int count = 0;
    while (true) {
      int entry;
      if (open.line() != null) {
        int extra = input.finishLine();
        if (extra >= 0) {
          throw extraToken(open.line(), extra);
        }
        if (!input.nextLine()) {
          return count;
        }
        entry = input.position();
      } else {
        entry = input.nextToken();
        if (entry < 0) {
          return count;
        }
      }
      path.push(count);
      if (repeat.index() >= 0) {
        evaluator.set(repeat.index(), count);
      }
      read(repeat.element(), base + count);
      if (input.position() <= entry) {
        throw new IrisException(
            new IrisError(
                ErrorCode.E_NO_PROGRESS,
                "an element of the open repetition read nothing",
                prepared.spec().span(open.brackets()),
                input.text().span(entry, entry),
                path.toList(),
                null,
                List.of()));
      }
      path.pop();
      count++;
    }
  }

  private int untilBlank(Plan.Repeat repeat, Plan.UntilBlank until, int base) {
    int count = 0;
    while (true) {
      int extra = input.finishLine();
      if (extra >= 0) {
        throw extraToken(until.until(), extra);
      }
      if (!input.nextLine()) {
        if (until.orEof()) {
          return count;
        }
        int at = input.limit();
        throw new IrisException(
            new IrisError(
                ErrorCode.E_STRUCTURE_TERMINATOR,
                "expected a blank line to end the array",
                prepared.spec().span(until.until()),
                input.text().span(at, at),
                path.toList(),
                null,
                List.of()));
      }
      if (input.blankLine()) {
        input.skipLine();
        return count;
      }
      element(repeat, count, base);
      count++;
    }
  }

  private int untilSentinel(Plan.Repeat repeat, Plan.UntilSentinel until, int base) {
    Plan.Scalar scalar = (Plan.Scalar) repeat.element();
    int count = 0;
    while (true) {
      LargeStack.stopIfInterrupted();
      path.push(count);
      Bounds bounds = scalar.kind() == Plan.ScalarKind.INT ? bounds(scalar) : null;
      int start = input.nextToken();
      if (start < 0) {
        path.pop();
        throw missingAt(ErrorCode.E_INPUT_SENTINEL, until.until(), "expected the sentinel");
      }
      int end = input.tokenEnd(start);
      byte[] text = until.text();
      long value;
      boolean sentinel;
      if (text != null) {
        sentinel = Arrays.equals(bytes, start, end, text, 0, text.length);
        value = sentinel ? 0 : intern(start, end);
      } else {
        long parsed = parseInt(scalar, start, end);
        sentinel = parsed == until.value();
        value = sentinel || bounds == null ? parsed : finishInt(scalar, bounds, parsed, start, end);
      }
      started(start);
      input.consume(end);
      if (sentinel) {
        path.pop();
        return count;
      }
      store(scalar, base + count, value);
      span(scalar, base + count, start, end);
      path.pop();
      count++;
    }
  }

  // Errors.

  private IrisException missing(Region region, String message) {
    return missingAt(ErrorCode.E_INPUT_MISSING, region, message);
  }

  private IrisException missingAt(ErrorCode code, Region region, String message) {
    int at = input.limit();
    return inputError(code, message, region, at, at);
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

  /**
   * Requires that nothing but separators, line breaks and comment lines remains before the logical
   * end, and that the physical lines after it are valid UTF-8.
   */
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
    input.checkRest();
  }
}
