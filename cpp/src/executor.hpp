#pragma once

#include "bigint.hpp"
#include "columns.hpp"
#include "cursor.hpp"
#include "diagnostics.hpp"
#include "execute.hpp"
#include "memory.hpp"
#include "origins.hpp"
#include "plan.hpp"

#include <iris/instances.hpp>
#include <iris/params.hpp>

#include <array>
#include <compare>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <limits>
#include <map>
#include <memory>
#include <optional>
#include <span>
#include <string_view>
#include <utility>
#include <variant>

namespace iris::detail {

/// A field of a record, or a member of a variant when `member` is set,
/// that each element of a projection selects
struct Select {
  std::size_t field = 0;
  const PlanPathStep *member = nullptr;
};

/// The value of an expression or a binding
///
/// A stored value is a cell of a column, which may be absent. A
/// projection through an array is the array with the column that its
/// elements are taken from and the fields each element then selects. An
/// array that `flatten` computes holds its elements, which keep their own
/// cells.
struct Evaluated {
  /// The stored value, or the place of an absent one
  std::optional<Cell> stored{};
  bool absent = false;
  std::int64_t integer = 0;
  double number = 0.0;
  bool truth = false;
  /// The text of a string or bigint literal. The text of a stored string
  /// or bigint is in its column, which may move while reading goes on.
  std::string_view text{};
  /// The canonical text of a computed bigint
  String digits{};
  /// The value that locates a failed boolean, the elements of the
  /// quantifiers around it that it was found in, outermost first, and the
  /// input values that computed dynamic subscripts on its path, in
  /// evaluation order
  std::optional<Cell> witness{};
  Seq<Cell> context{};
  Seq<Cell> subscripts{};
  /// The element column of a projection, and the fields that each element
  /// selects after it
  std::size_t element = no_node;
  Seq<Select> fields{};
  /// The elements of a computed array
  std::shared_ptr<const Seq<Evaluated>> gathered{};
  /// The value that a size counts, or the stored array that `flatten`
  /// gathers, which a subscript computed from this value reports
  std::optional<Cell> source{};

  /// Return the cell of a stored value, which an absent value and an
  /// array that is not gathered always have
  [[nodiscard]] Cell cell() const {
    if (!stored)
      std::unreachable();
    return *stored;
  }
};

/// A binding in scope: the place of a stored value, which a use resolves, or
/// a value that is not stored or that a condition locates
using Binding = std::variant<Cell, Evaluated>;

/// How a copy keeps the inputs of the values it copies
enum class CopyMode {
  Alias, ///< A computed field: each value keeps the path and input of the
         ///< value it copies
  Move,  ///< A keyed row or a payload of a keyed arm: each value takes the
         ///< input of the value it moves, with its new path, and an alias
         ///< still names the value it copies
};

/// Where the last value moved out of a column went: from row `from` to row
/// `to` of `column`
struct Move {
  std::size_t from{};
  std::size_t column{};
  std::size_t to{};
};

/// A path part that starts the values of a keyed payload, whose paths
/// continue from the path before it
struct Temporary {
  std::size_t root{};
};

/// The record being read: where it started and its first token
struct RecordStart {
  std::size_t entry{};
  std::optional<std::size_t> first_token{};
  /// The computed values before the first token, whose input the record's
  /// start will be
  Seq<Cell> computed{};

  [[nodiscard]] std::size_t start() const {
    return first_token.value_or(entry);
  }
};

/// One evaluated end of a numeric range: the canonical text of a bigint for
/// a bigint reader, or a float for a float reader
struct Limit {
  double number = 0.0;
  String digits{};
  bool exclusive = false;
};

/// The evaluated bounds and adjustment of a numeric reader. The bounds of
/// a decimal bound its scaled int.
struct Limits {
  /// The least and the greatest int that an int or decimal reader accepts,
  /// of which the least is the greater one when it accepts none
  std::int64_t least = std::numeric_limits<std::int64_t>::min();
  std::int64_t greatest = std::numeric_limits<std::int64_t>::max();
  /// The bounds of a bigint or float reader
  std::optional<Limit> lower{};
  std::optional<Limit> upper{};
  std::optional<std::int64_t> adjustment{};

