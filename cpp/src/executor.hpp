#pragma once

#include "columns.hpp"
#include "cursor.hpp"
#include "diagnostics.hpp"
#include "memory.hpp"
#include "plan.hpp"

#include <cstddef>
#include <cstdint>
#include <optional>
#include <string_view>
#include <utility>
#include <variant>

namespace iris::detail {

/// A value in a column
struct Cell {
  std::size_t column{};
  std::size_t row{};
};

/// Where a computed value comes from
struct Source {
  /// The value it aliases, if it has a single input
  std::optional<Cell> alias{};
  /// The start of the record that defines it
  std::size_t record_start{};
};

/// The value of an expression or a binding, with the value that a failed
/// check reports
struct Evaluated {
  /// The stored value it is: a field, an element or a whole record or array
  std::optional<Cell> stored{};
  std::int64_t integer = 0;
  bool truth = false;
  /// The text of a string literal. The text of a stored string is in its
  /// column, which may move while reading goes on.
  std::string_view text{};
  std::optional<Cell> witness{};
};

/// The record being read: where it started and its first token
struct RecordStart {
  std::size_t entry{};
  std::optional<std::size_t> first_token{};

  [[nodiscard]] std::size_t start() const {
    return first_token.value_or(entry);
  }
};

/// The evaluated bounds and adjustment of an integer reader
struct Limits {
  std::optional<std::int64_t> lower{};
  std::optional<std::int64_t> upper{};
  bool exclusive = false;
  std::optional<std::int64_t> adjustment{};
};

/**
 * The execution of a plan on one input (spec/1.0/reading.md)
 *
 * Readers write their values to the columns of their schema nodes as they
 * read them; no count reserves storage. Each scope level of the plan has a
 * frame of bindings while it is read: a block, the index of an element, a
 * pattern and the inside of a line statement. Statements, repetition,
 * matrices and expressions are in execute.cpp, repeat.cpp, matrix.cpp and
 * evaluate.cpp.
 */
class Executor {
public:
  Executor(const Plan &plan, const Text &spec, const Text &input);

  /// Read the whole input and return the columns of the result
  Columns run();

private:
  /*
   * Errors (execute.cpp)
   */

  /// Return the path being read
  [[nodiscard]] Path current_path() const;
  /// Return the error `code` of the reader spec at `range` on the input
  /// `bytes`
  [[nodiscard]] Error input_error(ErrorCode code, std::string_view message,
                                  Bytes range, Bytes bytes) const;
  /// Return the error `code` of the reader spec at `range` at the cursor
  [[nodiscard]] Error cursor_error(ErrorCode code, std::string_view message,
                                   Bytes range) const;
  /// Return the error `code` of evaluating the expression at `range`
  [[nodiscard]] Error evaluation_error(ErrorCode code, std::string_view message,
                                       Bytes range) const;

  /*
   * Statements, records and lines (execute.cpp)
   */

  /// Start a frame of bindings for a scope level
  void push_frame() { frames_.push_back(bindings_.size()); }
  /// Drop the frame of the innermost scope level
  void pop_frame();
  void statements(const Seq<Node<PlanStmt>> &body);
  void statement(const PlanStmt &statement);
  /// Run a line block or pattern statement, which writes fields of the
  /// enclosing record, and bind its fields
  void line_statement(const PlanStmt &statement);
  void expect(const PlanStmt &statement);
  void line_of(const PlanStmt &statement);
  /// Read with `reader` into its column and return the row it wrote
  std::size_t reader(const PlanReader &reader);
  std::size_t block(const PlanReader &reader);
  /// Match one line against the pattern `reader`, writing its captures to
  /// their columns and binding them in the innermost frame
  void pattern(const PlanReader &reader);
  /// Finish a partly used line before the line that `keyword` starts
  void finish_line(Bytes keyword);
  void begin_line(Bytes keyword);
  void end_line(Bytes keyword);

  /*
   * Scalars (execute.cpp)
   */

