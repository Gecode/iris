package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import dev.gecode.iris.Value;
import java.util.ArrayList;
import java.util.List;

/**
 * A DIMACS CNF instance, read with the CNF reader of the Specification and copied into the types a
 * SAT solver would use.
 *
 * @param variables the number of variables
 * @param clauses the clauses, each a list of literals: a variable, negated for its complement
 */
public record Cnf(long variables, List<List<Long>> clauses) {
  /** Copies the lists, so that the instance is immutable. */
  public Cnf {
    clauses = clauses.stream().map(List::copyOf).toList();
  }

  /**
   * Copies read data.
   *
   * @param data data that the CNF reader read
   * @return the instance
   */
  public static Cnf of(Data data) {
    List<List<Long>> clauses = new ArrayList<>();
    for (Value clause : data.root().getArray("clauses")) {
      List<Long> literals = new ArrayList<>();
      for (long literal : ((Value.ArrayValue) clause).toLongArray()) {
        literals.add(literal);
      }
      clauses.add(literals);
    }
    return new Cnf(data.root().getLong("vars"), clauses);
  }
}