  /// Return whether the bounds admit `value`
  [[nodiscard]] bool admits(std::int64_t value) const {
    return (least <= value) && (value <= greatest);
  }
  [[nodiscard]] bool admits(double value) const {
    return (!lower || (lower->exclusive ? (value > lower->number)
                                        : (value >= lower->number))) &&
           (!upper || (upper->exclusive ? (value < upper->number)
                                        : (value <= upper->number)));
  }
  /// Return whether the bounds of a bigint reader admit the canonical
  /// bigint `value`
  [[nodiscard]] bool admits_bigint(std::string_view value) const;
};

/**
 * The execution of a plan on one input (spec/1.0/reading.md)
 *
 * Readers write their values to the columns of their schema nodes as they
 * read them; a count reserves no more storage than the rest of the input
 * could fill. Each scope level of the plan has a frame of bindings while it is
 * read: a block, the index of an element, a pattern, the inside of a line
 * statement and the binder of a quantifier. A reader spec with instances reads
 * its prefix once and then the body of `instances` for each instance, which the
 * next one clears after the sink has taken it. Statements, repetition,
 * matrices, keyed rows and conditionals, choices, sections, copies and
 * expressions are in execute.cpp, repeat.cpp, matrix.cpp, keyed.cpp,
 * choice.cpp, sections.cpp, copy.cpp and evaluate.cpp.
 */
class Executor {
public:
  Executor(const Plan &plan, const Text &spec, const Text &input,
           const Params &params, const ReadOptions &options);

  /// Read the whole input, handing each instance to `sink`
  void run(Sink &sink);

private:
  /*
   * Errors (execute.cpp)
   */

  /// Return the path being read
  [[nodiscard]] Path current_path() const;
  /// Return the span of `bytes` in the input
  [[nodiscard]] Span input_span(Bytes bytes) const {
    return span_in(input_, bytes, counted_);
  }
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
   * Instances (execute.cpp)
   */

  /// Read the prefix and then each instance, handing each to `sink`
  void instances(const PlanInstances &instances, Sink &sink);
  /// Read the body of one instance in a scope of its own and return its
  /// key; an `uncounted` body must read input
  std::optional<InstanceKey> instance(const PlanInstances &instances,
                                      bool uncounted);
  /// Fail unless only separators, breaks and comment lines remain, then
  /// validate the rest of the input
  void exhaust();

  /*
   * Statements, records and lines (execute.cpp)
   */

  /// Start a frame of bindings for a scope level
  void push_frame() { frames_.push_back(bindings_.size()); }
  /// Drop the frame of the innermost scope level
  void pop_frame();
  void statements(const Seq<Node<PlanStmt>> &body);
  void statement(const PlanStmt &statement);
  /// Bind the value at `cell` in the innermost frame
  void bind(Cell cell);
  /// Return the binding of the value at `cell`
  [[nodiscard]] Binding binding(Cell cell) const;
  void read(const PlanStmt &statement);
  void compute(const PlanStmt &statement);
  void let(const PlanStmt &statement);
  void check(const PlanStmt &statement);
  /// Return the value of the parameter `statement`: the caller's argument,
  /// or else its default, within its bounds and vocabulary
  Evaluated parameter(const PlanStmt &statement);
  /// Convert the argument `text` as one complete token with the token
  /// scalar `reader` into `value`, and return whether it converts
  [[nodiscard]] bool argument(const PlanReader &reader, std::string_view text,
                              Evaluated &value);
  /// Return `E-CALL-PARAMETER` at the name of the parameter `statement`
  [[nodiscard]] Error parameter_error(const PlanStmt &statement,
                                      std::string_view message) const;
  /// Run a line block or pattern statement, which writes fields of the
  /// enclosing record, and bind its fields
  void line_statement(const PlanStmt &statement);
  void expect(const PlanStmt &statement);
  void line_of(const PlanStmt &statement);
  /// Read with `reader` into its column and return the row it wrote
  std::size_t reader(const PlanReader &reader);
  std::size_t block(const PlanReader &reader);
  /// Read a record with the captures of the line pattern `reader`
  std::size_t captured(const PlanReader &reader);
  /// Finish the innermost record being read and return where it starts
  std::size_t close_record();
  /// Count a record of `column` that starts at `start` and return its row
  std::size_t finish_record(std::size_t column, std::size_t start);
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

