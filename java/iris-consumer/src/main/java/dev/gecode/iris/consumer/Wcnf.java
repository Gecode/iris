package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import dev.gecode.iris.Value;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.List;

/**
 * A weighted CNF instance in either form of the format, read with the WCNF reader of the
 * Specification.
 *
 * @param hard the literals of each clause that must hold
 * @param soft the clauses that may fail at a cost
 */
public record Wcnf(List<List<Long>> hard, List<Soft> soft) {
  /** Copies the lists, so that the instance is immutable. */
  public Wcnf {
    hard = hard.stream().map(List::copyOf).toList();
    soft = List.copyOf(soft);
  }

  /**
   * A soft clause.
   *
   * @param weight the cost of leaving it unsatisfied
   * @param literals its literals
   */
  public record Soft(BigInteger weight, List<Long> literals) {
    /** Copies the list, so that the clause is immutable. */
    public Soft {
      literals = List.copyOf(literals);
    }
  }

  /**
   * Copies read data.
   *
   * @param data data that the WCNF reader read
   * @return the instance
   */
  public static Wcnf of(Data data) {
    List<List<Long>> hard = new ArrayList<>();
    List<Soft> soft = new ArrayList<>();
    Value.VariantValue formula = data.root().getVariant("formula");
    boolean legacy = formula.tag().equals("legacy");
    Value.ArrayValue clauses = formula.record().getArray("clauses");
    for (int k = 0; k < clauses.size(); k++) {
      Value.RecordValue clause = clauses.getRecord(k);
      List<Long> literals = Longs.of(clause.getArray("literals"));
      if (legacy ? clause.getBoolean("hard") : clause.getVariant("cost").tag().equals("hard")) {
        hard.add(literals);
      } else {
        Value.RecordValue cost = legacy ? clause : clause.getVariant("cost").record();
        soft.add(new Soft(cost.getBigInteger("weight"), literals));
      }
    }
    return new Wcnf(hard, soft);
  }

  /** {@return the cost of an assignment that satisfies no soft clause} */
  public BigInteger worstCost() {
    return soft.stream().map(Soft::weight).reduce(BigInteger.ZERO, BigInteger::add);
  }
}
