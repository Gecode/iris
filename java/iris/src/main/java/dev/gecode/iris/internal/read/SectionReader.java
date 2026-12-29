package dev.gecode.iris.internal.read;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Prefixes;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * Reads one {@code sections} statement: it takes each line to the terminator or to the arm whose
 * label the line starts with, and completes the fields when the sections close.
 *
 * <p>A section that occurs once is stored at the row of its record as it is read. The values of the
 * other arms are appended to columns of their own, and the close stores the rows of those of this
 * record.
 */
final class SectionReader {
  private final Executor executor;
  private final Work work;
  private final Input input;
  private final PathStack path;
  private final Evaluator evaluator;
  private final Plan.Sections sections;

  /** The row of the record. */
  private final int row;

  private final byte[] bytes;

  /** What each arm has read. */
  private final Progress[] progress;

  /** Where the cursor was before the first section. */
  private final int entry;

  SectionReader(
      Executor executor,
      Input input,
      PathStack path,
      Evaluator evaluator,
      Plan.Sections sections,
      int row) {
    this.executor = executor;
    this.work = executor.work();
    this.input = input;
    this.path = path;
    this.evaluator = evaluator;
    this.sections = sections;
    this.row = row;
    this.bytes = input.text().bytes();
    this.progress = new Progress[sections.arms().size()];
    Arrays.setAll(progress, k -> new Progress());
    this.entry = input.position();
  }

  /** What one arm has read. */
  private static final class Progress {
    /** The number of its sections so far. */
    int count;

    /** Whether an arm with a default has its value. */
    boolean settled;

    /** Where its value starts: that of the first section, or of the first key. */
    int start = Input.NONE;

    /** The keys of a keyed arm, once its range is evaluated. */
    @Nullable Keys keys;
  }

  /** The keys that a keyed arm has read. */
  private static final class Keys {
    final long low;
    final long high;

    /** For each key the row of its payload, or with a default the entry of its scalar below. */
    final Map<Long, Integer> rows = new HashMap<>();

    /** The scalars of an arm with a default, and their spans, in the order of the input. */
    final Column scalars = new Column();

    final Column spans = new Column();

    Keys(long low, long high) {
      this.low = low;
      this.high = high;
    }
  }

  /** A line that starts with a label of an arm, which ends at {@code end}. */
  private record Header(int arm, Plan.Label label, int start, int end) {}

  /** The labels that a line starts with, of which one is its header. */
  private final class Matches implements Prefixes.Found {
    private final int lineEnd;

    /** The place of the label that is the whole line, of an arm that reads after it, or -1. */
    private int after = -1;

    /** The place of the first other label, or -1, and where it ends. */
    private int inline = -1;

    private int inlineEnd;

    Matches(int lineEnd) {
      this.lineEnd = lineEnd;
    }

    @Override
    public void text(int place, int end) {
      Plan.Header header = sections.headers().labels().get(place);
      if (sections.arms().get(header.arm()).after()) {
        if (end == lineEnd) {
          after = place;
        }
      } else if ((inline < 0 || place < inline) && ends(header.label().text(), end)) {
        inline = place;
        inlineEnd = end;
      }
    }

    /** Returns whether {@code label} ends at a colon or token boundary, which is at {@code at}. */
    private boolean ends(byte[] label, int at) {
      return (label.length > 0 && label[label.length - 1] == ':')
          || at == lineEnd
          || bytes[at] == ':'
          || input.tokenEnd(at) == at;
    }
  }

  void read() {
    Plan.Terminator terminator = sections.terminator();
    while (true) {
      work.step();
      executor.finishLine(sections.keyword());
      if (!input.nextLine()) {
        if (terminator != null) {
          throw executor.missingAt(
              ErrorCode.E_STRUCTURE_TERMINATOR,
              sections.until(),
              "expected the line that ends the sections");
        }
        close(input.position(), input.position());
        return;
      }
      int contentEnd = input.contentEnd(input.position());
      int start = PatternMatcher.trimStart(bytes, input.position(), contentEnd);
      int end = PatternMatcher.trimEnd(bytes, start, contentEnd);
      if (terminator != null && commits(terminator.word(), start, end)) {
        close(start, end);
        executor.pattern(terminator.line(), row);
        return;
      }
      Header header = header(start, end);
      if (header != null) {
        section(header);
      } else if (sections.skipOther()) {
        input.skipLine();
      } else {
        throw executor.inputError(
            ErrorCode.E_STRUCTURE_UNKNOWN,
            "the line starts with no label of a section",
            sections.keyword(),
            start,
            input.tokenEnd(start));
      }
    }
  }

