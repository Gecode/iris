package dev.gecode.iris.bench;

import static java.nio.charset.StandardCharsets.UTF_8;

import com.sun.management.OperatingSystemMXBean;
import com.sun.management.ThreadMXBean;
import dev.gecode.iris.Catalog;
import dev.gecode.iris.CatalogEntry;
import dev.gecode.iris.Data;
import dev.gecode.iris.InstanceKey;
import dev.gecode.iris.Instances;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value.ArrayValue;
import dev.gecode.iris.Value.RecordValue;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.Iris;
import java.io.IOException;
import java.lang.management.ManagementFactory;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.function.Supplier;

/**
 * The phases that {@code scripts/reader-benchmark.py} measures, one per process.
 *
 * <p>{@code SPEC INPUT OPERATION PHASE MODE}, where MODE is {@code print}, {@code once}, {@code
 * count} or the number of samples, writes the document of the phase or one line of JSON. The
 * programs of the other languages take the same arguments.
 *
 * <p>The library reads on a thread of its own, so CPU time and allocations are those of the whole
 * process: the CPU time includes the garbage collector and the compiler of the JVM.
 */
public final class ReaderPhases {
  /** The least time of one sample, which repeats a short operation, in nanoseconds. */
  private static final long SAMPLE = 20_000_000;

  /** How long a phase runs before its samples, so that the JVM has compiled it, in nanoseconds. */
  private static final long WARM_UP = 2_000_000_000;

  private static final IntField<List<long[]>> CLAUSES = Iris.int2("clauses");
  private static final IntField<long[]> COUNT = Iris.int1("jobs.count");
  private static final IntField<List<long[]>> MACHINE = Iris.int2("jobs.steps.machine");
  private static final IntField<List<long[]>> DURATION = Iris.int2("jobs.steps.duration");

  /** What the last operation gave, which a compiler must assume that another thread reads. */
  private static volatile Object produced = "nothing";

  private ReaderPhases() {}

  /**
   * Runs one phase.
   *
   * @param args the arguments that the class describes
   * @throws IOException if a file cannot be read
   */
  public static void main(String[] args) throws IOException {
    if (args.length != 5) {
      throw new IllegalArgumentException(
          "usage: SPEC INPUT OPERATION PHASE print|once|count|SAMPLES");
    }
    System.out.print(
        run(
            Files.readAllBytes(Path.of(args[0])),
            Files.readAllBytes(Path.of(args[1])),
            args[2],
            args[3],
            args[4]));
  }

  /** Returns what the program writes for one phase. */
  static String run(byte[] source, byte[] input, String operation, String phase, String mode) {
    if (phase.equals("idle")) {
      return "{\"phase\":\"idle\"}\n";
    }
    Supplier<Object> work = work(source, input, operation, phase);
    return switch (mode) {
      case "print" -> {
        String text = shown(work.get());
        yield text.endsWith("\n") ? text : text + "\n";
      }
      case "once" -> {
        produced = work.get();
        yield "{\"phase\":\"" + phase + "\"}\n";
      }
      case "count" -> count(phase, work);
      default -> measure(phase, Integer.parseInt(mode), work);
    };
  }

  private static String shown(Object result) {
    return switch (result) {
      case Spec _ -> "prepared";
      case String text -> text;
      case Long sum -> sum.toString();
      default -> Long.toString(columns(result));
    };
  }

  private static Supplier<Object> work(
      byte[] source, byte[] input, String operation, String phase) {
    if (phase.equals("prepare")) {
      return () -> Spec.parse(source, "spec");
    }
    Spec spec = Spec.parse(source, "spec");
    if (phase.equals("read")) {
      return () -> read(spec, input, operation);
    }
    if (phase.equals("error")) {
      return () -> {
        try {
          read(spec, input, operation);
        } catch (IrisException failure) {
          return failure.error().toJson();
        }
        throw new IllegalStateException("the input has no error");
      };
    }
    Object output = read(spec, input, operation);
    return switch (phase) {
      case "column" -> () -> columns(output);
      case "handles" -> () -> handles(output);
      case "json" -> () -> json(output);
      case "dzn" -> () -> ((Data) output).toDzn();
      default -> throw new IllegalArgumentException("unknown phase " + phase);
    };
  }

  private static Object read(Spec spec, byte[] input, String operation) {
    if (operation.startsWith("select:")) {
      long index = Long.parseLong(operation.substring("select:".length()));
      return spec.read(input, "input", Selector.index(index));
    }
    return switch (operation) {
      case "dimacs", "jobs" -> spec.read(input, "input");
      case "catalog" -> spec.catalog(input, "input");
      case "read_all" -> spec.readAll(input, "input");
      default -> throw new IllegalArgumentException("unknown operation " + operation);
    };
  }

