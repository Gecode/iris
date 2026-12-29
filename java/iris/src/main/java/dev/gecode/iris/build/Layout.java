package dev.gecode.iris.build;

/**
 * A word in a file with the packing of matrix cells that it stands for: {@code "LOWER_ROW" => lower
 * by rows}.
 *
 * @param word the word
 * @param packing the packing
 */
public record Layout(String word, Packing packing) {
  /** Which cells of a matrix a file has, and in which order. */
  public enum Packing {
    /** Every cell, by rows. */
    FULL("full"),
    /** The cells below the diagonal, by rows. */
    LOWER_BY_ROWS("lower by rows"),
    /** The cells below the diagonal, by columns. */
    LOWER_BY_COLUMNS("lower by columns"),
    /** The cells on and below the diagonal, by rows. */
    LOWER_DIAGONAL_BY_ROWS("lower diagonal by rows"),
    /** The cells on and below the diagonal, by columns. */
    LOWER_DIAGONAL_BY_COLUMNS("lower diagonal by columns"),
    /** The cells above the diagonal, by rows. */
    UPPER_BY_ROWS("upper by rows"),
    /** The cells above the diagonal, by columns. */
    UPPER_BY_COLUMNS("upper by columns"),
    /** The cells on and above the diagonal, by rows. */
    UPPER_DIAGONAL_BY_ROWS("upper diagonal by rows"),
    /** The cells on and above the diagonal, by columns. */
    UPPER_DIAGONAL_BY_COLUMNS("upper diagonal by columns");

    final String text;

    Packing(String text) {
      this.text = text;
    }
  }
}