  std::size_t scalar(const PlanReader &reader) {
    std::optional<Limits> limits;
    return scalar(reader, limits);
  }
  /// Read the scalar `reader` within `limits`, which the first of several
  /// reads evaluates for all of them, when nothing that its bounds name
  /// changes in between
  std::size_t scalar(const PlanReader &reader, std::optional<Limits> &limits);
  /// Read the rest of the bounded line as an array of its Unicode scalar
  /// values and return its row
  std::size_t chars(const PlanReader &reader);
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
  std::size_t store_float(std::size_t column, double value, Bytes bytes);
  /// Return the float that the token `bytes` of the reader at `range`
  /// spells
  [[nodiscard]] double parse_number(Bytes range, Bytes bytes) const;
  /// Return the scaled int that the token `bytes` of the decimal `reader`
  /// spells
  [[nodiscard]] std::int64_t parse_decimal(const PlanReader &reader,
                                           Bytes bytes) const;
  std::size_t store_text(std::size_t column, Bytes bytes);
  /// Return the canonical bigint that the token `bytes` of the reader at
  /// `range` spells
  [[nodiscard]] String parse_big(Bytes range, Bytes bytes) const;
  std::size_t store_bigint(std::size_t column, std::string_view value,
                           Bytes bytes);
  /// Note that the current record has read input at `start`
  void note_read(std::size_t start);
  /// Return the origin of a computed value that is appended to `column`: the
  /// start of the record being read, also when its first token comes later
  Origin computed(std::size_t column);
  [[nodiscard]] std::string_view input_text(Bytes bytes) const {
    return input_.bytes.substr(bytes.start, bytes.end - bytes.start);
  }

  /*
   * Repetition (repeat.cpp)
   */

  std::size_t repeat(const PlanReader &reader);
  /// Reserve room for `count` more values of the column `column`, or for the
  /// fields of as many records, but only for as many as the rest of the
  /// input could hold, at two bytes for each value or field. Short arrays
  /// grow their column as they fill it.
  void reserve(std::size_t column, std::size_t count);
  /// Bind the index `at` of an element in a frame of its own
  void bind_index(std::size_t at);
  /// Read element `at` of the repetition `reader`. The first scalar element
  /// evaluates the `limits` of all of them, unless the index of an element
  /// can change them.
  void element(const PlanReader &reader, std::size_t at,
               std::optional<Limits> &limits);
  /// Read the count of a repetition with the integer reader `reader`
  std::size_t read_count(const PlanReader &reader);
  /// Return whether another element or instance follows, which starts
  /// reading as `start` says; a line start finishes the line used before
  /// it, failing at `keyword`
  bool has_next(StartMode start, Bytes keyword);
  /// Return whether a blank line, or the end when allowed, ends the
  /// repetition `reader`, consuming the blank line
  bool blank_delimiter(const PlanReader &reader);
  /// Read element `at` of a sentinel list, or consume its sentinel and
  /// return true
  bool sentinel(const PlanReader &reader, std::size_t at,
                std::optional<Limits> &limits);

  /*
   * Matrices (matrix.cpp)
   */

  /// Read a matrix row by row into its column and return its row there
  std::size_t matrix(const PlanReader &reader);
  /// Return the value of a matrix dimension, which must not be negative
  std::size_t dimension(const PlanExpr &expr);
  /// Read one row of `columns` cells within the row boundary of the matrix
  /// `reader`
  void matrix_row(const PlanReader &reader, std::size_t columns,
                  std::optional<Limits> &limits);
  /// Read `columns` cells with the cell reader of the matrix `reader`, whose
  /// first cell evaluates the `limits` of all of them
  void cells(const PlanReader &reader, std::size_t columns,
             std::optional<Limits> &limits);
  /// Return the cell order that the layout of the matrix `reader` names
  /// for `rows` by `columns` cells
  CellOrder cell_order(const PlanReader &reader, std::size_t rows,
                       std::size_t columns);
  /// Read one triangle of an `n` by `n` matrix in the packed `order`, then
  /// store every cell in row order: a read cell, its mirror, or zero for
  /// an omitted diagonal
  void packed(const PlanReader &reader, std::size_t n, CellOrder order);

  /*
   * Keyed rows and conditionals (keyed.cpp)
   */

