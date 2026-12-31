package dev.gecode.iris.internal.read;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.InstanceKey;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.ResourceStopException;
import dev.gecode.iris.Span;
import dev.gecode.iris.internal.prepare.Numbers;
import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Prefixes;
import dev.gecode.iris.internal.prepare.Prepared;
import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.BigIntegers;
import dev.gecode.iris.internal.syntax.Region;
import dev.gecode.iris.internal.syntax.Text;
import dev.gecode.iris.internal.syntax.Utf8;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.OptionalLong;
import java.util.Set;
import java.util.stream.IntStream;
import org.jspecify.annotations.Nullable;

/**
 * Runs a prepared plan over one input, filling fresh columns.
 *
 * <p>Statements run in order. An array evaluates or reads its count once, before its first element,
 * and grows its columns only as elements are read. Within a scalar read, bounds are evaluated
 * first, then the token is located and converted, a sentinel tested, the range checked and the
 * adjustment applied. Checks run where they stand, after the fields before them. After the root
 * block only separators, line breaks and comment lines may remain.
 *
 * <p>The instances of a file run one after another in the columns after those of the prefix. A
 * false check there rejects its instance, which then skips its other checks but is read to its end,
 * since any other error fails the whole file. Each complete instance goes to a sink, which takes
 * its record or leaves it to be overwritten.
 */
public final class Executor {
  /** The packed span of a value that no input holds: a section's default. */
  static final long NO_SPAN = -1;

  private final Prepared prepared;
  private final Work work;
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

  private final Pool<String> strings;
  private final Pool<BigInteger> bigs;

  /** The string of each character that a row without an alphabet has read in this instance. */
  private final Map<String, Long> characters = new HashMap<>();

  private final InstanceSink sink;

  /** The row of the record each block depth is reading. */
  private final int[] rows;

  /** The number of values that each section arm or other reader with rows of its own has stored. */
  private final int[] payloads;

  private final PathStack path = new PathStack();
  private final Evaluator evaluator;
  private final Witnesses witnesses;

  /** The slot of the payload that each keyed section arm or keyed rows reader is reading. */
  private final long[] openSlots;

  /** The row of the array that holds that slot. */
  private final int[] openRows;

  /** The start column and row of the record whose checks run now. */
  private int recordStarts = -1;

  private int recordRow;

  /** Whether that record has read a token, where it starts. */
  private boolean recordStarted;

  /** The index of the instance that is being read, or -1 outside {@code instances}. */
  private long instance = -1;

  /** The first check that the instance has failed, or null. */
  private @Nullable IrisError rejection;

  private Executor(
      Prepared prepared, Text input, Arguments arguments, Work work, InstanceSink sink) {
    this.prepared = prepared;
    this.sink = sink;
    this.work = work;
    this.input = new Input(input, prepared.settings(), work);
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
    this.strings = new Pool<>(arguments.strings());
    this.bigs = new Pool<>(arguments.bigs());
    this.rows = new int[counts.depths()];
    this.payloads = new int[counts.payloads()];
    this.openSlots = new long[counts.payloads()];
    this.openRows = new int[counts.payloads()];
    this.evaluator = new Evaluator(this, arguments.slots());
    this.witnesses = new Witnesses(this, evaluator, counts.slots());
  }

  /**
   * Reads the whole of {@code input} with {@code prepared}, giving each instance to {@code sink}. A
   * reader spec without {@code instances} reads one, at index 0 and without a key.
   *
   * @param arguments the values of the parameters, from {@link #admit}
   * @param work the work that the read may do, which it uses up
   * @throws IrisException for the first error other than a check that rejects an instance
   * @throws ResourceStopException if the read needs more work
   */
  public static void run(
      Prepared prepared, Text input, Arguments arguments, Work work, InstanceSink sink) {
    Executor executor = new Executor(prepared, input, arguments, work, sink);
    executor.block(prepared.plan(), 0, Input.NONE, null);
    executor.finish();
    if (prepared.instances() == null) {
      sink.accept(
          0,
          null,
          null,
          () ->
              new Storage(
                  prepared.shape(),
                  executor.values,
                  executor.offsets,
                  executor.strings,
                  executor.bigs));
    }
  }

  /** Returns {@code values} if every name in it is a parameter of {@code prepared}. */
  public static void requireKnown(Prepared prepared, Map<String, String> values) {
    IrisError unknown = Arguments.unknown(prepared, values);
    if (unknown != null) {
      throw new IrisException(unknown);
    }
  }

  /**
   * Returns the values of the parameters of {@code prepared}, in declaration order: the argument in
   * {@code values}, which {@link #requireKnown} accepts, or the default without one. The bounds and
   * the vocabulary of the parameter hold for both.
   *
   * @throws IrisException for the first missing or unfit argument, or error in evaluating a default
   *     or bound
   * @throws ResourceStopException if {@code work} does not suffice
   */
  public static Arguments admit(Prepared prepared, Map<String, String> values, Work work) {
    Arguments none = Arguments.none(prepared);
    if (prepared.parameters().isEmpty()) {
      return none;
    }
    Text nothing = new Text(new byte[0], null);
    Executor executor =
        new Executor(prepared, nothing, none, work, (index, key, rejection, record) -> {});
    for (Prepared.Parameter parameter : prepared.parameters()) {
      executor.path.push(parameter.name());
      executor.admit(parameter, values.get(parameter.name()));
      executor.path.pop();
    }
    return new Arguments(executor.evaluator.slots(), executor.strings.all(), executor.bigs.all());
  }

