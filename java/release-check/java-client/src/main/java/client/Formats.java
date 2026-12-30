package client;

import static client.Checks.equal;
import static client.Checks.require;

import client.views.Qaplib;
import client.views.Wcnf;
import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import java.math.BigInteger;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/** Matrices with their shape, and WCNF: a choice, exact big integers and absent fields. */
final class Formats {
  private static final BigInteger HEAVY = BigInteger.valueOf(Long.MAX_VALUE);
  private static final BigInteger BEYOND = BigInteger.TWO.pow(64).subtract(BigInteger.ONE);

  private final Checks files;

  Formats(Checks files) {
    this.files = files;
  }

  void check() {
    matrices();
    legacy();
    current();
  }

  private void matrices() {
    Spec spec = Spec.parse(files.text("qaplib.iris"), "qaplib.iris");
    // The first row goes on over two lines.
    String input = "3\n0 1\n2\n1 0 1\n2 1 0\n0 5 6\n5 0 7\n6 7 0\n";
    Data data = spec.read(input, "three.dat");
    Value.MatrixValue flows = data.get(Qaplib.a);
    equal(3, flows.rows(), "the rows");
    equal(3L, flows.columns(), "the columns");
    equal(2L, flows.getLong(0, 2), "a cell");
    equal(new long[] {1, 0, 1}, flows.row(1).toLongArray(), "a row");
    equal(new long[] {0, 1, 2, 1, 0, 1, 2, 1, 0}, flows.toLongArray(), "the cells by rows");
    equal(new int[] {0, 5, 6, 5, 0, 7, 6, 7, 0}, data.get(Qaplib.b).toIntArray(), "narrowed");
    equal(flows.toString(), data.root().getMatrix("a").toString(), "a matrix by its name");
    AssignmentData record = AssignmentHandles.reader.read(input, "three.dat");
    equal(3L, record.n(), "the size in the record");
    equal(flows.toLongArray(), record.a().toLongArray(), "a matrix of the record");
  }

  private void legacy() {
    Spec spec = Spec.parse(files.text("wcnf.iris"), "wcnf.iris");
    String input = "p wcnf 2 2 " + BEYOND + "\n" + HEAVY + " -1 0\n" + HEAVY + " -2 0\n";
    Data data = spec.read(input, "legacy.wcnf");
    Value.VariantValue formula = data.get(Wcnf.formula);
    @Nullable Long variables = data.get(Wcnf.formulaVars);
    @Nullable BigInteger top = data.get(Wcnf.formulaTop);
    List<Value.RecordValue> clauses = data.get(Wcnf.formulaClauses);
    @Nullable List<@Nullable BigInteger> weights = data.get(Wcnf.formulaClausesWeight);
    List<long[]> literals = data.get(Wcnf.formulaClausesLiterals);
    @Nullable List<@Nullable Boolean> hard = data.get(Wcnf.formulaClausesHard);
    equal("legacy", formula.tag(), "the arm");
    equal(2L, variables, "a field of one arm");
    equal(2L, data.get(Wcnf.formulaN), "the number of clauses");
    equal(BEYOND, top, "a weight beyond 64 bits");
    equal(List.of(HEAVY, HEAVY), weights, "the exact weights");
    equal(new long[] {-2}, literals.get(1), "the literals, a field of both arms");
    equal(List.of(false, false), hard, "a computed field");
    equal(HEAVY, clauses.get(1).getBigInteger("weight"), "a weight by its name");
    // What only the other arm has is absent for each clause.
    equal(Arrays.asList(null, null), data.get(Wcnf.formulaClausesCost), "the other arm's field");
    equal(Arrays.asList(null, null), data.get(Wcnf.formulaClausesCostWeight), "and below it");
    equal(
        new BigInteger[] {HEAVY, HEAVY},
        formula.record().getArray("clauses").project("weight").toBigIntegerArray(),
        "the projected weights");
    equal(top, data.get(MaxSatHandles.formulaTop), "the processor's handle");
    equal("legacy", MaxSatHandles.reader.read(input, "x").formula().tag(), "the record's arm");
  }

  private void current() {
    Data data = MaxSatHandles.spec.read("h 1 -2 0\n" + HEAVY + " 2 0\n", "current.wcnf");
    equal(null, data.get(Wcnf.formulaTop), "a field that this arm lacks");
    equal(null, data.get(Wcnf.formulaVars), "another");
    equal(Arrays.asList(null, HEAVY), data.get(Wcnf.formulaClausesCostWeight), "the soft weights");
    List<Value.@Nullable VariantValue> costs =
        Objects.requireNonNull(data.get(Wcnf.formulaClausesCost));
    equal("hard", Objects.requireNonNull(costs.get(0)).tag(), "a hard clause");
    equal("soft", Objects.requireNonNull(costs.get(1)).tag(), "a soft clause");
    // A program can tell the arms apart by their tags, and a tag of a later spec falls through.
    String kind =
        switch (data.get(Wcnf.formula).tag()) {
          case "legacy" -> "with a header";
          case "current" -> "without a header";
          default -> "unknown";
        };
    equal("without a header", kind, "the form");
    require(!data.root().getVariant("formula").record().names().contains("top"), "the arm's names");
  }
}