  /// Read the keyed rows `reader` into its array and return its row there
  std::size_t keyed_rows(const PlanReader &reader);
  /// The row of the record column of each slot of keyed rows read so far,
  /// by slot, which holds only the rows read, however large the count
  using SlotRows =
      std::map<std::size_t, std::size_t, std::less<>,
               Allocator<std::pair<const std::size_t, std::size_t>>>;
  /// Read the key of a row of `reader` and return its slot among `count`,
  /// which `rows` must not hold yet
  std::size_t key_slot(const PlanReader &reader, std::size_t count,
                       const SlotRows &rows);
  std::size_t conditional(const PlanReader &reader);

  /*
   * Choices (choice.cpp)
   */

  /// Read the arm of the first branch of the choice `reader` whose pattern
  /// spells the next token or line into its variant column, and return
  /// its row there
  std::size_t choice(const PlanReader &reader);
  /// Read the arm `arm` of the choice `reader`, whose pattern matched
  /// `item` with the captures in `captures_`; a fallback reads from
  /// `entry`, before the untouched item
  std::size_t read_arm(const PlanReader &reader, std::size_t arm, Bytes item,
                       std::size_t entry);
  /// A choice's next token or line, and the branch that it selects
  struct Selected {
    std::size_t arm{};
    Bytes item{};
  };
  Selected select_branch(const PlanReader &reader);
  /// Convert the captures of the branch `branch` of the choice `reader`,
  /// whose pattern matched `item`, and consume it
  void read_captures(const PlanReader &reader, const PlanBranch &branch,
                     Bytes item);

  /*
   * Sections (sections.cpp)
   */

  struct Keys;
  struct Progress;
  struct Reading;
  struct Header;
  void sections(const PlanStmt &statement);
  /// Bind the value of each arm of `reading` before it is read
  void bind_arms(Reading &reading);
  /// Return the next header line, or no value at the terminator line or the
  /// end, which then is in `reading`
  [[nodiscard]] std::optional<Header> next_header(Reading &reading);
  /// Return whether the trimmed `line` is the terminator line of `sections`
  [[nodiscard]] bool commits(const PlanSections &sections, Bytes line) const;
  /// Return the arm whose label starts the trimmed `line`, if any
  [[nodiscard]] std::optional<Header> header(const PlanSections &sections,
                                             Bytes line);
  void admit(Reading &reading, const Header &header);
  void arm(Reading &reading, const Header &header);
  /// Start reading the payload of the arm of `header`, on its line or after
  void enter_arm(Reading &reading, const Header &header);
  void read_payload(Reading &reading, std::size_t index);
  /// Bind row `row` of the column of the arm `index` as its value
  void bind_arm(Reading &reading, std::size_t index, std::size_t row);
  [[nodiscard]] Error arm_error(const PlanArm &arm, ErrorCode code,
                                std::string_view message, const Header &header);
  void settle(Reading &reading, std::size_t index);
  /// Return the keys of the keyed arm `index`, evaluated on first use
  Keys &keys_of(Reading &reading, std::size_t index);
  void keyed(Reading &reading, std::size_t index);
  void close(Reading &reading, Bytes input, std::size_t entry);
  void finish_arm(Reading &reading, std::size_t index, std::size_t entry);
  /// Return the integer default of the scalar under `reader`, checked
  /// against its bounds and adjusted
  std::int64_t default_integer(const PlanReader &reader,
                               const DefaultValue &value);
  /// Check the bigint default of the scalar under `reader` against its
  /// bounds
  void check_bigint_default(const PlanReader &reader,
                            const DefaultValue &value);
  /// Return the float default of the scalar under `reader`, checked
  /// against its bounds
  double default_float(const PlanReader &reader, const DefaultValue &value);
  /// Append the default `value` of the scalar `reader` to `column`
  void push_default(std::size_t column, const PlanReader &reader,
                    const DefaultValue &value);

  /*
   * Stored values (copy.cpp)
   */