  /** Returns the sum of every integer and byte of the result, one value at a time from views. */
  private static long columns(Object output) {
    return switch (output) {
      case Data data -> columns(data);
      case Instances instances -> {
        long sum = 0;
        for (Data data : instances) {
          sum += columns(data);
        }
        yield sum;
      }
      case Catalog catalog -> {
        long sum = 0;
        for (CatalogEntry entry : catalog) {
          if (!(entry.key() instanceof InstanceKey.StringKey(String key))) {
            throw new IllegalStateException("the instances have string keys");
          }
          sum += bytes(key);
        }
        yield sum;
      }
      default -> throw new IllegalStateException("no result of a read");
    };
  }

  private static long columns(Data data) {
    RecordValue root = data.root();
    List<String> names = root.names();
    if (names.contains("clauses")) {
      return root.getLong("vars") + rows(root.getArray("clauses"));
    }
    if (names.contains("jobs")) {
      ArrayValue jobs = root.getArray("jobs");
      return sum(jobs.project("count"))
          + rows(jobs.project("steps", "machine"))
          + rows(jobs.project("steps", "duration"));
    }
    return bytes(root.getString("name")) + sum(root.getArray("values"));
  }

  private static long rows(ArrayValue rows) {
    long sum = 0;
    int size = rows.size();
    for (int i = 0; i < size; i++) {
      sum += sum(rows.getArray(i));
    }
    return sum;
  }

  private static long sum(ArrayValue values) {
    long sum = 0;
    int size = values.size();
    for (int i = 0; i < size; i++) {
      sum += values.getLong(i);
    }
    return sum;
  }

  /** Returns the sum of {@link #columns} through typed handles, which copy each row. */
  private static long handles(Object output) {
    Data data = (Data) output;
    if (data.root().names().contains("clauses")) {
      return data.root().getLong("vars") + sum(data.get(CLAUSES));
    }
    return sum(data.get(COUNT)) + sum(data.get(MACHINE)) + sum(data.get(DURATION));
  }

  private static long sum(List<long[]> rows) {
    long sum = 0;
    for (long[] row : rows) {
      sum += sum(row);
    }
    return sum;
  }

  private static long sum(long[] values) {
    long sum = 0;
    for (long value : values) {
      sum += value;
    }
    return sum;
  }

  private static long bytes(String text) {
    long sum = 0;
    for (byte value : text.getBytes(UTF_8)) {
      sum += value & 0xff;
    }
    return sum;
  }

  private static String json(Object output) {
    return switch (output) {
      case Data data -> data.toJson();
      case Catalog catalog -> catalog.toJson();
      case Instances instances -> instances.toJson();
      default -> throw new IllegalStateException("no result of a read");
    };
  }

  /**
   * Returns the bytes that one operation allocates, and those that its result keeps. The JVM counts
   * no allocations, and what a phase holds at its peak depends on when the collector runs.
   */
  private static String count(String phase, Supplier<Object> work) {
    var threads = (ThreadMXBean) ManagementFactory.getThreadMXBean();
    // Once before, so that classes and memory kept for the process are not counted.
    produced = work.get();
    produced = "nothing";
    long held = held();
    long allocated = threads.getTotalThreadAllocatedBytes();
    produced = work.get();
    allocated = threads.getTotalThreadAllocatedBytes() - allocated;
    long kept = held() - held;
    return "{\"phase\":\""
        + phase
        + "\",\"allocations\":{\"bytes\":"
        + allocated
        + ",\"retained_bytes\":"
        + kept
        + "}}\n";
  }

  private static long held() {
    for (int i = 0; i < 3; i++) {
      System.gc();
    }
    return ManagementFactory.getMemoryMXBean().getHeapMemoryUsage().getUsed();
  }

  /** Times {@code samples} samples of one or more operations each, on a compiled phase. */
  private static String measure(String phase, int samples, Supplier<Object> work) {
    long start = System.nanoTime();
    long once = Long.MAX_VALUE;
    do {
      long before = System.nanoTime();
      produced = work.get();
      once = Math.min(once, Math.max(1, System.nanoTime() - before));
    } while (System.nanoTime() - start < WARM_UP);
    int iterations = Math.clamp(Math.ceilDiv(SAMPLE, once), 1, 1000);
    var system = (OperatingSystemMXBean) ManagementFactory.getOperatingSystemMXBean();
    var wall = new StringBuilder();
    var cpu = new StringBuilder();
    for (int sample = 0; sample < samples; sample++) {
      long cpuStart = system.getProcessCpuTime();
      long wallStart = System.nanoTime();
      for (int i = 0; i < iterations; i++) {
        produced = work.get();
      }
      long wallEnd = System.nanoTime();
      long cpuEnd = system.getProcessCpuTime();
      String separator = sample == 0 ? "" : ",";
      wall.append(separator).append((wallEnd - wallStart) / (double) iterations);
      cpu.append(separator).append((cpuEnd - cpuStart) / (double) iterations);
    }
    return "{\"phase\":\""
        + phase
        + "\",\"iterations\":"
        + iterations
        + ",\"wall_ns\":["
        + wall
        + "],\"cpu_ns\":["
        + cpu
        + "]}\n";
  }
}
