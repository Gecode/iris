import org.jspecify.annotations.NullMarked;

/**
 * Reads job shop, DIMACS CNF, PSPLIB and QAPLIB instances and tours with time windows through the
 * public API of Iris, as a solver would.
 */
@NullMarked
module dev.gecode.iris.consumer {
  requires transitive dev.gecode.iris;
  requires static org.jspecify;

  exports dev.gecode.iris.consumer;
}