  private void admit(Prepared.Parameter parameter, @Nullable String text) {
    work.step();
    Plan.Scalar reader = parameter.reader();
    Plan.Expr fallback = parameter.fallback();
    long value;
    if (text != null) {
      OptionalLong converted = Arguments.convert(this, reader, text);
      if (converted.isEmpty()) {
        throw Arguments.refused(prepared, parameter, "the argument does not fit the parameter");
      }
      value = converted.getAsLong();
    } else if (fallback != null) {
      value = evaluator.scalar(fallback);
    } else {
      throw Arguments.refused(prepared, parameter, "the parameter needs an argument");
    }
    Map<String, Long> words = reader.words();
    if (words != null && !words.containsKey(string(value))) {
      throw Arguments.refused(prepared, parameter, "the value is not in the declared vocabulary");
    }
    if (!admits(reader, bounds(reader), value)) {
      throw Arguments.refused(prepared, parameter, "the value is outside the declared range");
    }
    evaluator.set(parameter.slot(), value);
  }

  // State that the evaluator reads.

  Work work() {
    return work;
  }

  /** Returns whether {@code text} is one token by the settings of the reader spec. */
  boolean isToken(String text) {
    List<Integer> separators = prepared.settings().separators();
    return !text.isEmpty()
        && text.codePoints()
            .noneMatch(c -> c == ' ' || c == '\t' || c == '\n' || separators.contains(c));
  }

