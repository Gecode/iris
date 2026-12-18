#include "execute.hpp"

#include "cursor.hpp"
#include "numbers.hpp"
#include "text.hpp"

#include <algorithm>
#include <limits>
#include <string>
#include <utility>
#include <variant>

namespace iris::detail {

namespace {

/// The work a read may do: a fixed allowance and a multiple of the input
/// size and the size of the plan, so that a read with little input cannot
/// repeat without end
std::uint64_t work_limit(const Plan &plan, std::size_t input_size) {
  constexpr std::uint64_t base = std::uint64_t{1} << 22;
  constexpr std::uint64_t per_byte = 16;
  const std::uint64_t scale = (input_size + 1) * (plan.size + 1);
  if (scale > (std::numeric_limits<std::uint64_t>::max() - base) / per_byte)
    return std::numeric_limits<std::uint64_t>::max();
  return base + (per_byte * scale);
}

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

/// The value of a binding
struct Bound {
  /// Whether it is stored in a column at `cell`; otherwise it is `value`
  bool stored = false;
  Cell cell{};
  std::int64_t value = 0;
  /// The value a local binding aliases
  std::optional<Cell> source{};
};

/// The value of an expression, with the value that a failed check reports
struct Evaluated {
  std::int64_t value = 0;
  bool truth = false;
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

class Executor {
public:
  Executor(const Plan &plan, const Text &spec, const Text &input)
      : plan_(plan), spec_(spec), input_(input),
        work_(work_limit(plan, input.bytes.size())),
        cursor_(input, spec, work_), columns_(plan.schema),
        spans_(columns_.columns.size()), sources_(columns_.columns.size()) {}

  Columns run() {
    reader(*plan_.root);
    if (const std::optional<Bytes> extra = cursor_.next_token())
      throw make_error(ErrorCode::TrailingInput,
                       "input remains after the reader spec ends",
                       {.input_span = span_in(input_, *extra), .path = Path{}},
                       spec_, &input_);
    cursor_.validate_rest();
    return std::move(columns_);
  }

private:
  /// Return the path being read
  [[nodiscard]] Path current_path() const {
    Path path;
    for (const auto &part : path_) {
      if (const auto *name = std::get_if<std::string_view>(&part))
        path.emplace_back(std::string(*name));
      else
        path.emplace_back(std::get<std::size_t>(part));
    }
    return path;
  }

  /// Return the error `code` of the reader at `range` on the input `bytes`
  [[nodiscard]] Error input_error(ErrorCode code, std::string_view message,
                                  Bytes range, Bytes bytes) const {
    return make_error(code, message,
                      {.spec_span = span_in(spec_, range),
                       .input_span = span_in(input_, bytes),
                       .path = current_path()},
                      spec_, &input_);
  }

  /// Return the error `code` of the reader at `range` at the cursor
  [[nodiscard]] Error cursor_error(ErrorCode code, std::string_view message,
                                   Bytes range) const {
    return input_error(code, message, range,
                       {cursor_.offset(), cursor_.offset()});
  }

  /// Read with `reader` into its column and return the row it wrote
  std::size_t reader(const PlanReader &reader) {
    work_.charge();
    switch (reader.kind) {
    case ReaderKind::Int:
      return integer(reader);
    case ReaderKind::Block:
      return block(reader);
    case ReaderKind::Repeat:
      return repeat(reader);
    case ReaderKind::Line: {
      begin_line(reader.range);
      const std::size_t row = this->reader(*reader.element);
      end_line(reader.range);
      return row;
    }
    }
    std::unreachable();
  }

  std::size_t integer(const PlanReader &reader) {
    const std::optional<std::int64_t> lower =
        reader.lower ? std::optional(evaluate(*reader.lower).value)
                     : std::nullopt;
    const std::optional<std::int64_t> upper =
        reader.upper ? std::optional(evaluate(*reader.upper).value)
                     : std::nullopt;
    const std::optional<Bytes> token = cursor_.next_token();
    if (!token)
      throw cursor_error(ErrorCode::InputMissing, "expected an integer",
                         reader.range);
    const std::string_view text =
        input_.bytes.substr(token->start, token->end - token->start);
    const std::optional<std::int64_t> value = parse_int(text);
    if (!value) {
      const std::string_view digits =
          (!text.empty() && is_sign(text[0])) ? text.substr(1) : text;
      const bool overflow =
          !digits.empty() && std::ranges::all_of(digits, is_digit);
      throw input_error(overflow ? ErrorCode::InputOverflow
                                 : ErrorCode::InputToken,
                        overflow ? "the integer is outside the signed 64-bit "
                                   "range"
                                 : "expected an integer",
                        reader.range, *token);
    }
    const bool above =
        upper && (reader.exclusive ? (*value >= *upper) : (*value > *upper));
    if ((lower && (*value < *lower)) || above)
      throw input_error(ErrorCode::InputBounds,
                        "the integer is outside the declared range",
                        reader.range, *token);
    cursor_.consume(token->end);
    if (!records_.back().first_token)
      records_.back().first_token = token->start;
    Column &column = columns_.columns[reader.column];
    column.ints.push_back(*value);
    if (plan_.kept[reader.column])
      spans_[reader.column].push_back(*token);
    return column.ints.size() - 1;
  }

