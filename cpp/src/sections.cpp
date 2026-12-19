#include "executor.hpp"

#include "numbers.hpp"

#include <algorithm>
#include <limits>
#include <map>
#include <string>
#include <utility>

namespace iris::detail {

// Sections (spec/1.0/reading.md, sections): header lines dispatched by
// label to arms until a terminator line or the logical end.
//
// The arms write fields of the enclosing record and bind them in its
// scope. A single arm binds its value when it is read or its default
// settles, so a later arm can use it. Optional, repeated and keyed arms
// bind their values when the sections close.

/// The legal keys of a keyed arm and the row of the payload of each key
/// supplied so far
struct Executor::Keys {
  std::int64_t lower = 0;
  std::size_t size = 0;
  std::map<std::size_t, std::size_t, std::less<>,
           Allocator<std::pair<const std::size_t, std::size_t>>>
      rows;
};

/// What one arm has read so far
struct Executor::Progress {
  /// The headers read
  std::size_t count = 0;
  /// Whether an arm with a default has its value, read or settled
  bool settled = false;
  /// The keys of a keyed arm, from its first header or the close
  std::optional<Keys> keys;
};

/// The sections being read
struct Executor::Reading {
  const PlanSections &sections;
  /// The index in the bindings of the value of each arm with a field
  Seq<std::size_t> bindings;
  Seq<Progress> progress;
};

/// A header line matched to an arm
struct Executor::Header {
  std::size_t arm = 0;
  const PlanLabel *label = nullptr;
  /// The matched label in the line
  Bytes bytes{};
};

namespace {

/// Test whether `c` is padding: a space or tab
constexpr bool is_padding(char c) { return (c == ' ') || (c == '\t'); }

} // namespace

void Executor::sections(const PlanStmt &statement) {
  const PlanSections &sections = *statement.sections;
  Reading reading{.sections = sections, .bindings = {}, .progress = {}};
  for (const PlanArm &arm : sections.arms) {
    reading.progress.emplace_back();
    reading.bindings.push_back(bindings_.size());
    // A value is bound before any arm that uses it is read
    if (!arm.name.empty())
      bindings_.emplace_back();
  }
  const std::size_t entry = cursor_.offset();
  std::optional<Bytes> terminator;
  while (true) {
    work_.charge();
    finish_line(sections.keyword);
    cursor_.settle();
    if (cursor_.at_end()) {
      if (!sections.terminator)
        break;
      throw cursor_error(ErrorCode::StructureTerminator,
                         "the input ends before the sections' terminator",
                         sections.until);
    }
    const Bytes line = cursor_.trimmed_line();
    if (sections.terminator && commits(sections, line)) {
      terminator = line;
      break;
    }
    if (const std::optional<Header> found = header(sections, line)) {
      arm(reading, *found);
    } else if (sections.skip_other) {
      cursor_.skip_line();
    } else {
      throw input_error(ErrorCode::StructureUnknown,
                        "the line matches no section label", sections.keyword,
                        {.start = line.start,
                         .end = cursor_.token_end(line.start, line.end)});
    }
  }
  const std::size_t at = cursor_.offset();
  close(reading, terminator.value_or(Bytes{.start = at, .end = at}), entry);
  if (sections.terminator)
    pattern(*sections.terminator);
}

bool Executor::commits(const PlanSections &sections, Bytes line) const {
  const std::string_view token = input_text(
      {.start = line.start, .end = cursor_.token_end(line.start, line.end)});
  if (sections.commit == Commit::Word)
    return token.substr(0, token.find(':')) ==
           std::string_view(sections.commit_word);
  const std::string_view digits =
      (!token.empty() && is_sign(token[0])) ? token.substr(1) : token;
  return !digits.empty() && std::ranges::all_of(digits, is_digit);
}

/// An `after` label matches only the whole line, and then wins over an
/// inline label
std::optional<Executor::Header> Executor::header(const PlanSections &sections,
                                                 Bytes line) {
  std::optional<Header> inline_header;
  for (std::size_t index = 0; index < sections.arms.size(); index++) {
    const PlanArm &arm = sections.arms[index];
    for (const PlanLabel &label : arm.labels) {
      work_.charge();
      const std::optional<std::size_t> end = label_end(label.text, line);
      if (!end)
        continue;
      const Header found{.arm = index,
                         .label = &label,
                         .bytes = {.start = line.start, .end = *end}};
      if (!arm.after) {
        if (!inline_header)
          inline_header = found;
      } else if (*end == line.end) {
        return found;
      }
    }
  }
  return inline_header;
}

/// The label is matched with pattern padding: blanks around its colons and
/// runs of blanks for its spaces. It ends at a token boundary or a colon.
std::optional<std::size_t> Executor::label_end(std::string_view label,
                                               Bytes line) const {
  const std::string_view bytes = input_.bytes.substr(0, line.end);
  const auto blanks = [&](std::size_t at) {
    while ((at < line.end) && is_padding(bytes[at]))
      at++;
    return at;
  };
  std::size_t at = line.start;
  std::size_t piece_start = 0;
  for (bool first_piece = true; true; first_piece = false) {
    const std::size_t colon = label.find(':', piece_start);
    const std::string_view piece = label.substr(
        piece_start, (colon == std::string_view::npos) ? std::string_view::npos
                                                       : colon - piece_start);
    if (!first_piece) {
      at = blanks(at);
      if ((at >= line.end) || (bytes[at] != ':'))
        return std::nullopt;
      at++;
      if (!piece.empty())
        at = blanks(at);
    }
    std::size_t word_start = 0;
    for (bool first_word = true; true; first_word = false) {
      const std::size_t space = piece.find(' ', word_start);
      const std::string_view word = piece.substr(
          word_start, (space == std::string_view::npos) ? std::string_view::npos
                                                        : space - word_start);
      if (!first_word) {
        const std::size_t next = blanks(at);
        if (next == at)
          return std::nullopt;
        at = next;
      }
      if (!bytes.substr(at).starts_with(word))
        return std::nullopt;
      at += word.size();
      if (space == std::string_view::npos)
        break;
      word_start = space + 1;
    }
    if (colon == std::string_view::npos)
      break;
    piece_start = colon + 1;
  }
  const bool boundary = label.ends_with(':') ||
                        cursor_.boundary(at, line.end) ||
                        ((at < line.end) && (bytes[at] == ':'));
  return boundary ? std::optional(at) : std::nullopt;
}

/// Check that the arm of `header` may occur now: once at most unless it
/// repeats, and after the arms it uses, settling the defaults among them
void Executor::admit(Reading &reading, const Header &header) {
  const PlanArm &arm = reading.sections.arms[header.arm];
  const Progress &progress = reading.progress[header.arm];
  bool repeated = false;
  switch (arm.occurrence) {
  case Occurrence::Required:
  case Occurrence::Optional:
  case Occurrence::RequiredWhen:
    repeated = progress.count > 0;
    break;
  case Occurrence::Default:
    repeated = progress.settled;
    break;
  case Occurrence::Many:
  case Occurrence::Keyed:
    break;
  }
  if (repeated)
    throw arm_error(arm, ErrorCode::StructureRepeated,
                    "this section occurs again", header);
  for (const std::size_t earlier : arm.prerequisites) {
    const PlanArm &prerequisite = reading.sections.arms[earlier];
    if ((prerequisite.occurrence == Occurrence::Required) &&
        (reading.progress[earlier].count == 0)) {
      std::string message = "this section needs the section \"";
      message += prerequisite.labels.front().text;
      message += "\" before it";
      throw arm_error(arm, ErrorCode::StructureOrder, message, header);
    }
    if ((prerequisite.occurrence == Occurrence::Default) &&
        !reading.progress[earlier].settled)
      settle(reading, earlier);
  }
}

/// Read the header line `header` and the payload of its arm
void Executor::arm(Reading &reading, const Header &header) {
  admit(reading, header);
  const PlanArm &arm = reading.sections.arms[header.arm];
  const bool named = !arm.name.empty();
  if (named)
    path_.emplace_back(std::string_view(arm.name));
  if (arm.after) {
    cursor_.skip_line();
  } else {
    static_cast<void>(cursor_.enter_line());
    cursor_.consume(header.bytes.end);
  }
  const std::size_t count = reading.progress[header.arm].count;
  if (arm.occurrence == Occurrence::Keyed) {
    keyed(reading, header.arm);
  } else if (!named) {
    static_cast<void>(reader(*arm.reader));
  } else if (arm.occurrence == Occurrence::Many) {
    path_.emplace_back(count);
    static_cast<void>(reader(*arm.reader));
    path_.pop_back();
  } else {
    const std::size_t row = reader(*arm.reader);
    // An optional arm binds its value when the sections close
    if ((arm.occurrence == Occurrence::Required) ||
        (arm.occurrence == Occurrence::Default))
      bindings_[reading.bindings[header.arm]] =
          resolve({.column = arm.column, .row = row});
  }
  if (!arm.after)
    end_line(header.label->range);
  if (named)
    path_.pop_back();
  Progress &done = reading.progress[header.arm];
  done.count++;
  done.settled = true;
}

Error Executor::arm_error(const PlanArm &arm, ErrorCode code,
                          std::string_view message, const Header &header) {
  if (!arm.name.empty())
    path_.emplace_back(std::string_view(arm.name));
  Error error = input_error(code, message, header.label->range, header.bytes);
  if (!arm.name.empty())
    path_.pop_back();
  return error;
}

/// Give the unseen arm `index` its default
void Executor::settle(Reading &reading, std::size_t index) {
  const PlanArm &arm = reading.sections.arms[index];
  reading.progress[index].settled = true;
  if (!arm.default_value)
    return;
  const DefaultValue &fallback = *arm.default_value;
  if (!arm.name.empty()) {
    path_.emplace_back(std::string_view(arm.name));
    push_default(arm.column, *arm.reader, fallback);
    path_.pop_back();
    bindings_[reading.bindings[index]] =
        resolve({.column = arm.column, .row = columns_.size(arm.column) - 1});
  } else if (fallback.integer) {
    static_cast<void>(default_integer(*arm.reader, fallback));
  } else if (fallback.floating) {
    static_cast<void>(default_float(*arm.reader, fallback));
  } else if (fallback.bigint) {
    check_bigint_default(*arm.reader, fallback);
  }
}

void Executor::check_bigint_default(const PlanReader &reader,
                                    const DefaultValue &value) {
  const PlanReader *scalar = &reader;
  while (scalar->kind == PlanReaderKind::Line)
    scalar = scalar->element.get();
  charge_digits(value.text.size());
  if (!limits(*scalar).admits_bigint(value.text))
    throw evaluation_error(ErrorCode::InputBounds,
                           "the default is outside the declared range",
                           value.range);
}

std::int64_t Executor::default_integer(const PlanReader &reader,
                                       const DefaultValue &value) {
  const PlanReader *scalar = &reader;
  while (scalar->kind == PlanReaderKind::Line)
    scalar = scalar->element.get();
  const Limits limits = this->limits(*scalar);
  if (!limits.admits(value.value))
    throw evaluation_error(ErrorCode::InputBounds,
                           "the default is outside the declared range",
                           value.range);
  if (!limits.adjustment)
    return value.value;
  const std::optional<std::int64_t> adjusted =
      checked_sub(value.value, *limits.adjustment);
  if (!adjusted)
    throw evaluation_error(ErrorCode::EvalOverflow, "integer overflow",
                           scalar->subtract);
  return *adjusted;
}

double Executor::default_float(const PlanReader &reader,
                               const DefaultValue &value) {
  const PlanReader *scalar = &reader;
  while (scalar->kind == PlanReaderKind::Line)
    scalar = scalar->element.get();
  if (!limits(*scalar).admits(value.number))
    throw evaluation_error(ErrorCode::InputBounds,
                           "the default is outside the declared range",
                           value.range);
  return value.number;
}

void Executor::push_default(std::size_t column, const PlanReader &reader,
                            const DefaultValue &value) {
  Column &values = columns_.columns[column];
  if (value.integer) {
    values.ints.push_back(default_integer(reader, value));
  } else if (value.floating) {
    values.floats.push_back(default_float(reader, value));
  } else {
    if (value.bigint)
      check_bigint_default(reader, value);
    values.push_text(value.text);
  }
  added(column, {});
}

Executor::Keys &Executor::keys_of(Reading &reading, std::size_t index) {
  std::optional<Keys> &keys = reading.progress[index].keys;
  if (keys)
    return *keys;
  const PlanArm &arm = reading.sections.arms[index];
  const std::int64_t lower = integer(*arm.lower);
  const std::int64_t upper = integer(*arm.upper);
  // A reversed range is empty
  std::size_t size = 0;
  if (upper >= lower) {
    const std::uint64_t span =
        static_cast<std::uint64_t>(upper) - static_cast<std::uint64_t>(lower);
    if ((span == std::numeric_limits<std::uint64_t>::max()) ||
        std::cmp_greater_equal(span, std::numeric_limits<std::size_t>::max()))
      throw evaluation_error(ErrorCode::EvalCount, "too many keys to represent",
                             arm.keyed);
    size = static_cast<std::size_t>(span) + 1;
  }
  return keys.emplace(Keys{.lower = lower, .size = size, .rows = {}});
}

/// Read the key and payload of a header line of the keyed arm `index`,
/// after its label
void Executor::keyed(Reading &reading, std::size_t index) {
  Keys &keys = keys_of(reading, index);
  const PlanArm &arm = reading.sections.arms[index];
  const std::optional<Bytes> token = cursor_.next_token();
  if (!token)
    throw cursor_error(ErrorCode::InputMissing, "expected a key", arm.keyed);
  const std::int64_t key = parse_integer(arm.keyed, *token);
  const bool inside = (key >= keys.lower) &&
                      std::cmp_less(static_cast<std::uint64_t>(key) -
                                        static_cast<std::uint64_t>(keys.lower),
                                    keys.size);
  const auto slot = static_cast<std::size_t>(
      static_cast<std::uint64_t>(key) - static_cast<std::uint64_t>(keys.lower));
  if (!inside || keys.rows.contains(slot))
    throw input_error(ErrorCode::StructureKey,
                      inside ? "the key occurs again"
                             : "the key is outside the declared range",
                      arm.keyed, *token);
  cursor_.consume(token->end);
  path_.emplace_back(slot);
  path_.emplace_back(Temporary{.root = arm.reader->column});
  const std::size_t row = reader(*arm.reader);
  path_.pop_back();
  path_.pop_back();
  keys.rows.emplace(slot, row);
}

/// Close the sections at the terminator line or end `input`. In arm order,
/// settle each default, check each required arm and each unseen arm whose
/// `required when` condition holds, then write and bind the value of each
/// optional, repeated and keyed arm.
void Executor::close(Reading &reading, Bytes input, std::size_t entry) {
  const Seq<PlanArm> &arms = reading.sections.arms;
  for (std::size_t index = 0; index < arms.size(); index++) {
    const PlanArm &arm = arms[index];
    const Progress &progress = reading.progress[index];
    if ((arm.occurrence == Occurrence::Default) && !progress.settled)
      settle(reading, index);
    // The condition sees the arms before this one
    const bool missing = (progress.count == 0) &&
                         ((arm.occurrence == Occurrence::Required) ||
                          ((arm.occurrence == Occurrence::RequiredWhen) &&
                           value(*arm.condition).truth));
    const bool named = !arm.name.empty();
    if (named)
      path_.emplace_back(std::string_view(arm.name));
    if (missing)
      throw input_error(ErrorCode::StructureMissing,
                        "the section does not occur", arm.labels.front().range,
                        input);
    if (arm.occurrence == Occurrence::Keyed)
      static_cast<void>(keys_of(reading, index));
    if (named)
      path_.pop_back();
    finish_arm(reading, index, entry);
  }
}

/// Write the value of the arm `index` that the close completes, if any,
/// and bind it
void Executor::finish_arm(Reading &reading, std::size_t index,
                          std::size_t entry) {
  const PlanArm &arm = reading.sections.arms[index];
  if (arm.name.empty())
    return;
  const std::size_t field = arm.column;
  switch (arm.occurrence) {
  case Occurrence::Required:
  case Occurrence::Default:
    return;
  case Occurrence::Optional:
  case Occurrence::RequiredWhen:
    if (reading.progress[index].count == 0)
      placeholder(field);
    break;
  case Occurrence::Many: {
    Column &array = columns_.columns[field];
    array.offsets.push_back(
        columns_.size(columns_.node(field).children.front()));
    finish_collection(field, entry);
    break;
  }
  case Occurrence::Keyed: {
    path_.emplace_back(std::string_view(arm.name));
    const Keys keys = std::move(keys_of(reading, index));
    reading.progress[index].keys.reset();
    const std::size_t element = columns_.node(field).children.front();
    const std::optional<DefaultValue> &fallback = arm.default_value;
    const std::int64_t number = (fallback && fallback->integer)
                                    ? default_integer(*arm.reader, *fallback)
                                    : 0;
    const double real = (fallback && fallback->floating)
                            ? default_float(*arm.reader, *fallback)
                            : 0.0;
    for (std::size_t slot = 0; slot < keys.size; slot++) {
      work_.charge();
      if (const auto row = keys.rows.find(slot); row != keys.rows.end()) {
        copy(resolve({.column = arm.reader->column, .row = row->second}),
             element, CopyMode::Move, arm.keyed);
      } else if (fallback) {
        Column &values = columns_.columns[element];
        if (fallback->integer)
          values.ints.push_back(number);
        else if (fallback->floating)
          values.floats.push_back(real);
        else
          values.push_text(fallback->text);
        added(element, {});
      } else {
        placeholder(element);
      }
    }
    columns_.columns[field].offsets.push_back(columns_.size(element));
    path_.pop_back();
    finish_collection(field, entry);
    break;
  }
  }
  bindings_[reading.bindings[index]] =
      resolve({.column = field, .row = columns_.size(field) - 1});
}

} // namespace iris::detail
