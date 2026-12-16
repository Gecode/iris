package consumer;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.processor.IrisSpec;
import java.util.Arrays;

/** Compiles and runs the staged processor's handles and record without the processor at runtime. */
@IrisSpec("specs/numbers.iris")
public final class JavaConsumer {
  private JavaConsumer() {}

  public static void main(String[] args) {
    Data data = JavaConsumerHandles.spec.read("2 7 9");
    long count = data.get(JavaConsumerHandles.n);
    long[] values = data.get(JavaConsumerHandles.x);
    JavaConsumerData record = JavaConsumerHandles.reader.read("2 7 9");
    if (!Spec.languageVersion().equals("0.1")
        || count != 2
        || !Arrays.equals(values, new long[] {7, 9})
        || record.n() != count
        || !Arrays.equals(record.x(), values)) {
      throw new AssertionError("staged Java processor consumer returned unexpected data");
    }
    System.out.println("Java processor consumer: Iris 0.1, typed handles and record passed");
  }
}