  std::size_t block(const PlanReader &reader) {
    const std::size_t row = columns_.columns[reader.column].records;
    frames_.push_back(bindings_.size());
    records_.push_back({.entry = cursor_.offset()});
    for (const Node<PlanStmt> &statement : reader.body)
      this->statement(*statement);
    const RecordStart done = records_.back();
    records_.pop_back();
    if (!records_.empty() && !records_.back().first_token)
      records_.back().first_token = done.first_token;
    bindings_.resize(frames_.back());
    frames_.pop_back();
    columns_.columns[reader.column].records++;
    return row;
  }

  std::size_t repeat(const PlanReader &reader) {
    const std::int64_t count = evaluate(*reader.count).value;
    if (count < 0)
      throw make_error(ErrorCode::EvalCount, "the count is negative",
                       {.spec_span = span_in(spec_, reader.count->range),
                        .path = current_path()},
                       spec_, &input_);
    for (std::int64_t i = 0; i < count; i++) {
      work_.charge();
      path_.emplace_back(static_cast<std::size_t>(i));
      this->reader(*reader.element);
      path_.pop_back();
    }
    Column &column = columns_.columns[reader.column];
    column.offsets.push_back(columns_.size(reader.element->column));
    return column.offsets.size() - 2;
  }

  void statement(const PlanStmt &statement) {
    work_.charge();
    switch (statement.kind) {
    case StmtKind::Read: {
      path_.emplace_back(std::string_view(statement.name));
      const std::size_t row = reader(*statement.reader);
      path_.pop_back();
      bindings_.push_back(
          {.stored = true, .cell = {statement.reader->column, row}});
      break;
    }
    case StmtKind::Compute: {
      const Evaluated value = evaluate(*statement.expr);
      Column &column = columns_.columns[statement.column];
      column.ints.push_back(value.value);
      sources_[statement.column].push_back(
          {.alias = value.witness, .record_start = records_.back().start()});
      bindings_.push_back(
          {.stored = true, .cell = {statement.column, column.ints.size() - 1}});
      break;
    }
    case StmtKind::Let: {
      const Evaluated value = evaluate(*statement.expr);
      bindings_.push_back({.value = value.value, .source = value.witness});
      break;
    }
    case StmtKind::Check: {
      const Evaluated value = evaluate(*statement.expr);
      if (!value.truth)
        throw check_failed(statement, value.witness);
      break;
    }
    }
  }

  /// Return the error of the failed check `statement` whose witness is
  /// `witness`, or the current record without one
  [[nodiscard]] Error check_failed(const PlanStmt &statement,
                                   std::optional<Cell> witness) const {
    ErrorDetails details{.spec_span = span_in(spec_, statement.keyword)};
    if (witness) {
      Cell cell = *witness;
      while (true) {
        if (!sources_[cell.column].empty()) {
          const Source &source = sources_[cell.column][cell.row];
          if (source.alias) {
            cell = *source.alias;
            continue;
          }
          details.input_span =
              span_in(input_, {source.record_start, source.record_start});
        } else {
          details.input_span = span_in(input_, spans_[cell.column][cell.row]);
        }
        details.path = path_of(columns_, cell.column, cell.row);
        break;
      }
    } else {
      const std::size_t start = records_.back().start();
      details.input_span = span_in(input_, {start, start});
      details.path = current_path();
    }
    return make_error(ErrorCode::CheckFailed, statement.message,
                      std::move(details), spec_, &input_);
  }

  /// Return whether the effective source of `cell` is an input token
  [[nodiscard]] bool from_token(Cell cell) const {
    while (!sources_[cell.column].empty()) {
      const std::optional<Cell> alias = sources_[cell.column][cell.row].alias;
      if (!alias)
        return false;
      cell = *alias;
    }
    return true;
  }

