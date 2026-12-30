package examples;

import java.util.List;

/**
 * A hand-written builder of a format.
 *
 * @param format the format's directory in {@code formats/}
 * @param file the name of the builder's source file
 * @param body writes the format's reader spec into the open builder
 */
record FormatBuilder(String format, String file, Runnable body) {
  /** The languages that have a builder for every format. */
  static final List<String> LANGUAGES = List.of("java");

  private static final List<FormatBuilder> JAVA =
      List.of(
          java("binpack", "BuildBinpack", BuildBinpack::binpack),
          java("cvrplib", "BuildCvrplib", BuildCvrplib::cvrplib),
          java("dimacs-cnf", "BuildDimacsCnf", BuildDimacsCnf::cnf),
          java("dimacs-col", "BuildDimacsCol", BuildDimacsCol::colouring),
          java("jobshop", "BuildJobshop", BuildJobshop::jobshop),
          java("nonogram", "BuildNonogram", BuildNonogram::nonogram),
          java("psplib", "BuildPsplib", BuildPsplib::psplib),
          java("qaplib", "BuildQaplib", BuildQaplib::qaplib),
          java("sudoku", "BuildSudoku", BuildSudoku::sudoku),
          java("taillard", "BuildTaillard", BuildTaillard::taillard),
          java("tsplib", "BuildTsplib", BuildTsplib::tsplib),
          java("tsptw", "BuildTsptw", BuildTsptw::tsptw),
          java("wcnf", "BuildWcnf", BuildWcnf::wcnf));

  private static FormatBuilder java(String format, String name, Runnable body) {
    return new FormatBuilder(format, name + ".java", body);
  }

  /** {@return the builders in {@code language}, one for each format, in order} */
  static List<FormatBuilder> all(String language) {
    return switch (language) {
      case "java" -> JAVA;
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