  /** Returns whether a line starts with {@code word}, or with an int if it is null. */
  private boolean commits(byte @Nullable [] word, int start, int end) {
    int tokenEnd = Math.min(end, input.tokenEnd(start));
    if (word != null) {
      int wordEnd = start;
      while (wordEnd < tokenEnd && bytes[wordEnd] != ':') {
        wordEnd++;
      }
      return Arrays.equals(bytes, start, wordEnd, word, 0, word.length);
    }
    int at = start;
    if (at < tokenEnd && (bytes[at] == '+' || bytes[at] == '-')) {
      at++;
    }
    int digits = at;
    while (at < tokenEnd && bytes[at] >= '0' && bytes[at] <= '9') {
      at++;
    }
    return at > digits && at == tokenEnd;
  }

  /**
   * Returns the label that a line starts with, or null. The label of an arm that reads the lines
   * after it must be the whole line, and then wins over one that the line continues.
   */
  private @Nullable Header header(int start, int end) {
    var matches = new Matches(end);
    work.charge(1 + sections.headers().texts().walk(bytes, start, end, matches));
    boolean whole = matches.after >= 0;
    int place = whole ? matches.after : matches.inline;
    if (place < 0) {
      return null;
    }
    Plan.Header header = sections.headers().labels().get(place);
    return new Header(header.arm(), header.label(), start, whole ? end : matches.inlineEnd);
  }

  /** Reads the section that {@code header} starts. */
  private void section(Header header) {
    Plan.Arm arm = sections.arms().get(header.arm());
    Progress read = progress[header.arm()];
    boolean repeated =
        switch (arm.occurrence()) {
          case Plan.Required required -> read.count > 0;
          case Plan.Optional optional -> read.count > 0;
          case Plan.Default fallback -> read.settled;
          case Plan.Many many -> false;
          case Plan.Keyed keyed -> false;
        };
    if (repeated) {
      throw headerError(
          arm, header, ErrorCode.E_STRUCTURE_REPEATED, "the section occurs more than once");
    }
    for (int earlier : arm.prerequisites()) {
      Plan.Arm needed = sections.arms().get(earlier);
      if (needed.occurrence() instanceof Plan.Default fallback) {
        settle(needed, progress[earlier], fallback);
      } else if (progress[earlier].count == 0) {
        throw headerError(
            arm,
            header,
            ErrorCode.E_STRUCTURE_ORDER,
            "the section needs the section '" + needed.name() + "' before it");
      }
    }
    executor.enter(arm.name());
    if (arm.after()) {
      input.skipLine();
    } else {
      input.startLine();
      input.consume(header.end());
    }
    payload(arm, read);
    if (!arm.after()) {
      executor.endLine(header.label().region());
    }
    executor.leave(arm.name());
    read.count++;
    read.settled = true;
  }

  private IrisException headerError(Plan.Arm arm, Header header, ErrorCode code, String message) {
    executor.enter(arm.name());
    return executor.inputError(
        code, message, header.label().region(), header.start(), header.end());
  }

  private void payload(Plan.Arm arm, Progress read) {
    int start;
    switch (arm.occurrence()) {
      case Plan.Keyed keyed -> {
        keyed(arm, keyed, read);
        return;
      }
      case Plan.Many many when arm.name() != null -> {
        path.push(read.count);
        start = executor.read(arm.reader(), executor.nextPayload(arm.payload()));
        path.pop();
      }
      case Plan.Optional optional when arm.name() != null -> {
        int payload = executor.nextPayload(arm.payload());
        executor.column(optional.index()).put(row, payload);
        start = executor.read(arm.reader(), payload);
      }
      default ->
          start =
              executor.read(
                  arm.reader(), arm.payload() < 0 ? row : executor.nextPayload(arm.payload()));
    }
    if (read.count == 0) {
      read.start = start;
    }
  }

  private void keyed(Plan.Arm arm, Plan.Keyed keyed, Progress read) {
    Keys keys = keys(keyed, read);
    int start = input.nextToken();
    if (start < 0) {
      throw executor.missing(keyed.keyword(), "expected a key");
    }
    int end = input.tokenEnd(start);
    long key = executor.parseInt(keyed.keyword(), start, end);
    if (key < keys.low || key > keys.high || keys.rows.containsKey(key)) {
      throw executor.inputError(
          ErrorCode.E_STRUCTURE_KEY,
          keys.rows.containsKey(key)
              ? "the key " + key + " occurs more than once"
              : "the key " + key + " is out of range",
          keyed.keyword(),
          start,
          end);
    }
    input.consume(end);
    long slot = key - keys.low;
    path.push(slot);
    int payload;
    int payloadStart;
    if (keyed.fallback() == null) {
      payload = executor.nextPayload(arm.payload());
      executor.open(arm.payload(), slot, row);
      payloadStart = executor.read(arm.reader(), payload);
    } else {
      payload = keys.scalars.size();
      keys.scalars.add(executor.scalar((Plan.Scalar) arm.reader()));
      keys.spans.add(executor.lastSpan());
      payloadStart = (int) (executor.lastSpan() >>> 32);
    }
    keys.rows.put(key, payload);
    if (slot == 0) {
      read.start = payloadStart;
    }
    path.pop();
  }