  std::size_t scalar(const PlanReader &reader);
  Limits limits(const PlanReader &reader);
  /// Return the next token for the scalar `reader`
  Bytes token(const PlanReader &reader);
  /// Convert the input `bytes` with the scalar `reader`, append the value
  /// to its column and return its row
  std::size_t store(const PlanReader &reader, const Limits &limits,
                    Bytes bytes);
  /// Return the integer that the token `bytes` of the reader at `range`
  /// spells
  [[nodiscard]] std::int64_t parse_integer(Bytes range, Bytes bytes) const;
  /// Check `value` against the bounds of `limits`, then adjust it
  [[nodiscard]] std::int64_t check_integer(const Limits &limits,
                                           std::int64_t value,
                                           const PlanReader &reader,
                                           Bytes bytes) const;
  std::size_t store_integer(std::size_t column, std::int64_t value,
                            Bytes bytes);
  std::size_t store_text(std::size_t column, Bytes bytes);
  /// Note that the current record has read input at `start`
  void note_read(std::size_t start);
  [[nodiscard]] std::string_view input_text(Bytes bytes) const {
    return input_.bytes.substr(bytes.start, bytes.end - bytes.start);
  }

  /*
   * Repetition (repeat.cpp)
   */

  std::size_t repeat(const PlanReader &reader);
  /// Read element `at` of the repetition `reader`
  void element(const PlanReader &reader, std::size_t at);
  /// Read the count of a repetition with the integer reader `reader`
  std::size_t read_count(const PlanReader &reader);
  /// Return whether an open repetition has a next element
  bool has_next(const PlanReader &reader);
  /// Return whether a blank line, or the end when allowed, ends the
  /// repetition `reader`, consuming the blank line
  bool blank_delimiter(const PlanReader &reader);
  /// Read element `at` of a sentinel list, or consume its sentinel and
  /// return true
  bool sentinel(const PlanReader &reader, std::size_t at);

  /*
   * Matrices (matrix.cpp)
   */

  /// Read a matrix row by row into its column and return its row there
  std::size_t matrix(const PlanReader &reader);
  /// Return the value of a matrix dimension, which must not be negative
  std::size_t dimension(const PlanExpr &expr);
  /// Read one row of `columns` cells within the row boundary of the matrix
  /// `reader`
  void matrix_row(const PlanReader &reader, std::size_t columns);
  /// Read `columns` cells with the cell reader of the matrix `reader`
  void cells(const PlanReader &reader, std::size_t columns);

  /*
   * Expressions (evaluate.cpp)
   */

  Evaluated evaluate(const PlanExpr &expr);
  std::int64_t integer(const PlanExpr &expr) { return evaluate(expr).integer; }
  /// Return the text of the string `value`
  [[nodiscard]] std::string_view text_of(const Evaluated &value) const;
  Evaluated path(const PlanExpr &expr);
  /// Return the rows that the path `expr`, whose binding is stored, selects
  Selection select(const PlanExpr &expr);
  Evaluated compare(const PlanExpr &expr);
  Evaluated arithmetic(const PlanExpr &expr);
  Evaluated aggregate(const PlanExpr &expr);
  /// Return whether the integers of `at` are distinct, with the first
  /// repeated one as witness when they are not
  Evaluated distinct(const Selection &at);
  /// Return whether the effective source of `cell` is an input token
  [[nodiscard]] bool from_token(Cell cell) const;
  /// Return the error of the failed check `statement` whose witness is
  /// `witness`, or the current record without one
  [[nodiscard]] Error check_failed(const PlanStmt &statement,
                                   std::optional<Cell> witness) const;

  const Plan &plan_;
  const Text &spec_;
  const Text &input_;
  Work work_;
  Cursor cursor_;
  Columns columns_;
  /// The input of each value of a kept column that a reader writes
  Seq<Seq<Bytes>> spans_;
  /// The source of each value of a computed column
  Seq<Seq<Source>> sources_;
  /// The values of the bindings in scope, and where each frame starts
  Seq<Evaluated> bindings_;
  Seq<std::size_t> frames_;
  /// The records being read, innermost last
  Seq<RecordStart> records_;
  /// The path being read; a discarded read adds nothing
  Seq<std::variant<std::string_view, std::size_t>> path_;
  /// The captures of the pattern being matched
  Seq<Bytes> captures_;
  /// Room for sorting the values of `distinct`
  Seq<std::pair<std::int64_t, std::size_t>> scratch_;
};

} // namespace iris::detail