  /// Note a value appended to `column`: present, from `origin`
  void added(std::size_t column, const Origin &origin);
  /// Append an absent value to `column`, with placeholders below it
  void placeholder(std::size_t column);
  /// Append `value` to `column`, whose schema it has; an absent value
  /// fills only an optional place and elsewhere fails at `range`
  void copy(const Evaluated &value, std::size_t column, CopyMode mode,
            Bytes range);
  void copy_scalar(const Evaluated &value, std::size_t column);
  void copy_arm(const Evaluated &value, std::size_t column, CopyMode mode,
                Bytes range);
  void copy_cell(Cell cell, std::size_t column, CopyMode mode, Bytes range);
  void copy_field(const Evaluated &value, std::size_t field, std::size_t column,
                  CopyMode mode, Bytes range);
  void copy_array(const Evaluated &value, std::size_t column, CopyMode mode,
                  Bytes range);
  void copy_element(const Evaluated &array, std::size_t index,
                    std::size_t column, CopyMode mode, Bytes range);
  void copy_matrix(const Evaluated &value, std::size_t column, CopyMode mode,
                   Bytes range);
  /// Note the copy of `value` that `column` just got, with its origin
  void locate_copy(const Evaluated &value, std::size_t column, CopyMode mode);
  Origin copied(const std::optional<Cell> &location, std::size_t column);
  /// Move the keyed row or payload at `from` to the end of `column`
  void relocate(Cell from, std::size_t column, Bytes range);
  /// Note that the value at `from` moved to the end of `column`, and return
  /// its origin there
  Origin relocated(const Cell &from, std::size_t column);
  /// Note the array or matrix that `column` just appended, which starts at
  /// its first element with input or else at `entry`
  void finish_collection(std::size_t column, std::size_t entry);
  /// Return where the input of a value starts, if it is known
  [[nodiscard]] std::optional<std::size_t> start(Cell cell) const;
  /// Return where the first of the values of `column` from `first` to before
  /// `end` that has input starts, if one has
  [[nodiscard]] std::optional<std::size_t>
  first_start(std::size_t column, std::size_t first, std::size_t end) const;
  /// Return whether `column` holds values of the row or payload being moved
  [[nodiscard]] bool moving(std::size_t column) const;

  /*
   * Expressions (evaluate.cpp)
   */