  Evaluated evaluate(const PlanExpr &expr) {
    work_.charge();
    switch (expr.kind) {
    case PlanExprKind::Literal:
      return {.value = expr.value};
    case PlanExprKind::Path:
      return path(expr);
    case PlanExprKind::Compare: {
      const Evaluated left = evaluate(*expr.left);
      const Evaluated right = evaluate(*expr.right);
      std::optional<Cell> witness;
      for (const Evaluated *operand : {&left, &right})
        if (operand->witness && !witness && from_token(*operand->witness))
          witness = operand->witness;
      if (!witness)
        witness = left.witness ? left.witness : right.witness;
      return {.truth = compare(expr.comparison, left.value, right.value),
              .witness = witness};
    }
    case PlanExprKind::Distinct:
      return distinct(*expr.left);
    }
    std::unreachable();
  }

  static bool compare(Comparison comparison, std::int64_t a, std::int64_t b) {
    switch (comparison) {
    case Comparison::Equal:
      return a == b;
    case Comparison::NotEqual:
      return a != b;
    case Comparison::Less:
      return a < b;
    case Comparison::Greater:
      return a > b;
    case Comparison::LessEqual:
      return a <= b;
    case Comparison::GreaterEqual:
      return a >= b;
    }
    std::unreachable();
  }

  /// Return the selection of the path `expr`, whose binding is stored
  [[nodiscard]] Selection select(const PlanExpr &expr,
                                 const Bound &bound) const {
    Selection at{.column = bound.cell.column,
                 .first = bound.cell.row,
                 .last = bound.cell.row + 1};
    for (const PathStep &step : expr.steps) {
      if (step.cross)
        (void)at.cross(columns_);
      else
        at.field(columns_, step.field);
    }
    return at;
  }

  Evaluated path(const PlanExpr &expr) {
    const Bound &bound = bindings_[frames_[expr.level] + expr.slot];
    if (!bound.stored)
      return {.value = bound.value, .witness = bound.source};
    const Selection at = select(expr, bound);
    return {.value = columns_.columns[at.column].ints[at.first],
            .witness = Cell{at.column, at.first}};
  }

  /// Return whether the integers that `arg` selects are distinct, with the
  /// first repeated one as witness when they are not
  Evaluated distinct(const PlanExpr &arg) {
    const Bound &bound = bindings_[frames_[arg.level] + arg.slot];
    const Selection at = select(arg, bound);
    const Seq<std::int64_t> &values = columns_.columns[at.column].ints;
    scratch_.clear();
    for (std::size_t row = at.first; row < at.last; row++) {
      work_.charge();
      scratch_.emplace_back(values[row], row);
    }
    std::ranges::sort(scratch_);
    std::optional<std::size_t> repeated;
    for (std::size_t i = 1; i < scratch_.size(); i++) {
      work_.charge();
      if ((scratch_[i].first == scratch_[i - 1].first) &&
          ((i < 2) || (scratch_[i - 2].first != scratch_[i].first)) &&
          (!repeated || (scratch_[i].second < *repeated)))
        repeated = scratch_[i].second;
    }
    if (!repeated)
      return {.truth = true};
    return {.truth = false, .witness = Cell{at.column, *repeated}};
  }

  /// Finish a partly used line before the line that `keyword` starts
  void finish_line(Bytes keyword) {
    if (const std::optional<Bytes> extra = cursor_.finish_line())
      throw input_error(ErrorCode::InputLineExtra,
                        "unexpected input at the end of the line", keyword,
                        *extra);
  }

  void begin_line(Bytes keyword) {
    finish_line(keyword);
    if (!cursor_.enter_line())
      throw cursor_error(ErrorCode::InputMissing, "expected a line", keyword);
  }

  void end_line(Bytes keyword) {
    if (const std::optional<Bytes> extra = cursor_.leave_line())
      throw input_error(ErrorCode::InputLineExtra,
                        "unexpected input at the end of the line", keyword,
                        *extra);
  }

  const Plan &plan_;
  const Text &spec_;
  const Text &input_;
  Work work_;
  Cursor cursor_;
  Columns columns_;
  /// The input token of each value of a kept integer column
  Seq<Seq<Bytes>> spans_;
  /// The source of each value of a computed column
  Seq<Seq<Source>> sources_;
  /// The values of the bindings in scope, and where each scope level starts
  Seq<Bound> bindings_;
  Seq<std::size_t> frames_;
  /// The records being read, innermost last
  Seq<RecordStart> records_;
  /// The path being read
  Seq<std::variant<std::string_view, std::size_t>> path_;
  /// Room for sorting the values of `distinct`
  Seq<std::pair<std::int64_t, std::size_t>> scratch_;
};

} // namespace

Columns execute(const Plan &plan, const Text &spec, const Text &input) {
  return Executor(plan, spec, input).run();
}

} // namespace iris::detail
