package dev.gecode.iris.consumer;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.Instances;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Span;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.Test;

/**
 * Reads a file of Sudokus, whose cells are characters of an alphabet, through the public module.
 */
class SudokuTest {
  private static final Example FOUR = Example.format("sudoku", "four-by-four");

  private static final String TWO =
      """
      # size=2 box=2x1
      12
      .1
      # size=2 box=1x2
      ..
      .2
      """;

  private static IrisError error(String input) {
    return assertThrows(IrisException.class, () -> FOUR.spec().readAll(input, "s")).error();
  }

  @Test
  void aCellIsItsIndexInTheAlphabet() {
    Sudoku sudoku = Sudoku.of(FOUR.spec().readAll(FOUR.input()).get(0));
    assertEquals(4, sudoku.width() * sudoku.height());
    assertEquals(4, sudoku.cells().size());
  }

  @Test
  void puzzlesAreSelectedByTheirPlace() {
    Instances all = FOUR.spec().readAll(TWO);
    assertEquals(2, all.size());
    assertEquals(
        new Sudoku(2, 1, List.of(List.of(1L, 2L), List.of(0L, 1L))), Sudoku.of(all.get(0)));
    assertEquals(
        new Sudoku(1, 2, List.of(List.of(0L, 0L), List.of(0L, 2L))),
        Sudoku.of(FOUR.spec().read(TWO, Selector.index(1))));
    var byKey = assertThrows(IrisException.class, () -> FOUR.spec().read(TWO, Selector.key("1")));
    assertEquals(ErrorCode.E_CALL_SELECTOR, byKey.code());
  }

  @Test
  void aCharacterOutsideTheAlphabetFailsTheFile() {
    IrisError error = error(TWO.replace(".2", "?2"));
    assertEquals(ErrorCode.E_INPUT_SYMBOL, error.code());
    assertEquals("cells[1][0]", PathElement.text(Objects.requireNonNull(error.path())));
    assertEquals(new Span("s", 43, 44, 6, 1), error.inputSpan());
    assertEquals(1L, error.instance());
  }

  @Test
  void aBlankRowIsAnEmptyRow() {
    IrisError error = error(TWO.replace("..\n", "\n"));
    assertEquals(ErrorCode.E_CHECK_FAILED, error.code());
    assertEquals("wrong row width", error.message());
    assertEquals("cells[0]", PathElement.text(Objects.requireNonNull(error.path())));
    assertEquals(1L, error.instance());
  }
}