  Evaluated evaluate(const PlanExpr &expr);
  /// Evaluate `expr` and demand its value
  Evaluated value(const PlanExpr &expr);
  /// Evaluate `expr` for a reader, where no witness is pending, and demand
  /// its value. Forgets the subscripts that it evaluates.
  Evaluated settled(const PlanExpr &expr);
  /// Return the integer that `expr` evaluates to for a reader
  std::int64_t integer(const PlanExpr &expr) {
    const std::optional<std::int64_t> plain = plain_integer(expr);
    return plain ? *plain : settled(expr).integer;
  }
  /// Return the value of the integer expression `expr` when it is a literal
  /// or a present binding, or the negation of one, charged as `evaluate`
  /// charges it: a reader evaluates its bounds for every element, and most
  /// have these forms. Charges nothing for any other expression, or for one
  /// that fails.
  std::optional<std::int64_t> plain_integer(const PlanExpr &expr);
  /// Evaluate the operand `expr` of an arithmetic or rounding operation,
  /// which `contribute` notes, and demand its value
  Evaluated operand(const PlanExpr &expr);
  /// Note that `value` is an operand of a subscript: the input it selects,
  /// or the array that `flatten` gathers, is context for a witness on the
  /// subscript's path. Arithmetic and sums occur in the operand of a
  /// witness only inside a subscript, so what they note elsewhere is
  /// dropped with their subscripts.
  void contribute(const Evaluated &value);
  bool truth(const PlanExpr &expr) { return value(expr).truth; }
  /// Return `value`, or fail at `range` when it is absent
  [[nodiscard]] Evaluated demand(Evaluated value, Bytes range) const;
  /// Fail at `range`, as `value` is absent
  [[noreturn]] void fail_absent(const Evaluated &value, Bytes range) const;
  /// Forget what locates the boolean `value`
  static void unlocate(Evaluated &value);
  /// Return the text of the string `value`
  [[nodiscard]] std::string_view text_of(const Evaluated &value) const;
  /// Return the value at `cell`: absent, or present
  [[nodiscard]] Evaluated resolve(Cell cell) const;
  /// Return the value of `binding`
  [[nodiscard]] Evaluated bound(const Binding &binding) const;
  /// Return field `field` of a record value, of each element of an array
  /// or of an absent value
  [[nodiscard]] Evaluated field(Evaluated value, std::size_t field) const;
  /// Return the member `step` of a variant value, of each element of an
  /// array or of an absent value: absent where the selected arm lacks it
  [[nodiscard]] Evaluated member(Evaluated value,
                                 const PlanPathStep &step) const;
  /// Return what `select` selects of `value`
  [[nodiscard]] Evaluated selected(Evaluated value, Select select) const;
  /// Return the canonical text of the bigint `value`
  [[nodiscard]] std::string_view bigint_of(const Evaluated &value) const;
  /// Return the sum or difference of the numbers `a` and `b` of type
  /// `operand`, which fails at `op` on an overflow or a nonfinite float
  Evaluated add(Operand operand, const Evaluated &a, const Evaluated &b,
                Arithmetic arithmetic, Bytes op);
  [[nodiscard]] std::size_t size_of(const Evaluated &array) const;
  [[nodiscard]] Evaluated element_of(const Evaluated &array,
                                     std::size_t index) const;
  /// Return the value that locates `value`, if any
  [[nodiscard]] std::optional<Cell> location(const Evaluated &value) const;
  [[nodiscard]] std::optional<Cell> location_at(Cell cell) const;
  /// Return whether a location found in `expr` can locate a failure:
  /// outside a quantifier always, inside one only when `expr` depends on
  /// its binder
  [[nodiscard]] bool witnesses(const PlanExpr &expr) const;
  static Evaluated literal(const PlanExpr &expr);
  Evaluated path(const PlanExpr &expr);
  /// Replace `value` by the field or member `step` of it
  void select(Evaluated &value, const PlanPathStep &step) const;
  void select_field(Evaluated &value, std::size_t field) const;
  /// Return the index that `expr` computes
  std::int64_t subscript(const PlanExpr &expr);
  /// Replace the array `value` by its element `index`, which the subscript
  /// `step` selects
  void enter(Evaluated &value, const PlanPathStep &step,
             std::int64_t index) const;
  Evaluated negate(const PlanExpr &expr);
  /// Return the negated value of `operand`
  Evaluated negated(const PlanExpr &expr, const Evaluated &operand);
  Evaluated negation(const PlanExpr &expr);
  Evaluated logical(const PlanExpr &expr);
  Evaluated length(const PlanExpr &expr);
  Evaluated present(const PlanExpr &expr);
  Evaluated tag_test(const PlanExpr &expr);
  Evaluated compare(const PlanExpr &expr);
  /// Return the comparison `expr` of its operands, whose subscripts lie
  /// between the `bounds` in `subscripts_`
  Evaluated compared(const PlanExpr &expr, const Evaluated &left,
                     const Evaluated &right,
                     const std::array<std::size_t, 3> &bounds);
  Evaluated arithmetic(const PlanExpr &expr);
  /// Return the result of the operation `expr` on `a` and `b`
  Evaluated calculated(const PlanExpr &expr, const Evaluated &a,
                       const Evaluated &b);
  /// Return the operation `expr` on the floats or ints `a` and `b`
  [[nodiscard]] double calculate(const PlanExpr &expr, double a,
                                 double b) const;
  [[nodiscard]] std::int64_t calculate(const PlanExpr &expr, std::int64_t x,
                                       std::int64_t y) const;
  Evaluated aggregate(const PlanExpr &expr);
  /// Return the function `expr` of the elements of `array`, whose
  /// subscripts start at `mark`
  Evaluated aggregated(const PlanExpr &expr, const Evaluated &array,
                       std::size_t mark);
  Evaluated extremum(const PlanExpr &expr, const Evaluated &array);
  Evaluated rounded(const PlanExpr &expr);
  /// Return the order of the scalars `a` and `b` of type `operand`
  [[nodiscard]] std::strong_ordering order(Operand operand, const Evaluated &a,
                                           const Evaluated &b) const;
  /// Add the location of the quantifier element `element` before the
  /// context of the failed `condition`
  void enclose(Evaluated &condition, const Evaluated &element) const;
  /// Give the witness of `value`, if it has one, the subscripts evaluated
  /// since `mark` after those it has, and forget every subscript since
  /// `mark`
  void subscripted(Evaluated &value, std::size_t mark);
  /// Return the ints of the stored `array` when a column holds them side by
  /// side and all are present
  [[nodiscard]] std::optional<std::span<const std::int64_t>>
  stored_ints(const Evaluated &array) const;
  Evaluated distinct(const Evaluated &array, Operand operand, Bytes range);
  Evaluated flatten(const PlanExpr &expr);
  /// Return the present elements of `array`, whose elements are optional
  /// values, or the elements of its inner arrays
  Evaluated flattened(const PlanExpr &expr, const Evaluated &array);
  /// Bind element `index` of `array` in a scope of its own, that of the
  /// binder of `expr`
  void bind_element(const PlanExpr &expr, const Evaluated &array,
                    std::size_t index);
  void unbind_element();
  Evaluated quantifier(const PlanExpr &expr);
  /// Return whether the element that is bound decides the quantifier `expr`
  /// against the outcome in `result`, which then gets the other one and what
  /// locates it. The subscripts of the element start at `collection`.
  bool decides(const PlanExpr &expr, std::size_t collection, Evaluated &result);
  /// Locate the failure `result` of an `all` by its failed `condition`, or
  /// else by the element that is bound
  void blame(Evaluated &condition, Evaluated &result) const;
  /// Complete the location of the failure `result` of the quantifier `expr`
  /// over `array`, whose subscripts lie from `start` to `collection`
  void locate(const PlanExpr &expr, const Evaluated &array, std::size_t start,
              std::size_t collection, Evaluated &result) const;
  /// Return the sum of the term over the elements of an array that pass
  /// the filter, each bound in a scope of its own
  Evaluated summation(const PlanExpr &expr);
  /// Add the term of the element that is bound to `sum`, if the filter
  /// selects it, and unbind the element
  void add_term(const PlanExpr &expr, std::size_t collection, Evaluated &sum);
  void accumulate(const PlanExpr &expr, const Evaluated &term, Evaluated &sum);
  /// Charge the work of handling `digits` bigint digits, or as many bytes
  /// of a string
  void charge_digits(std::size_t digits) {
    work_.charge(digits / digits_per_unit);
  }
  /// Charge the work of ordering `a` and `b` as `operand`: of the bytes of
  /// the shorter string or bigint, which the comparison may scan
  void charge_compared(Operand operand, const Evaluated &a, const Evaluated &b);
  /// Return the value that the `at` path of a failed check names: the
  /// input it selects, or a settled default itself
  std::optional<Cell> named_by(const PlanExpr &at);
  /// Return the path of the value at `cell`
  [[nodiscard]] Path value_path(Cell cell) const;
  /// Return the error of the failed check `statement` whose witness is
  /// `witness`, with the quantifier elements `context` and the subscripts
  /// `subscripts` as context, or the current record without one
  [[nodiscard]] Error check_failed(const PlanStmt &statement,
                                   std::optional<Cell> witness,
                                   const Seq<Cell> &context,
                                   const Seq<Cell> &subscripts) const;
  /// Return the path and effective input of the value at `cell`
  [[nodiscard]] Witness witness_of(Cell cell) const;