  /** Returns the index of {@code value} in the pool of strings. */
  long intern(String value) {
    return strings.add(value);
  }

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
    return strings.get(index);
  }

  BigInteger big(long index) {
    return bigs.get(index);
  }

  /** Returns the index of {@code value} in the pool of big integers. */
  long intern(BigInteger value) {
    return bigs.add(value);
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

  /** Returns the row of value column {@code column} that holds {@code entry}, or -1. */
  int indexOf(int column, long entry) {
    Column index = values[column];
    int at = index.size() - 1;
    while (at >= 0 && index.get(at) != entry) {
      at--;
    }
    work.charge(index.size() - at);
    return at;
  }

  /** Returns the slot of the payload that the keyed reader of {@code payload} is reading. */
  long openSlot(int payload) {
    return openSlots[payload];
  }

  /** Returns the row of the array that holds that slot. */
  int openRow(int payload) {
    return openRows[payload];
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
          case Shape.ChosenShape chosen -> null;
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
        return input.span((int) (packed >>> 32), (int) packed);
      }
    }
    int start = start(startsOf(shape), row);
    if (start < 0 && !Evaluator.isAbsent(new Place(shape, row))) {
      start = start(found.starts(), found.row());
    }
    return emptySpan(start);
  }

  private @Nullable Span emptySpan(int at) {
    return at < 0 ? null : input.span(at, at);
  }

  /** Returns the start column of the values of {@code shape}, or -1. */
  private static int startsOf(Shape shape) {
    return switch (shape) {
      case Shape.ScalarShape scalar -> -1;
      case Shape.Rows rows -> rows.starts();
      case Shape.RecordShape record -> record.starts();
      case Shape.VariantShape variant -> variant.starts();
      case Shape.IndexedShape indexed -> -1;
      case Shape.ChosenShape chosen -> -1;
      case Shape.MissingShape missing -> -1;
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

  // Starts: of a record where its first token starts, of an array or matrix where its first element
  // with input does, or where the cursor was before a value without such a token or element.

  /** Returns where the input of the value at {@code place} starts, or {@link Input#NONE}. */
  private int inputStart(Place place) {
    if (Evaluator.isAbsent(place) || isDefault(place)) {
      return Input.NONE;
    }
    if (!(place.shape() instanceof Shape.ScalarShape scalar)) {
      int start = start(startsOf(place.shape()), place.row());
      if (start >= 0) {
        return start;
      }
    } else {
      Column columnSpans = spans[scalar.column()];
      if (columnSpans != null && place.row() < columnSpans.size()) {
        return (int) (columnSpans.get(place.row()) >>> 32);
      }
    }
    // A computed value starts with its record.
    Paths.Found found = Paths.find(this, prepared.plan(), place);
    return start(found.starts(), found.row());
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
   * Starts the current record at the first token that it reads.
   *
   * @param at where a token just read starts, or {@link Input#NONE} for none
   */
  void startRecord(int at) {
    if (at >= 0 && !recordStarted) {
      recordStarted = true;
      putStart(recordStarts, recordRow, at);
    }
  }

  // Statements.

  /**
   * Reads a record, or the fields that a bare line block adds to the current one.
   *
   * @param start where the record starts if that is known already, or {@link Input#NONE}
   * @param head reads what precedes the statements of the block, or null
   */
  private void block(Plan.Block block, int row, int start, @Nullable Runnable head) {
    rows[block.depth()] = row;
    if (block.starts() < 0) {
      actions(block, row);
      return;
    }
    int outerStarts = recordStarts;
    int outerRow = recordRow;
    boolean outerStarted = recordStarted;
    beginRecord(block.starts(), row);
    startRecord(start);
    if (head != null) {
      head.run();
    }
    actions(block, row);
    leaveRecord(outerStarts, outerRow, outerStarted);
  }

  /** Returns to the record around the current one, which has read the tokens of that one too. */
  private void leaveRecord(int outerStarts, int outerRow, boolean outerStarted) {
    int start = recordStarted ? start(recordStarts, recordRow) : Input.NONE;
    recordStarts = outerStarts;
    recordRow = outerRow;
    recordStarted = outerStarted;
    startRecord(start);
  }

  private void beginRecord(int column, int row) {
    recordStarts = column;
    recordRow = row;
    recordStarted = false;
    putStart(column, row, input.position());
  }

  private void actions(Plan.Block block, int row) {
    for (Plan.Action action : block.actions()) {
      work.step();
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
        read(reader, row);
        leave(name);
      }
      case Plan.Compute(String name, Plan.Expr value, Shape shape, int recordStarts) -> {
        path.push(name);
        compute(value, shape, row);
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
        if (rejection == null && !evaluator.test(check.condition())) {
          IrisError failed = checkFailed(check);
          if (instance < 0) {
            throw new IrisException(failed);
          }
          rejection = failed;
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
      case Plan.Instances instances -> instances(instances);
    }
  }

  // Instances.

  private void instances(Plan.Instances instances) {
    Plan.Times times = instances.count();
    long count = times == null ? -1 : count(times, "the number of instances");
    strings.share();
    bigs.share();
    for (long index = 0; times == null ? another(instances.line()) : index < count; index++) {
      work.step();
      instance = index;
      InstanceKey key;
      try {
        key = instance(instances);
      } catch (IrisException e) {
        throw new IrisException(inInstance(e.error(), index));
      }
      instance = -1;
      IrisError rejected = rejection == null ? null : inInstance(rejection, index);
      rejection = null;
      Prepared.Counts prefix = instances.prefix();
      work.charge(values.length - prefix.values() + (offsets.length - prefix.offsets()));
      sink.accept(index, key, rejected, () -> take(prefix));
      clear(prefix);
    }
  }

  /** Returns whether the input has another instance, which starts with a token or a line. */
  private boolean another(@Nullable Region line) {
    if (line == null) {
      return input.nextToken() >= 0;
    }
    finishLine(line);
    return input.nextLine();
  }

  /** Reads an instance, whose record starts at its own first token, and returns its key. */
  private @Nullable InstanceKey instance(Plan.Instances instances) {
    int entry = input.position();
    beginRecord(instances.starts(), recordRow);
    actions(instances.body(), recordRow);
    if (instances.count() == null && input.position() <= entry) {
      throw new IrisException(
          new IrisError(
              ErrorCode.E_NO_PROGRESS,
              "an instance read no input",
              prepared.spec().span(instances.keyword()),
              input.span(entry, entry),
              path.toList(),
              null,
              List.of()));
    }
    Plan.Load key = instances.key();
    if (key == null) {
      return null;
    }
    long value;
    if (key.type().direct()) {
      value = evaluator.scalar(key);
    } else {
      Place place = evaluator.resolve(evaluator.place(key));
      if (!(place.shape() instanceof Shape.ScalarShape scalar)) {
        return null;
      }
      value = value(scalar.column(), place.row());
    }
    return instances.hasIntKey()
        ? new InstanceKey.IntKey(value)
        : new InstanceKey.StringKey(string(value));
  }

  /** Returns {@code error} as one of the instance at {@code index}. */
  private static IrisError inInstance(IrisError error, long index) {
    return new IrisError(
        error.code(),
        error.message(),
        error.specSpan(),
        error.inputSpan(),
        error.path(),
        index,
        error.context());
  }

  /** Takes the record of an instance with its columns, which the next one replaces. */
  private Storage take(Prepared.Counts prefix) {
    Storage record =
        new Storage(prepared.shape(), values.clone(), offsets.clone(), strings.take(), bigs.take());
    for (int k = prefix.values(); k < values.length; k++) {
      values[k] = new Column();
    }
    for (int k = prefix.offsets(); k < offsets.length; k++) {
      offsets[k] = new Column();
    }
    return record;
  }

  /** Clears what an instance stored, leaving only the values of the prefix. */
  private void clear(Prepared.Counts prefix) {
    for (int k = prefix.values(); k < values.length; k++) {
      values[k].clear();
      Column columnSpans = spans[k];
      if (columnSpans != null) {
        columnSpans.clear();
      }
      origins[k] = null;
    }
    for (int k = prefix.offsets(); k < offsets.length; k++) {
      offsets[k].clear();
      offsets[k].add(0);
    }
    for (int k = prefix.starts(); k < rowOrigins.length; k++) {
      rowOrigins[k] = null;
      if (k < starts.length) {
        Column columnStarts = starts[k];
        if (columnStarts != null) {
          columnStarts.clear();
        }
      }
    }
    Arrays.fill(payloads, prefix.payloads(), payloads.length, 0);
    strings.clear();
    bigs.clear();
    characters.clear();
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
    work.step();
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
      case Shape.ChosenShape chosen -> throw notCopied(chosen);
      case Shape.MissingShape missing -> throw notCopied(missing);
      case Shape.VariantShape variant -> {
        var stored = (Shape.VariantShape) source.shape();
        long entry = value(stored.index(), source.row());
        int selected = Shape.ChosenShape.arm(entry);
        values[variant.index()].put(row, Shape.ChosenShape.entry(selected, row));
        for (int k = 0; k < variant.arms().size(); k++) {
          Shape record = variant.arms().get(k).record();
          if (k == selected) {
            copy(new Place(stored.arms().get(k).record(), (int) entry), record, row);
          } else {
            fill(record, row);
          }
        }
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
          for (int k = 0; at < 0 && k < size; k++) {
            at = inputStart(origin(evaluator.resolve(new Place(rows.element(), first + k))));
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

  private static IllegalStateException notCopied(Shape shape) {
    return new IllegalStateException("a copy has one shape: " + shape);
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
      case Shape.ChosenShape chosen -> throw notCopied(chosen);
      case Shape.MissingShape missing -> throw notCopied(missing);
      case Shape.ScalarShape scalar -> values[scalar.column()].put(row, 0);
      case Shape.VariantShape variant -> {
        values[variant.index()].put(row, Shape.ChosenShape.entry(0, row));
        variant.arms().forEach(arm -> fill(arm.record(), row));
      }
      case Shape.RecordShape record -> record.fields().forEach(field -> fill(field, row));
      case Shape.Rows rows -> {
        offsets[rows.offsets()].put(row + 1, offset(rows.offsets(), row));
        if (rows instanceof Shape.MatrixShape matrix) {
          values[matrix.columns()].put(row, 0);
        }
      }
    }
  }

  private IrisError checkFailed(Plan.Check check) {
    List<IrisError.Witness> context = new ArrayList<>();
    Plan.Load at = check.at();
    Witnesses.Located witness =
        at == null ? witnesses.witness(check.condition(), context) : explicit(at);
    return new IrisError(
        ErrorCode.E_CHECK_FAILED,
        check.message(),
        prepared.spec().span(check.keyword()),
        witness.span(),
        witness.path(),
        null,
        context);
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
    startRecord(start);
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
    startRecord(start);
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
    work.step();
    return switch (reader) {
      case Plan.Scalar scalar -> stored(scalar, row, bounds(scalar));
      case Plan.Characters characterRow -> characters(characterRow, row);
      case Plan.Block block -> {
        block(block, row, Input.NONE, null);
        yield start(block.starts(), row);
      }
      case Plan.Line line -> line(line, row);
      case Plan.PatternLine pattern -> {
        pattern(pattern, row);
        yield start(pattern.starts(), row);
      }
      case Plan.Repeat repeat -> repeat(repeat, row);
      case Plan.KeyedRows keyed -> keyed(keyed, row);
      case Plan.Matrix matrix -> matrix(matrix, row);
      case Plan.Conditional conditional -> conditional(conditional, row);
      case Plan.Choice choice -> choice(choice, row);
    };
  }

  /** Reads {@code scalar} within {@code bounds} at {@code row} and returns where it starts. */
  private int stored(Plan.Scalar scalar, int row, Bounds bounds) {
    store(scalar, row, scalar(scalar, bounds));
    span(scalar, row, lastStart, lastEnd);
    return lastStart;
  }

  /**
   * The elements of one array, or the cells of one matrix. The first scalar element evaluates the
   * bounds of all of them, unless the index of an element can change them.
   */
  private final class Elements {
    private final Plan.Reader reader;
    private final boolean indexed;
    private @Nullable Bounds bounds;

    Elements(Plan.Reader reader, boolean indexed) {
      this.reader = reader;
      this.indexed = indexed;
    }

    /** Reads an element at {@code row} and returns where it starts, or {@link Input#NONE}. */
    int read(int row) {
      if (!(reader instanceof Plan.Scalar scalar)) {
        return Executor.this.read(reader, row);
      }
      work.step();
      return stored(scalar, row, bounds(scalar));
    }

    /** Returns the bounds of the next element, read by {@code scalar}. */
    Bounds bounds(Plan.Scalar scalar) {
      Bounds known = bounds;
      if (known == null || indexed) {
        known = Executor.this.bounds(scalar);
        bounds = known;
      }
      return known;
    }
  }

  /** Reads the record of the first branch that matches, which no failure in it undoes. */
  private int choice(Plan.Choice choice, int row) {
    int entry = input.position();
    int start;
    int end;
    if (choice.lines()) {
      startLine(choice.keyword());
      start = PatternMatcher.trimStart(bytes, input.position(), input.limit());
      end = PatternMatcher.trimEnd(bytes, start, input.limit());
    } else {
      start = input.nextToken();
      if (start < 0) {
        throw missing(choice.keyword(), "expected a token");
      }
      end = input.tokenEnd(start);
    }
    int[] candidates = candidates(choice, start, end);
    int tests = candidates == null ? choice.branches().size() : candidates.length;
    for (int test = 0; test < tests; test++) {
      int k = candidates == null ? test : candidates[test];
      Plan.Branch branch = choice.branches().get(k);
      List<Plan.Part> parts = branch.parts();
      // A match compares each byte of the item a bounded number of times.
      work.charge(1 + (long) end - start + (parts == null ? 0 : parts.size()));
      int[] slices = parts == null ? null : PatternMatcher.match(bytes, start, end, parts);
      if (parts != null && (slices == null || !PatternMatcher.spells(bytes, slices, parts))) {
        continue;
      }
      int record = nextPayload(branch.payload());
      // The entry comes first, so that a failure in the arm finds the path of its value.
      values[choice.index()].put(row, Shape.ChosenShape.entry(k, record));
      putStart(choice.starts(), row, start);
      block(
          branch.block(),
          record,
          start,
          () -> {
            if (parts != null && slices != null) {
              captures(parts, slices, record);
              input.consume(choice.lines() ? input.limit() : end);
              if (choice.lines()) {
                input.endLine();
              }
            } else if (choice.lines()) {
              input.releaseLine();
            } else {
              input.consume(entry);
            }
          });
      return start;
    }
    throw inputError(
        ErrorCode.E_STRUCTURE_UNKNOWN,
        "no branch of the choice matches",
        choice.keyword(),
        start,
        end);
  }

  /**
   * Returns the numbers of the branches that can match the item from {@code start} up to {@code
   * end}, in order: those whose leading text it starts with. Returns null if a read tries each
   * branch.
   */
  private int @Nullable [] candidates(Plan.Choice choice, int start, int end) {
    Prefixes leading = choice.leading();
    if (leading == null) {
      return null;
    }
    var candidates = IntStream.builder();
    work.charge(1 + leading.walk(bytes, start, end, (place, textEnd) -> candidates.add(place)));
    return candidates.build().sorted().toArray();
  }

  private int conditional(Plan.Conditional conditional, int row) {
    boolean holds = evaluator.test(conditional.condition());
    int payload = nextPayload(holds ? conditional.thenPayload() : conditional.otherwisePayload());
    // The entry comes first, so that a check inside the reader finds the path of its value.
    values[conditional.index()].put(row, Shape.ChosenShape.entry(holds ? 0 : 1, payload));
    return read(holds ? conditional.then() : conditional.otherwise(), payload);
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

  /** Returns the next row of the columns of the reader that counts {@code payload}. */
  int nextPayload(int payload) {
    return payloads[payload]++;
  }

  /** Returns the number of values stored by the section arm that counts {@code payload}. */
  int payloads(int payload) {
    return payloads[payload];
  }

  /** Opens {@code slot} of the array at {@code row} of the keyed reader of {@code payload}. */
  void open(int payload, long slot, int row) {
    openSlots[payload] = slot;
    openRows[payload] = row;
  }

  /** The bounds of a number, if it has them, and what is subtracted from it, all evaluated. */
  private record Bounds(long low, long high, long subtract) {
    static final Bounds NONE = new Bounds(0, 0, 0);
  }

  private Bounds bounds(Plan.Scalar scalar) {
    Plan.Range range = scalar.range();
    Plan.Adjustment adjustment = scalar.adjustment();
    if (range == null && adjustment == null) {
      return Bounds.NONE;
    }
    Plan.Expr low = range == null ? null : range.low();
    Plan.Expr high = range == null ? null : range.high();
    return new Bounds(
        low == null ? 0 : evaluator.scalar(low),
        high == null ? 0 : evaluator.scalar(high),
        adjustment == null ? 0 : evaluator.scalar(adjustment.amount()));
  }

  /** Reads a scalar from the input at the cursor and returns its value. */
  long scalar(Plan.Scalar scalar) {
    return scalar(scalar, bounds(scalar));
  }

  private long scalar(Plan.Scalar scalar, Bounds bounds) {
    return switch (scalar.kind()) {
      case INT, BIGINT, FLOAT, DECIMAL, WORD, CHOICE, INDEX -> {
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

  /** Reads the whole bounded line as the array of its characters at {@code row}. */
  private int characters(Plan.Characters reader, int row) {
    Plan.Scalar element = reader.element();
    Map<String, Long> alphabet = element.words();
    Column ends = offsets[reader.offsets()];
    int base = (int) ends.get(row);
    int start = input.position();
    int end = input.limit();
    putStart(reader.starts(), row, start);
    int count = 0;
    int at = start;
    while (at < end) {
      work.step();
      int next = at + Utf8.sequenceLength(bytes, at, end);
      String character = text(at, next);
      Long value =
          alphabet == null
              ? characters.computeIfAbsent(character, strings::add)
              : alphabet.get(character);
      if (value == null) {
        path.push(count);
        throw inputError(
            ErrorCode.E_INPUT_SYMBOL,
            "the character is not in the alphabet",
            element.region(),
            at,
            next);
      }
      startRecord(at);
      store(element, base + count, value);
      span(element, base + count, at, next);
      count++;
      at = next;
    }
    input.consume(end);
    ends.add((long) base + count);
    return start;
  }

  /** Returns the value of the input from {@code start} up to {@code end}: a token or a capture. */
  private long convert(Plan.Scalar scalar, Bounds bounds, int start, int end) {
    return switch (scalar.kind()) {
      case INT -> finish(scalar, bounds, parseInt(scalar.region(), start, end), start, end);
      case BIGINT -> finish(scalar, bounds, parseBig(scalar.region(), start, end), start, end);
      case FLOAT -> finish(scalar, bounds, parseFloat(scalar.region(), start, end), start, end);
      case DECIMAL -> finish(scalar, bounds, parseDecimal(scalar, start, end), start, end);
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
    startRecord(start);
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
    return switch (scalar.kind()) {
      case INT, BIGINT -> "an int";
      case FLOAT -> "a float";
      case DECIMAL -> "a decimal";
      case WORD, REST, RAW, CHOICE, INDEX -> "a word";
    };
  }

  private String text(int start, int end) {
    return new String(bytes, start, end - start, StandardCharsets.UTF_8);
  }

  private long intern(int start, int end) {
    return strings.add(text(start, end));
  }

  /** Parses the int token from {@code start} up to {@code end}, which {@code region} reads. */
  long parseInt(Region region, int start, int end) {
    int digits = bytes[start] == '+' || bytes[start] == '-' ? start + 1 : start;
    if (digits == end) {
      throw badToken("an int", region, start, end);
    }
    long value = 0;
    boolean negative = bytes[start] == '-';
    boolean overflow = false;
    for (int k = digits; k < end; k++) {
      int digit = bytes[k] - '0';
      if (digit < 0 || digit > 9) {
        throw badToken("an int", region, start, end);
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

  /** Parses the int token from {@code start} up to {@code end} into the pool of big integers. */
  private long parseBig(Region region, int start, int end) {
    if (!Numbers.isInteger(bytes, start, end)) {
      throw badToken("an int", region, start, end);
    }
    work.chargeConversion(end - start);
    return intern(BigIntegers.parse(text(start, end)));
  }

  /** Parses the float token from {@code start} up to {@code end} into the bits of the number. */
  private long parseFloat(Region region, int start, int end) {
    if (!Numbers.isNumber(bytes, start, end, /* exponent= */ true)) {
      throw badToken("a float", region, start, end);
    }
    double value = Double.parseDouble(text(start, end));
    if (Double.isInfinite(value)) {
      throw inputError(ErrorCode.E_INPUT_OVERFLOW, "the float is too large", region, start, end);
    }
    return Double.doubleToRawLongBits(value);
  }

  /** Parses the decimal token from {@code start} up to {@code end} into units of its last place. */
  private long parseDecimal(Plan.Scalar scalar, int start, int end) {
    if (!Numbers.isNumber(bytes, start, end, /* exponent= */ false)) {
      throw badToken("a decimal without an exponent", scalar.region(), start, end);
    }
    OptionalLong units = Numbers.units(bytes, start, end, scalar.places());
    if (units.isEmpty()) {
      throw inputError(
          ErrorCode.E_INPUT_OVERFLOW,
          "the decimal is no signed 64-bit integer with " + scalar.places() + " decimal places",
          scalar.region(),
          start,
          end);
    }
    return units.getAsLong();
  }

  /** Checks a converted number against its bounds and applies its adjustment. */
  private long finish(Plan.Scalar scalar, Bounds bounds, long value, int start, int end) {
    if (!admits(scalar, bounds, value)) {
      throw inputError(
          ErrorCode.E_INPUT_BOUNDS,
          text(start, end) + " is out of range",
          scalar.region(),
          start,
          end);
    }
    return adjust(scalar, bounds, value);
  }

  /** Returns the value of a section that does not occur, for which {@code scalar} is the reader. */
  long defaultValue(Plan.Scalar scalar, Plan.Default fallback) {
    Bounds bounds = bounds(scalar);
    if (!admits(scalar, bounds, fallback.value())) {
      throw evaluationError(
          ErrorCode.E_INPUT_BOUNDS, "the default is out of range", fallback.region());
    }
    return adjust(scalar, bounds, fallback.value());
  }

  private boolean admits(Plan.Scalar scalar, Bounds bounds, long value) {
    Plan.Range range = scalar.range();
    if (range == null) {
      return true;
    }
    if (range.low() != null) {
      int order = evaluator.compare(scalar.type(), value, bounds.low());
      if (range.lowExclusive() ? order <= 0 : order < 0) {
        return false;
      }
    }
    if (range.high() != null) {
      int order = evaluator.compare(scalar.type(), value, bounds.high());
      return range.highExclusive() ? order < 0 : order <= 0;
    }
    return true;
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

  private IrisException badToken(String expected, Region region, int start, int end) {
    return inputError(ErrorCode.E_INPUT_TOKEN, "expected " + expected, region, start, end);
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
            input.span(start, input.tokenEnd(start)),
            path.toList(),
            null,
            List.of()));
  }

  void pattern(Plan.PatternLine pattern, int row) {
    int depth = pattern.depth();
    rows[depth] = row;
    int outerStarts = recordStarts;
    int outerRow = recordRow;
    boolean outerStarted = recordStarted;
    if (pattern.starts() >= 0) {
      // A record without captures starts at the cursor before the line is entered.
      beginRecord(pattern.starts(), row);
    }
    startLine(pattern.keyword());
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
    captures(pattern.parts(), slices, row);
    if (pattern.starts() >= 0) {
      leaveRecord(outerStarts, outerRow, outerStarted);
    }
    input.consume(input.limit());
    input.endLine();
  }

  /** Converts the captures of a matched pattern from left to right into row {@code row}. */
  private void captures(List<Plan.Part> parts, int[] slices, int row) {
    int capture = 0;
    for (Plan.Part part : parts) {
      if (part instanceof Plan.Capture(String name, Plan.Scalar scalar, byte[] delimiter)) {
        int sliceStart = slices[capture++];
        int sliceEnd = slices[capture++];
        enter(name);
        store(scalar, row, convert(scalar, bounds(scalar), sliceStart, sliceEnd));
        span(scalar, row, sliceStart, sliceEnd);
        startRecord(sliceStart);
        leave(name);
      }
    }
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
            if (read < 0) {
              throw inputError(
                  ErrorCode.E_INPUT_BOUNDS,
                  "the count " + read + " is negative",
                  scalar.region(),
                  lastStart,
                  lastEnd);
            }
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

  /** Reads records in the order of the input into the slots that their keys name. */
  private int keyed(Plan.KeyedRows keyed, int row) {
    int entry = input.position();
    long count = count(keyed.count(), "the count");
    Plan.Scalar key = (Plan.Scalar) keyed.key().reader();
    int first = payloads(keyed.payload());
    // The slot of each record. Nothing is sized from the count before the records are read.
    Column slots = new Column();
    long next = 0;
    Set<Long> later = new HashSet<>();
    for (long k = 0; k < count; k++) {
      work.step();
      startLine(keyed.line());
      int record = nextPayload(keyed.payload());
      long value = scalar(key);
      int start = lastStart;
      store(key, record, value, lastSpan());
      long slot = value - keyed.base();
      boolean known = value >= keyed.base() && slot < count;
      if (!known || slot < next || !later.add(slot)) {
        throw inputError(
            ErrorCode.E_STRUCTURE_KEY,
            known ? "the key occurs again" : "the key is outside the keyed rows",
            keyed.keyword(),
            start,
            lastEnd);
      }
      if (slot == next) {
        later.remove(slot);
        next++;
      }
      slots.add(slot);
      open(keyed.payload(), slot, row);
      path.push(slot);
      block(keyed.rest(), record, start, null);
      path.pop();
      endLine(keyed.line());
    }
    Column index = values[keyed.index()];
    Column ends = offsets[keyed.offsets()];
    int base = (int) ends.get(row);
    work.charge(count);
    for (int k = 0; k < count; k++) {
      index.add(-1);
    }
    for (int k = 0; k < count; k++) {
      index.put(base + (int) slots.get(k), first + k);
    }
    ends.add(base + count);
    int start = count == 0 ? Input.NONE : start(keyed.rest().starts(), (int) index.get(base));
    putStart(keyed.starts(), row, start < 0 ? entry : start);
    return start(keyed.starts(), row);
  }

  private int matrix(Plan.Matrix matrix, int row) {
    Shape.MatrixShape shape = matrix.shape();
    int start = input.position();
    long rowCount = count(matrix.rows(), "the number of rows");
    long columns = count(matrix.columns(), "the number of columns");
    Plan.Packed packed = matrix.packed();
    Ast.CellOrder order =
        packed == null ? Ast.CellOrder.FULL : cellOrder(packed, rowCount, columns);
    Cells cells = order.full() ? null : cells(matrix, order, columns);
    values[shape.columns()].put(row, columns);
    Column rowEnds = offsets[shape.offsets()];
    Column cellEnds = offsets[shape.element().offsets()];
    int firstRow = (int) rowEnds.get(row);
    int firstCell = (int) cellEnds.get(firstRow);
    Elements cellReader = new Elements(matrix.cell(), false);
    for (long k = 0; k < rowCount; k++) {
      int matrixRow = rowOf(firstRow, k);
      path.push(k);
      if (cells == null) {
        matrixRow(matrix, cellReader, columns, matrixRow, start);
      } else {
        packedRow(matrix, cells, (int) k, matrixRow, start);
      }
      path.pop();
    }
    rowEnds.add(firstRow + rowCount);
    if ((int) cellEnds.get(firstRow + (int) rowCount) > firstCell) {
      start = start(shape.element().starts(), firstRow);
    }
    putStart(shape.starts(), row, start);
    return start;
  }

  /** Returns the cell order that the word of {@code packed} names for a matrix of that size. */
  private Ast.CellOrder cellOrder(Plan.Packed packed, long rows, long columns) {
    String word = string(evaluator.scalar(packed.word()));
    Ast.CellOrder order = packed.orders().get(word);
    if (order == null) {
      throw new IllegalStateException("no layout named " + word);
    }
    if (!order.full() && rows != columns) {
      throw evaluationError(
          ErrorCode.E_EVAL_LAYOUT,
          "a packed layout needs a square matrix, not " + rows + " by " + columns,
          packed.keyword());
    }
    return order;
  }

  /**
   * The cells of one triangle of a square matrix, in the order of the input.
   *
   * @param order the order, which is not full
   * @param size the number of rows and columns
   * @param values the values of the cells
   * @param spans their input spans
   */
  private record Cells(Ast.CellOrder order, long size, Column values, Column spans) {
    /** Returns whether each run of cells, a row or a column, starts at the border. */
    static boolean growing(Ast.CellOrder order) {
      return order.lower() == order.byRows();
    }

    /** Returns the index of the cell at row {@code i} and column {@code j} or its mirror image. */
    int indexOf(long i, long j) {
      long low = Math.min(i, j);
      long high = Math.max(i, j);
      long offDiagonal = order.diagonal() ? 0 : 1;
      long before =
          growing(order)
              ? high * (high + 1) / 2 - offDiagonal * high + low
              : low * size - low * (low - 1) / 2 - offDiagonal * low + high - low - offDiagonal;
      return (int) before;
    }
  }

  /** Reads the cells of a packed matrix with {@code size} rows and columns. */
  private Cells cells(Plan.Matrix matrix, Ast.CellOrder order, long size) {
    Cells cells = new Cells(order, size, new Column(), new Column());
    boolean growing = Cells.growing(order);
    int offDiagonal = order.diagonal() ? 0 : 1;
    Elements read = new Elements(matrix.cell(), false);
    for (long outer = 0; outer < size; outer++) {
      work.step();
      long end = growing ? outer + 1 - offDiagonal : size;
      for (long inner = growing ? 0 : outer + offDiagonal; inner < end; inner++) {
        path.push(order.byRows() ? outer : inner);
        path.push(order.byRows() ? inner : outer);
        cells.values().add(scalar(matrix.cell(), read.bounds(matrix.cell())));
        cells.spans().add(lastSpan());
        path.pop();
        path.pop();
      }
    }
    return cells;
  }

  /** Stores row {@code index} of a packed matrix entered at {@code entry} at {@code row}. */
  private void packedRow(Plan.Matrix matrix, Cells cells, int index, int row, int entry) {
    work.step();
    Shape.ArrayShape shape = matrix.shape().element();
    int base = offset(shape.offsets(), row);
    int start = Input.NONE;
    work.charge(cells.size());
    for (int k = 0; k < cells.size(); k++) {
      int at = rowOf(base, k);
      if (k == index && !cells.order().diagonal()) {
        // Zero as an int, as the bits of a float and as the first big integer of the pool.
        store(matrix.cell(), at, 0, NO_SPAN);
        continue;
      }
      int cell = cells.indexOf(index, k);
      long span = cells.spans().get(cell);
      store(matrix.cell(), at, cells.values().get(cell), span);
      if (start < 0) {
        start = (int) (span >>> 32);
      }
    }
    putStart(shape.starts(), row, start < 0 ? entry : start);
    offsets[shape.offsets()].add(base + cells.size());
  }

  /**
   * Reads row {@code row} of a matrix entered at {@code entry}, whose cells {@code cells} reads.
   */
  private void matrixRow(Plan.Matrix matrix, Elements cells, long columns, int row, int entry) {
    work.step();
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
      int start = cells.read(rowOf(base, k));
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
      throw new ResourceStopException("a column of the result is full");
    }
    return base + (int) index;
  }

  /** Reads {@code count} elements, which is not negative. */
  private int elements(Plan.Repeat repeat, long count, int base) {
    Elements elements = new Elements(repeat.element(), repeat.index() >= 0);
    for (long k = 0; k < count; k++) {
      element(repeat, elements, k, base);
    }
    return (int) count;
  }

  private void element(Plan.Repeat repeat, Elements elements, long index, int base) {
    work.step();
    int row = rowOf(base, index);
    path.push(index);
    if (repeat.index() >= 0) {
      evaluator.set(repeat.index(), index);
    }
    int start = elements.read(row);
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
    Elements elements = new Elements(repeat.element(), repeat.index() >= 0);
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
      int start = elements.read(base + count);
      if (count == 0) {
        startArray(repeat, start);
      }
      if (input.position() <= entry) {
        throw new IrisException(
            new IrisError(
                ErrorCode.E_NO_PROGRESS,
                "an element of the open repetition read nothing",
                prepared.spec().span(open.brackets()),
                input.span(entry, entry),
                path.toList(),
                null,
                List.of()));
      }
      path.pop();
      count++;
    }
  }

  private int untilBlank(Plan.Repeat repeat, Plan.UntilBlank until, int base) {
    Elements elements = new Elements(repeat.element(), repeat.index() >= 0);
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
                input.span(at, at),
                path.toList(),
                null,
                List.of()));
      }
      if (input.blankLine()) {
        input.skipLine();
        return count;
      }
      element(repeat, elements, count, base);
      count++;
    }
  }

  private int untilSentinel(Plan.Repeat repeat, Plan.UntilSentinel until, int base) {
    Plan.Scalar scalar = (Plan.Scalar) repeat.element();
    Elements elements = new Elements(scalar, repeat.index() >= 0);
    int count = 0;
    while (true) {
      work.step();
      path.push(count);
      Bounds bounds = until.text() == null ? elements.bounds(scalar) : null;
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
        long parsed =
            scalar.kind() == Plan.ScalarKind.BIGINT
                ? parseBig(scalar.region(), start, end)
                : parseInt(scalar.region(), start, end);
        sentinel = evaluator.compare(scalar.type(), parsed, until.value()) == 0;
        value = sentinel || bounds == null ? parsed : finish(scalar, bounds, parsed, start, end);
      }
      input.consume(end);
      if (sentinel) {
        path.pop();
        return count;
      }
      if (count == 0) {
        startArray(repeat, start);
      }
      startRecord(start);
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
            input.span(start, end),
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
              input.span(start, input.tokenEnd(start)),
              List.of(),
              null,
              List.of()));
    }
    input.checkRest();
  }
}