  /** Returns the keys of an arm, evaluating their range before its first section. */
  private Keys keys(Plan.Keyed keyed, Progress read) {
    Keys keys = read.keys;
    if (keys == null) {
      long low = evaluator.scalar(keyed.low());
      long high = evaluator.scalar(keyed.high());
      if (low == Long.MIN_VALUE && high == Long.MAX_VALUE) {
        throw executor.evaluationError(
            ErrorCode.E_EVAL_COUNT, "there are more than 2^64 - 1 keys", keyed.keyword());
      }
      keys = new Keys(low, high);
      read.keys = keys;
    }
    return keys;
  }

  /** Gives an arm that has read no section its default. */
  private void settle(Plan.Arm arm, Progress read, Plan.Default fallback) {
    if (read.settled) {
      return;
    }
    executor.enter(arm.name());
    var scalar = (Plan.Scalar) arm.reader();
    long value = executor.defaultValue(scalar, fallback);
    if (arm.name() != null) {
      executor.store(scalar, row, value, Executor.NO_SPAN);
    }
    executor.leave(arm.name());
    read.settled = true;
  }

  /**
   * Completes the fields in the order of the arms, so that the condition of a {@code required when}
   * arm can use those before it.
   *
   * @param start the start of the terminator line, or the end of the input
   * @param end the end of the terminator line, or the end of the input
   */
  private void close(int start, int end) {
    for (int k = 0; k < progress.length; k++) {
      work.step();
      Plan.Arm arm = sections.arms().get(k);
      Progress read = progress[k];
      boolean missing =
          switch (arm.occurrence()) {
            case Plan.Required required -> read.count == 0;
            case Plan.Optional(Plan.Expr condition, int index) ->
                read.count == 0 && condition != null && evaluator.test(condition);
            case Plan.Default fallback -> {
              settle(arm, read, fallback);
              yield false;
            }
            case Plan.Many many -> false;
            case Plan.Keyed keyed -> false;
          };
      executor.enter(arm.name());
      if (missing) {
        throw executor.inputError(
            ErrorCode.E_STRUCTURE_MISSING,
            "the section does not occur",
            arm.labels().getFirst().region(),
            start,
            end);
      }
      if (arm.occurrence() instanceof Plan.Keyed keyed) {
        Keys keys = keys(keyed, read);
        if (arm.name() != null) {
          place(arm, keyed, keys);
        }
      }
      executor.leave(arm.name());
      if (arm.name() != null) {
        executor.startRecord(finish(arm, read));
      }
    }
  }

  /** Stores the array of a keyed arm: a slot for each key of the range, in order. */
  private void place(Plan.Arm arm, Plan.Keyed keyed, Keys keys) {
    Plan.Default fallback = keyed.fallback();
    long missing =
        fallback == null ? -1 : executor.defaultValue((Plan.Scalar) arm.reader(), fallback);
    Column offsets = executor.offsets(keyed.offsets());
    int base = (int) offsets.get(row);
    long length = keys.high < keys.low ? 0 : keys.high - keys.low + 1;
    if (length != 0) {
      // Stops before it stores any slot if there are too many; a negative length is unsigned.
      Executor.rowOf(base, length < 0 ? Long.MAX_VALUE : length - 1);
    }
    for (long slot = 0; slot < length; slot++) {
      work.step();
      int element = base + (int) slot;
      Integer payload = keys.rows.get(keys.low + slot);
      if (fallback == null) {
        executor.column(keyed.index()).put(element, payload == null ? -1 : payload);
      } else if (payload == null) {
        executor.store((Plan.Scalar) arm.reader(), element, missing, Executor.NO_SPAN);
      } else {
        executor.store(
            (Plan.Scalar) arm.reader(),
            element,
            keys.scalars.get(payload),
            keys.spans.get(payload));
      }
    }
    offsets.add(base + length);
  }

  /**
   * Completes the value of a named arm.
   *
   * @return where it starts, or {@link Input#NONE}
   */
  private int finish(Plan.Arm arm, Progress read) {
    return switch (arm.occurrence()) {
      case Plan.Required required -> read.start;
      case Plan.Default fallback -> read.start;
      case Plan.Optional optional -> {
        if (read.count == 0) {
          executor.column(optional.index()).put(row, -1);
        }
        yield read.start;
      }
      case Plan.Many many -> {
        executor.offsets(many.offsets()).add(executor.payloads(arm.payload()));
        yield startArray(many.starts(), read);
      }
      case Plan.Keyed keyed -> startArray(keyed.starts(), read);
    };
  }

  /** Starts an array at its first element, or before the sections if that has no input. */
  private int startArray(int column, Progress read) {
    int start = read.start >= 0 ? read.start : entry;
    executor.putStart(column, row, start);
    return start;
  }
}