  const Plan &plan_;
  const Text &spec_;
  const Text &input_;
  const Params &params_;
  Work work_;
  Cursor cursor_;
  Columns columns_;
  /// The origin of each value of a kept column
  Seq<Origins> origins_;
  /// The values of the bindings in scope, and where each frame starts
  Seq<Binding> bindings_;
  Seq<std::size_t> frames_;
  /// The scope levels of the quantifiers being evaluated, innermost last
  Seq<std::size_t> binders_;
  /// The records being read, innermost last
  Seq<RecordStart> records_;
  /// The column of the row or payload being moved, and the last move from
  /// each column
  std::size_t moving_ = no_node;
  Seq<Move> moves_;
  /// The path being read; a discarded read adds nothing
  Seq<std::variant<std::string_view, std::size_t, Temporary>> path_;
  /// The captures of the pattern being matched
  Seq<Bytes> captures_;
  /// The branches of a choice to test against the next item
  Seq<std::size_t> candidates_;
  /// The locations of the input values that computed dynamic subscripts
  /// since the innermost pending witness began
  Seq<Cell> subscripts_;
  /// Room for sorting the values of `distinct`: a key of each number, or
  /// each string
  Seq<std::pair<std::int64_t, std::size_t>> scratch_;
  Seq<std::pair<std::string_view, std::size_t>> texts_;
  /// The index of the instance being read, and its first failed check,
  /// after which it skips its checks
  std::optional<std::size_t> instance_{};
  std::optional<Error> rejection_{};
  /// The last input offset whose line an error names, from which the next
  /// one is counted: the errors of rejected instances come in input order
  mutable CountedLines counted_{};
};

} // namespace iris::detail
