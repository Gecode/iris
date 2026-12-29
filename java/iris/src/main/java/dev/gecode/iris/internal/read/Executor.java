package dev.gecode.iris.internal.read;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Span;
import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Prepared;
import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Region;
import dev.gecode.iris.internal.syntax.Text;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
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
  /** The packed span of a value that no input holds: a section's default. */
  static final long NO_SPAN = -1;

  private final Prepared prepared;
  private final Input input;
  private final byte[] bytes;
  private final Column[] values;
  private final Column[] offsets;

  /** The input span of each value of a column that a check can select as its witness. */
  private final @Nullable Column[] spans;

  /** Where each record or array starts, if the reader spec has checks. */
  private final @Nullable Column[] starts;

  /** The place that each scalar of a computed column selects, if the reader spec has checks. */
  private final @Nullable Origins[] origins;

  /** The same for each record, array or matrix, by the start column of its copies. */
  private final @Nullable Origins[] rowOrigins;

  private final List<String> strings;

  /** The row of the record each block depth is reading. */
  private final int[] rows;

  /** The number of values that each section arm with columns of its own has stored. */
  private final int[] payloads;

  private final PathStack path = new PathStack();
  private final Evaluator evaluator;
  private final Witnesses witnesses;

  /** The slot of the payload that each keyed section arm is reading. */
  private final long[] openSlots;

  /** The row of the record that is being read with each start column, or -1. */
  private final int[] openRecords;

  /** The start column and row of the record whose checks run now. */
  private int recordStarts = -1;

  private int recordRow;

  /** Whether a field of that record has set its start. */
  private boolean recordStarted;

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
    this.rowOrigins = new Origins[counts.starts()];
    this.openRecords = new int[counts.starts()];
    Arrays.fill(openRecords, -1);
    this.strings = new ArrayList<>(prepared.literals());
    this.rows = new int[counts.depths()];
    this.payloads = new int[counts.payloads()];
    this.openSlots = new long[counts.payloads()];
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

  Column column(int column) {
    return values[column];
  }

  Column offsets(int column) {
    return offsets[column];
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

  /** Returns the entry of value column {@code column} that is {@code row}, or -1. */
  int indexOf(int column, int row) {
    Column index = values[column];
    int at = index.size() - 1;
    while (at >= 0 && index.get(at) != row) {
      at--;
    }
    return at;
  }

  /** Returns the slot of the payload that the keyed section arm of {@code payload} is reading. */
  long openSlot(int payload) {
    return openSlots[payload];
  }

  /** Returns the failure of {@code region}, which needs the absent value at {@code place}. */
  IrisException absent(Place place, Region region) {
    return new IrisException(
        new IrisError(
            ErrorCode.E_EVAL_ABSENT,
            "the value is absent",
            prepared.spec().span(region),
            null,
            Paths.find(this, prepared.plan(), place).path(),
            null,
            List.of()));
  }

  IrisException evaluationError(ErrorCode code, String message, Region region) {
    return new IrisException(
        new IrisError(
            code, message, prepared.spec().span(region), null, path.toList(), null, List.of()));
  }

  /** Returns the place that the value at {@code place} selects: its own, unless it is computed. */
  Place origin(Place place) {
    Origins places =
        switch (place.shape()) {
          case Shape.ScalarShape scalar -> origins[scalar.column()];
          case Shape.IndexedShape indexed -> null;
          case Shape shape -> startsOf(shape) < 0 ? null : rowOrigins[startsOf(shape)];
        };
    Place selected = places == null ? null : places.get(place.row());
    return selected == null ? place : selected;
  }

  /** Notes the place that the computed value at {@code place} selects, or null if it has none. */
  private void select(Place place, @Nullable Place selected) {
    if (place.shape() instanceof Shape.ScalarShape scalar) {
      select(origins, scalar.column(), place.row(), selected);
    } else {
      select(rowOrigins, startsOf(place.shape()), place.row(), selected);
    }
  }

  private static void select(
      @Nullable Origins[] all, int column, int row, @Nullable Place selected) {
    Origins places = all[column];
    if (places == null) {
      places = new Origins();
      all[column] = places;
    }
    places.put(row, selected);
  }

  /** Returns whether the value at {@code place} is a section's default, which no input holds. */
  boolean isDefault(Place place) {
    if (!(place.shape() instanceof Shape.ScalarShape scalar)) {
      return false;
    }
    Column columnSpans = spans[scalar.column()];
    return columnSpans != null
        && place.row() < columnSpans.size()
        && columnSpans.get(place.row()) == NO_SPAN;
  }

  /** Returns the result path and effective input source of the value at {@code place}. */
  Witnesses.Located located(Place place) {
    Paths.Found found = Paths.find(this, prepared.plan(), place);
    return new Witnesses.Located(found.path(), source(place.shape(), place.row(), found));
  }

  private @Nullable Span source(Shape shape, int row, Paths.Found found) {
    if (shape instanceof Shape.ScalarShape scalar) {
      Column columnSpans = spans[scalar.column()];
      if (columnSpans != null && row < columnSpans.size()) {
        long packed = columnSpans.get(row);
        if (packed == NO_SPAN) {
          return null;
        }
        return input.text().span((int) (packed >>> 32), (int) packed);
      }
    }
    int start = start(startsOf(shape), row);
    if (start < 0 && !(shape instanceof Shape.IndexedShape)) {
      start = start(found.starts(), found.row());
    }
    return emptySpan(start);
  }

  private @Nullable Span emptySpan(int at) {
    return at < 0 ? null : input.text().span(at, at);
  }

  /** Returns the start column of the values of {@code shape}, or -1. */
  private static int startsOf(Shape shape) {
    return switch (shape) {
      case Shape.ScalarShape scalar -> -1;
      case Shape.Rows rows -> rows.starts();
      case Shape.RecordShape record -> record.starts();
      case Shape.IndexedShape indexed -> -1;
    };
  }

  /** Returns entry {@code row} of start column {@code column}, or -1 if there is none. */
  private int start(int column, int row) {
    if (column < 0 || column >= starts.length) {
      return Input.NONE;
    }
    Column columnStarts = starts[column];
    return columnStarts == null || row >= columnStarts.size()
        ? Input.NONE
        : (int) columnStarts.get(row);
  }

  /** Returns the location of the record whose checks run now. */
  Witnesses.Located currentRecord() {
    return new Witnesses.Located(path.toList(), emptySpan(start(recordStarts, recordRow)));
  }

  /** Returns the location of the explicit path {@code at} of a failed check. */
  private Witnesses.Located explicit(Plan.Load at) {
    Place place = witnesses.explicit(at);
    return place == null ? currentRecord() : located(place);
  }

  // Starts of records, arrays and matrices: where their first element starts, or where the cursor
  // was before an empty one.

  /** Returns where the input of the value at {@code place} starts, or {@link Input#NONE}. */
  private int inputStart(Place place) {
    if (!(place.shape() instanceof Shape.ScalarShape scalar)) {
      return start(startsOf(place.shape()), place.row());
    }
    if (isDefault(place)) {
      return Input.NONE;
    }
    Column columnSpans = spans[scalar.column()];
    if (columnSpans != null && place.row() < columnSpans.size()) {
      return (int) (columnSpans.get(place.row()) >>> 32);
    }
    // A computed value starts with its record, once that is read.
    Paths.Found found = Paths.find(this, prepared.plan(), place);
    return found.starts() < 0 || openRecords[found.starts()] == found.row()
        ? Input.NONE
        : start(found.starts(), found.row());
  }

  void putStart(int column, int row, int at) {
    if (column >= 0 && column < starts.length) {
      Column columnStarts = starts[column];
      if (columnStarts != null) {
        columnStarts.put(row, at);
      }
    }
  }

  /**
   * Starts the current record at its first field that has a start.
   *
   * @param at where a field just read starts, or {@link Input#NONE} for a derived value
   */
  void startRecord(int at) {
    if (at >= 0 && !recordStarted) {
      recordStarted = true;
      putStart(recordStarts, recordRow, at);
    }
  }

  // Statements.

  /** Reads a record, or the fields that a bare line block adds to the current one. */
  private void block(Plan.Block block, int row) {
    rows[block.depth()] = row;
    if (block.starts() < 0) {
      actions(block, row);
      return;
    }
    int outerStarts = recordStarts;
    int outerRow = recordRow;
    boolean outerStarted = recordStarted;
    beginRecord(block.starts(), row);
    openRecords[block.starts()] = row;
    actions(block, row);
    openRecords[block.starts()] = -1;
    recordStarts = outerStarts;
    recordRow = outerRow;
    recordStarted = outerStarted;
  }

  private void beginRecord(int column, int row) {
    recordStarts = column;
    recordRow = row;
    recordStarted = false;
    putStart(column, row, input.position());
  }

  private void actions(Plan.Block block, int row) {
    for (Plan.Action action : block.actions()) {
      LargeStack.stopIfInterrupted();
      action(action, row);
    }
  }

  /** Extends the result path with a field, unless its value is discarded. */
  void enter(@Nullable String name) {
    if (name != null) {
      path.push(name);
    }
  }

  void leave(@Nullable String name) {
    if (name != null) {
      path.pop();
    }
  }

  private void action(Plan.Action action, int row) {
    switch (action) {
      case Plan.ReadField(String name, Plan.Reader reader) -> {
        enter(name);
        int start = read(reader, row);
        leave(name);
        if (name != null) {
          startRecord(start);
        }
      }
      case Plan.Compute(String name, Plan.Expr value, Shape shape, int recordStarts) -> {
        path.push(name);
        compute(value, shape, row);
        if (prepared.tracksStarts()) {
          Place computed = evaluator.resolve(new Place(shape, row));
          Place selected = origin(computed);
          if (!selected.equals(computed) || !(shape instanceof Shape.ScalarShape)) {
            startRecord(inputStart(selected));
          }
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
        finishLine(keyword);
        input.skipBlankLines();
      }
      case Plan.Run(Plan.Reader reader) -> read(reader, row);
      case Plan.Sections sections ->
          new SectionReader(this, input, path, evaluator, sections, row).read();
    }
  }

  /** Stores the value of an expression at {@code row} of {@code shape}. */
  private void compute(Plan.Expr value, Shape shape, int row) {
    if (!(shape instanceof Shape.ScalarShape scalar)) {
      copy(evaluator.place(value), shape, row);
      return;
    }
    values[scalar.column()].put(row, evaluator.scalar(value));
    if (prepared.tracksStarts()) {
      select(new Place(shape, row), witnesses.select(value));
    }
  }

  /** Copies the value at {@code from}, which may be absent, to {@code row} of {@code shape}. */
  private void copy(Place from, Shape shape, int row) {
    LargeStack.stopIfInterrupted();
    Place source = evaluator.resolve(from);
    boolean located = prepared.tracksStarts();
    switch (shape) {
      case Shape.IndexedShape(int index, Shape element, boolean optional) -> {
        boolean absent = Evaluator.isAbsent(source);
        values[index].put(row, absent ? -1 : row);
        if (absent) {
          fill(element, row);
        } else {
          copy(source, element, row);
        }
        return;
      }
      case Shape.ScalarShape scalar ->
          values[scalar.column()].put(
              row, value(((Shape.ScalarShape) source.shape()).column(), source.row()));
      case Shape.RecordShape record -> {
        List<Shape> fields = ((Shape.RecordShape) source.shape()).fields();
        for (int k = 0; k < fields.size(); k++) {
          copy(new Place(fields.get(k), source.row()), record.fields().get(k), row);
        }
      }
      case Shape.Rows rows -> {
        if (rows instanceof Shape.MatrixShape matrix) {
          int columns = ((Shape.MatrixShape) source.shape()).columns();
          values[matrix.columns()].put(row, value(columns, source.row()));
        }
        Shape element = ((Shape.Rows) source.shape()).element();
        int first = offset(rows.offsets(), row);
        int start = evaluator.start(source);
        int size = evaluator.end(source) - start;
        for (int k = 0; k < size; k++) {
          copy(new Place(element, start + k), rows.element(), first + k);
        }
        offsets[rows.offsets()].put(row + 1, first + size);
        if (located && !isStored(source.shape())) {
          // The elements were gathered or projected, so only they have a place in the input.
          select(new Place(shape, row), null);
          int at = Input.NONE;
          if (size > 0) {
            Place leading = evaluator.resolve(new Place(rows.element(), first));
            at = inputStart(origin(leading));
          }
          putStart(rows.starts(), row, at);
          return;
        }
      }
    }
    if (located) {
      Place selected = origin(source);
      select(new Place(shape, row), isDefault(selected) ? null : selected);
    }
  }

  /** Returns whether the array or matrix of {@code shape} was read or copied as a whole. */
  private static boolean isStored(Shape shape) {
    return shape instanceof Shape.MatrixShape
        || (shape instanceof Shape.ArrayShape array && !array.projected());
  }

  /** Stores nothing at {@code row} of {@code shape}, whose value is absent. */
  private void fill(Shape shape, int row) {
    switch (shape) {
      case Shape.IndexedShape indexed -> {
        values[indexed.index()].put(row, -1);
        fill(indexed.element(), row);
      }
      case Shape.ScalarShape scalar -> values[scalar.column()].put(row, 0);
      case Shape.RecordShape record -> record.fields().forEach(field -> fill(field, row));
      case Shape.Rows rows -> {
        offsets[rows.offsets()].put(row + 1, offset(rows.offsets(), row));
        if (rows instanceof Shape.MatrixShape matrix) {
          values[matrix.columns()].put(row, 0);
        }
      }
    }
  }

  private IrisException checkFailed(Plan.Check check) {
    List<IrisError.Witness> context = new ArrayList<>();
    Plan.Load at = check.at();
    Witnesses.Located witness =
        at == null ? witnesses.witness(check.condition(), context) : explicit(at);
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

  /**
   * Runs {@code reader}, which stores its value at {@code row}.
   *
   * @return where the value starts in the input, if the read tracks starts
   */
  int read(Plan.Reader reader, int row) {
    return switch (reader) {
      case Plan.Scalar scalar -> {
        store(scalar, row, scalar(scalar));
        span(scalar, row, lastStart, lastEnd);
        yield lastStart;
      }
      case Plan.Block block -> {
        block(block, row);
        yield start(block.starts(), row);
      }
      case Plan.Line line -> line(line, row);
      case Plan.PatternLine pattern -> {
        pattern(pattern, row);
        yield start(pattern.starts(), row);
      }
      case Plan.Repeat repeat -> repeat(repeat, row);
      case Plan.Matrix matrix -> matrix(matrix, row);
    };
  }

  /** Stores the value of a scalar read whose token ended where the cursor is. */
  private void store(Plan.Scalar scalar, int row, long value) {
    if (scalar.column() >= 0) {
      values[scalar.column()].put(row, value);
    }
  }

  private void span(Plan.Scalar scalar, int row, int start, int end) {
    span(scalar, row, ((long) start << 32) | end);
  }

  private void span(Plan.Scalar scalar, int row, long packed) {
    if (scalar.column() >= 0) {
      Column columnSpans = spans[scalar.column()];
      if (columnSpans != null) {
        columnSpans.put(row, packed);
      }
    }
  }

  /** Stores the value of a section whose payload is a scalar, with its span or none. */
  void store(Plan.Scalar scalar, int row, long value, long span) {
    store(scalar, row, value);
    span(scalar, row, span);
  }

  /** The span of the last scalar read, as the spans of a column pack it. */
  long lastSpan() {
    return ((long) lastStart << 32) | lastEnd;
  }

  /** Returns the next row of the columns of the section arm that counts {@code payload}. */
  int nextPayload(int payload) {
    return payloads[payload]++;
  }

  /** Returns the number of values stored by the section arm that counts {@code payload}. */
  int payloads(int payload) {
    return payloads[payload];
  }

  /** Opens {@code slot} of the array of the keyed section arm that counts {@code payload}. */
  void open(int payload, long slot) {
    openSlots[payload] = slot;
  }

  /** The bounds of an int reader and what it subtracts, evaluated on entry. */
  private record Bounds(long low, long high, boolean bounded, long subtract) {
    static final Bounds NONE = new Bounds(Long.MIN_VALUE, Long.MAX_VALUE, false, 0);
  }

  private Bounds bounds(Plan.Scalar scalar) {
    Plan.Expr low = scalar.low();
    Plan.Expr high = scalar.high();
    Plan.Adjustment adjustment = scalar.adjustment();
    if (low == null && high == null && adjustment == null) {
      return Bounds.NONE;
    }
    return new Bounds(
        low == null ? Long.MIN_VALUE : evaluator.scalar(low),
        high == null ? Long.MAX_VALUE : evaluator.scalar(high),
        high != null,
        adjustment == null ? 0 : evaluator.scalar(adjustment.amount()));
  }

  /** Reads a scalar from the input at the cursor and returns its value. */
  long scalar(Plan.Scalar scalar) {
    return switch (scalar.kind()) {
      case INT, WORD, CHOICE, INDEX -> {
        Bounds bounds = bounds(scalar);
        int start = locate(scalar);
        int end = input.tokenEnd(start);
        long value = convert(scalar, bounds, start, end);
        input.consume(end);
        spanLast(start, end);
        yield value;
      }
      case REST -> {
        int start = PatternMatcher.trimStart(bytes, input.position(), input.limit());
        int end = PatternMatcher.trimEnd(bytes, start, input.limit());
        input.consume(input.limit());
        spanLast(start, end);
        yield intern(start, end);
      }
      case RAW -> {
        int start = input.position();
        int end = input.limit();
        input.consume(end);
        spanLast(start, end);
        yield intern(start, end);
      }
    };
  }

  /** Returns the value of the input from {@code start} up to {@code end}: a token or a capture. */
  private long convert(Plan.Scalar scalar, Bounds bounds, int start, int end) {
    return switch (scalar.kind()) {
      case INT -> finishInt(scalar, bounds, parseInt(scalar.region(), start, end), start, end);
      case WORD, REST, RAW -> intern(start, end);
      case CHOICE, INDEX -> {
        Map<String, Long> words = scalar.words();
        Long value = words == null ? null : words.get(text(start, end));
        if (value == null) {
          throw inputError(
              ErrorCode.E_INPUT_SYMBOL,
              "the word is not in the vocabulary",
              scalar.region(),
              start,
              end);
        }
        yield value;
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

  private String text(int start, int end) {
    return new String(bytes, start, end - start, StandardCharsets.UTF_8);
  }

  private long intern(int start, int end) {
    strings.add(text(start, end));
    return strings.size() - 1L;
  }

  /** Parses the int token from {@code start} up to {@code end}, which {@code region} reads. */
  long parseInt(Region region, int start, int end) {
    int digits = bytes[start] == '+' || bytes[start] == '-' ? start + 1 : start;
    if (digits == end) {
      throw badToken(region, start, end);
    }
    long value = 0;
    boolean negative = bytes[start] == '-';
    boolean overflow = false;
    for (int k = digits; k < end; k++) {
      int digit = bytes[k] - '0';
      if (digit < 0 || digit > 9) {
        throw badToken(region, start, end);
      }
      if (!overflow) {
        long next = value * 10 - digit;
        overflow = value < Long.MIN_VALUE / 10 || next > value * 10;
        value = next;
      }
    }
    if (overflow || (!negative && value == Long.MIN_VALUE)) {
      throw inputError(
          ErrorCode.E_INPUT_OVERFLOW, "the int is not a signed 64-bit integer", region, start, end);
    }
    return negative ? value : -value;
  }

  /** Checks a converted int against its bounds and applies its adjustment. */
  private long finishInt(Plan.Scalar scalar, Bounds bounds, long value, int start, int end) {
    if (!admits(scalar, bounds, value)) {
      throw inputError(
          ErrorCode.E_INPUT_BOUNDS,
          "the int " + value + " is out of range",
          scalar.region(),
          start,
          end);
    }
    return adjust(scalar, bounds, value);
  }

  /** Returns the value of a section that does not occur, for which {@code scalar} is the reader. */
  long defaultValue(Plan.Scalar scalar, Plan.Default fallback) {
    if (scalar.kind() != Plan.ScalarKind.INT) {
      return fallback.value();
    }
    Bounds bounds = bounds(scalar);
    if (!admits(scalar, bounds, fallback.value())) {
      throw evaluationError(
          ErrorCode.E_INPUT_BOUNDS, "the default is out of range", fallback.region());
    }
    return adjust(scalar, bounds, fallback.value());
  }

  private static boolean admits(Plan.Scalar scalar, Bounds bounds, long value) {
    boolean above =
        bounds.bounded()
            && (scalar.highExclusive() ? value >= bounds.high() : value > bounds.high());
    return value >= bounds.low() && !above;
  }

  private long adjust(Plan.Scalar scalar, Bounds bounds, long value) {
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

  private IrisException badToken(Region region, int start, int end) {
    return inputError(ErrorCode.E_INPUT_TOKEN, "expected an int", region, start, end);
  }

  private void startLine(Region keyword) {
    finishLine(keyword);
    if (!input.nextLine()) {
      throw missing(keyword, "expected a line");
    }
    input.startLine();
  }

  /** Ends the bounded line, which must hold nothing more. */
  void endLine(Region keyword) {
    int extra = input.extraInLine();
    if (extra >= 0) {
      throw extraToken(keyword, extra);
    }
    input.endLine();
  }

  /** Finishes a line that tokens were read from; it must hold nothing more. */
  void finishLine(Region keyword) {
    int extra = input.finishLine();
    if (extra >= 0) {
      throw extraToken(keyword, extra);
    }
  }

  private int line(Plan.Line line, int row) {
    startLine(line.keyword());
    int start = read(line.body(), row);
    endLine(line.keyword());
    return start;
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

  void pattern(Plan.PatternLine pattern, int row) {
    startLine(pattern.keyword());
    int depth = pattern.depth();
    rows[depth] = row;
    int outerStarts = recordStarts;
    int outerRow = recordRow;
    boolean outerStarted = recordStarted;
    if (pattern.starts() >= 0) {
      beginRecord(pattern.starts(), row);
    }
    int start = PatternMatcher.trimStart(bytes, input.position(), input.limit());
    int end = PatternMatcher.trimEnd(bytes, start, input.limit());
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
        store(scalar, row, convert(scalar, bounds(scalar), sliceStart, sliceEnd));
        span(scalar, row, sliceStart, sliceEnd);
        leave(name);
        if (name != null) {
          startRecord(sliceStart);
        }
      }
    }
    if (pattern.starts() >= 0) {
      recordStarts = outerStarts;
      recordRow = outerRow;
      recordStarted = outerStarted;
    }
    input.consume(input.limit());
    input.endLine();
  }

  private int repeat(Plan.Repeat repeat, int row) {
    Column ends = offsets[repeat.offsets()];
    int base = (int) ends.get(row);
    int start = input.position();
    putStart(repeat.starts(), row, start);
    int count =
        switch (repeat.count()) {
          case Plan.Times times -> elements(repeat, count(times, "the count"), base);
          case Plan.ReadCount(Plan.Scalar scalar) -> {
            long read = scalar(scalar);
            yield elements(repeat, read, base);
          }
          case Plan.Open open -> open(repeat, open, base);
          case Plan.UntilBlank until -> untilBlank(repeat, until, base);
          case Plan.UntilSentinel until -> untilSentinel(repeat, until, base);
        };
    ends.add((long) base + count);
    return start(repeat.starts(), row);
  }

  /** Evaluates a count or matrix dimension, which must not be negative. */
  private long count(Plan.Times times, String what) {
    long count = evaluator.scalar(times.count());
    if (count < 0) {
      throw evaluationError(
          ErrorCode.E_EVAL_COUNT, what + " " + count + " is negative", times.region());
    }
    return count;
  }

  private int matrix(Plan.Matrix matrix, int row) {
    Shape.MatrixShape shape = matrix.shape();
    int start = input.position();
    long rowCount = count(matrix.rows(), "the number of rows");
    long columns = count(matrix.columns(), "the number of columns");
    values[shape.columns()].put(row, columns);
    Column rowEnds = offsets[shape.offsets()];
    Column cellEnds = offsets[shape.element().offsets()];
    int firstRow = (int) rowEnds.get(row);
    int firstCell = (int) cellEnds.get(firstRow);
    for (long k = 0; k < rowCount; k++) {
      int matrixRow = rowOf(firstRow, k);
      path.push(k);
      matrixRow(matrix, columns, matrixRow, start);
      path.pop();
    }
    rowEnds.add(firstRow + rowCount);
    int cells = (int) cellEnds.get(firstRow + (int) rowCount);
    if (cells > firstCell) {
      start = start(shape.element().starts(), firstRow);
    }
    putStart(shape.starts(), row, start);
    return start;
  }

  /** Reads row {@code row} of a matrix entered at {@code entry}. */
  private void matrixRow(Plan.Matrix matrix, long columns, int row, int entry) {
    LargeStack.stopIfInterrupted();
    Region keyword = matrix.keyword();
    boolean wrapped = matrix.boundary() == Ast.Rows.WRAPPED && columns > 0;
    if (keyword != null && wrapped) {
      finishLine(keyword);
    } else if (keyword != null && matrix.boundary() == Ast.Rows.STRICT) {
      startLine(keyword);
    }
    Shape.ArrayShape shape = matrix.shape().element();
    int base = offset(shape.offsets(), row);
    putStart(shape.starts(), row, entry);
    for (long k = 0; k < columns; k++) {
      path.push(k);
      int start = read(matrix.cell(), rowOf(base, k));
      if (k == 0) {
        putStart(shape.starts(), row, start);
      }
      path.pop();
    }
    offsets[shape.offsets()].add(base + columns);
    if (keyword != null && wrapped) {
      finishLine(keyword);
    } else if (keyword != null && matrix.boundary() == Ast.Rows.STRICT) {
      endLine(keyword);
    }
  }

  /**
   * Returns the row of element {@code index} of the collection whose rows start at {@code base}.
   */
  static int rowOf(int base, long index) {
    if (base + index >= Integer.MAX_VALUE - 8 || index >= Integer.MAX_VALUE) {
      throw new IllegalStateException("resource stop: a column of the result is full");
    }
    return base + (int) index;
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
    int row = rowOf(base, index);
    path.push(index);
    if (repeat.index() >= 0) {
      evaluator.set(repeat.index(), index);
    }
    int start = read(repeat.element(), row);
    if (index == 0) {
      startArray(repeat, start);
    }
    path.pop();
  }

  /** Starts the array being read at its first element, which starts at {@code at}. */
  private void startArray(Plan.Repeat repeat, int at) {
    if (at >= 0) {
      putStart(repeat.starts(), offsets[repeat.offsets()].size() - 1, at);
    }
  }

  private int open(Plan.Repeat repeat, Plan.Open open, int base) {
    int count = 0;
    while (true) {
      int entry;
      if (open.line() != null) {
        finishLine(open.line());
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
      int start = read(repeat.element(), base + count);
      if (count == 0) {
        startArray(repeat, start);
      }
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
      finishLine(until.until());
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
        long parsed = parseInt(scalar.region(), start, end);
        sentinel = parsed == until.value();
        value = sentinel || bounds == null ? parsed : finishInt(scalar, bounds, parsed, start, end);
      }
      input.consume(end);
      if (sentinel) {
        path.pop();
        return count;
      }
      if (count == 0) {
        startArray(repeat, start);
      }
      store(scalar, base + count, value);
      span(scalar, base + count, start, end);
      path.pop();
      count++;
    }
  }

  // Errors.

  IrisException missing(Region region, String message) {
    return missingAt(ErrorCode.E_INPUT_MISSING, region, message);
  }

  IrisException missingAt(ErrorCode code, Region region, String message) {
    int at = input.limit();
    return inputError(code, message, region, at, at);
  }

  IrisException inputError(ErrorCode code, String message, Region region, int start, int end) {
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
