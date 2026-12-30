package examples;

import dev.gecode.iris.Spec;
import java.util.List;
import java.util.function.Supplier;

/**
 * A hand-written builder of a format.
 *
 * @param format the format's directory in {@code formats/}
 * @param file the name of the builder's source file
 * @param spec gives the reader spec that it builds
 */
record FormatBuilder(String format, String file, Supplier<Spec> spec) {
  /** The languages that have a builder for every format. */
  static final List<String> LANGUAGES = List.of("java", "kotlin");

  private static final List<FormatBuilder> JAVA =
      List.of(
          java("binpack", "BuildBinpack", () -> BuildBinpack.spec),
          java("cvrplib", "BuildCvrplib", () -> BuildCvrplib.spec),
          java("dimacs-cnf", "BuildDimacsCnf", () -> BuildDimacsCnf.spec),
          java("dimacs-col", "BuildDimacsCol", () -> BuildDimacsCol.spec),
          java("jobshop", "BuildJobshop", () -> BuildJobshop.spec),
          java("nonogram", "BuildNonogram", () -> BuildNonogram.spec),
          java("psplib", "BuildPsplib", () -> BuildPsplib.spec),
          java("qaplib", "BuildQaplib", () -> BuildQaplib.spec),
          java("sudoku", "BuildSudoku", () -> BuildSudoku.spec),
          java("taillard", "BuildTaillard", () -> BuildTaillard.spec),
          java("tsplib", "BuildTsplib", () -> BuildTsplib.spec),
          java("tsptw", "BuildTsptw", () -> BuildTsptw.spec),
          java("wcnf", "BuildWcnf", () -> BuildWcnf.spec));

  private static final List<FormatBuilder> KOTLIN =
      List.of(
          kotlin("binpack", "BuildBinpack", BuildBinpackKt::getBinpack),
          kotlin("cvrplib", "BuildCvrplib", BuildCvrplibKt::getCvrplib),
          kotlin("dimacs-cnf", "BuildDimacsCnf", BuildDimacsCnfKt::getDimacsCnf),
          kotlin("dimacs-col", "BuildDimacsCol", BuildDimacsColKt::getDimacsCol),
          kotlin("jobshop", "BuildJobshop", BuildJobshopKt::getJobshop),
          kotlin("nonogram", "BuildNonogram", BuildNonogramKt::getNonogram),
          kotlin("psplib", "BuildPsplib", BuildPsplibKt::getPsplib),
          kotlin("qaplib", "BuildQaplib", BuildQaplibKt::getQaplib),
          kotlin("sudoku", "BuildSudoku", BuildSudokuKt::getSudoku),
          kotlin("taillard", "BuildTaillard", BuildTaillardKt::getTaillard),
          kotlin("tsplib", "BuildTsplib", BuildTsplibKt::getTsplib),
          kotlin("tsptw", "BuildTsptw", BuildTsptwKt::getTsptw),
          kotlin("wcnf", "BuildWcnf", BuildWcnfKt::getWcnf));

  private static FormatBuilder java(String format, String name, Supplier<Spec> spec) {
    return new FormatBuilder(format, name + ".java", spec);
  }

  private static FormatBuilder kotlin(String format, String name, Supplier<Spec> spec) {
    return new FormatBuilder(format, name + ".kt", spec);
  }

  /** {@return the builders in {@code language}, one for each format, in order} */
  static List<FormatBuilder> all(String language) {
    return switch (language) {
      case "java" -> JAVA;
      case "kotlin" -> KOTLIN;
      default -> throw new IllegalArgumentException("no format builders in " + language);
    };
  }

  /** {@return the builder of {@code format} in {@code language}} */
  static FormatBuilder of(String language, String format) {
    return all(language).stream()
        .filter(builder -> builder.format().equals(format))
        .findFirst()
        .orElseThrow(
            () -> new IllegalArgumentException("no " + language + " builder for " + format));
  }
}
