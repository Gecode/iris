package dev.gecode.iris.jmh;

import dev.gecode.iris.Params;
import java.nio.file.Path;
import org.jspecify.annotations.Nullable;

/** The inputs of the format library that read without an error. */
public enum FormatInput {
  /** The first instance of a bin packing file whose catalog the case lists. */
  BINPACK_CATALOG("binpack", "catalog", "instance", "1"),
  /** A bin packing instance of triplets. */
  BINPACK_TRIPLETS("binpack", "triplets"),
  /** One named instance of a bin packing file. */
  BINPACK_UNIFORM_BY_NAME("binpack", "uniform-by-name", "instance", "u8_01"),
  /** A CVRPLIB instance with an explicit matrix. */
  CVRPLIB_EXPLICIT_FOUR("cvrplib", "explicit-four"),
  /** A CVRPLIB instance with coordinates. */
  CVRPLIB_SIX_NODES("cvrplib", "six-nodes"),
  /** A DIMACS CNF formula. */
  DIMACS_THREE_VARIABLES("dimacs-cnf", "three-variables"),
  /** A weighted DIMACS coloring graph with edges in both directions. */
  DIMACS_COL_BOTH_DIRECTIONS_WEIGHTS("dimacs-col", "both-directions-weights"),
  /** A DIMACS coloring graph. */
  DIMACS_COL_FIVE_CYCLE("dimacs-col", "five-cycle"),
  /** A job shop instance in the JSPLIB layout. */
  JOBSHOP_JSPLIB("jobshop", "jsplib"),
  /** One named instance of a job shop file in the OR-Library layout. */
  JOBSHOP_OR_LIBRARY("jobshop", "or-library", "instance", "handmade-or"),
  /** A nonogram. */
  NONOGRAM_FIVE_BY_FIVE("nonogram", "five-by-five"),
  /** A PSPLIB project with renewable resources. */
  PSPLIB_FOUR_JOBS("psplib", "four-jobs"),
  /** A PSPLIB project with nonrenewable resources. */
  PSPLIB_NONRENEWABLE("psplib", "nonrenewable"),
  /** A QAPLIB instance with one matrix row per line. */
  QAPLIB_ONE_ROW_PER_LINE("qaplib", "one-row-per-line"),
  /** A QAPLIB instance with wrapped matrix rows. */
  QAPLIB_WRAPPED_ROWS("qaplib", "wrapped-rows"),
  /** A sudoku. */
  SUDOKU_FOUR_BY_FOUR("sudoku", "four-by-four"),
  /** One instance of a Taillard flow shop file. */
  TAILLARD_FLOW_SHOP_SECOND("taillard", "flow-shop-second", "instance", "2"),
  /** The first instance of a Taillard job shop file whose catalog the case lists. */
  TAILLARD_JOB_SHOP_CATALOG("taillard", "job-shop-catalog", "instance", "1"),
  /** A Taillard job shop instance. */
  TAILLARD_JOB_SHOP("taillard", "job-shop"),
  /** A TSPLIB instance with coordinates. */
  TSPLIB_EUC_2D_FIVE("tsplib", "euc-2d-five"),
  /** A TSPLIB instance with an explicit matrix. */
  TSPLIB_EXPLICIT_FIVE("tsplib", "explicit-five"),
  /** A travelling salesman instance with time windows. */
  TSPTW_THREE_NODES("tsptw", "three-nodes"),
  /** A WCNF formula with hard and soft clauses. */
  WCNF_HARD_AND_SOFT("wcnf", "hard-and-soft"),
  /** A WCNF formula in the variant with a p line and a top weight. */
  WCNF_P_LINE_TOP("wcnf", "p-line-top", "variant", "2021"),
  /** A WCNF formula with a weight beyond 64 bits. */
  WCNF_WEIGHT_BEYOND_64_BITS("wcnf", "weight-beyond-64-bits");

  private final String format;
  private final String caseName;
  private final @Nullable String param;
  private final @Nullable String value;

  FormatInput(String format, String caseName) {
    this(format, caseName, null, null);
  }

  FormatInput(String format, String caseName, @Nullable String param, @Nullable String value) {
    this.format = format;
    this.caseName = caseName;
    this.param = param;
    this.value = value;
  }

  /** Returns the file of the reader spec under the format library {@code formats}. */
  Path spec(Path formats) {
    return formats.resolve(format).resolve(format + ".iris");
  }

  /** Returns the input file under the format library {@code formats}. */
  Path file(Path formats) {
    return formats.resolve(format).resolve("cases").resolve(caseName).resolve("input.txt");
  }

  /** Returns the parameters that the input's case reads it with. */
  Params params() {
    return param == null || value == null ? Params.of() : Params.of(param, value);
  }
}
