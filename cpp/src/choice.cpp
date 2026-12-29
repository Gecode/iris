#include "executor.hpp"

#include "pattern.hpp"

#include <algorithm>

namespace iris::detail {

// Choices (spec/1.0/reading.md, alternatives): the branches are tested in
// order by spelling alone, without consuming input. The first match
// commits: its captures are converted and its block read, and a failure
// there never tries a later branch. The variant value exists before the
// fields of its arm, so that a failure inside the arm has its path.

std::size_t Executor::choice(const PlanReader &reader) {
  const std::size_t entry = cursor_.offset();
  const Selected selected = select_branch(reader);
  return read_arm(reader, selected.arm, selected.item, entry);
}

Executor::Selected Executor::select_branch(const PlanReader &reader) {
  std::optional<Bytes> item;
  if (reader.whole_line) {
    finish_line(reader.keyword);
    if (cursor_.enter_line())
      item = cursor_.trimmed_rest();
  } else {
    item = cursor_.next_token();
  }
  if (!item)
    throw cursor_error(ErrorCode::InputMissing, "expected an item",
                       reader.keyword);
  // With an index, the branches whose leading text starts the item
  const bool indexed = !reader.leading.empty();
  candidates_.clear();
  if (indexed) {
    work_.charge(1 +
                 reader.leading.walk(input_text(*item),
                                     [&](std::size_t arm, std::size_t /*end*/) {
                                       candidates_.push_back(arm);
                                     }));
    std::ranges::sort(candidates_);
  }
  const std::size_t tests =
      indexed ? candidates_.size() : reader.branches.size();
  for (std::size_t test = 0; test < tests; test++) {
    const std::size_t arm = indexed ? candidates_[test] : test;
    const PlanBranch &branch = reader.branches[arm];
    // A test compares each byte of the item a bounded number of times
    work_.charge(item->end - item->start + branch.parts.size() + 1);
    captures_.clear();
    if (branch.fallback ||
        spelled_match(input_.bytes, *item, branch.parts, captures_))
      return {.arm = arm, .item = *item};
  }
  throw input_error(ErrorCode::StructureUnknown,
                    "no branch of the choice matches", reader.keyword, *item);
}

std::size_t Executor::read_arm(const PlanReader &reader, std::size_t arm,
                               Bytes item, std::size_t entry) {
  const PlanBranch &branch = reader.branches[arm];
  const std::size_t record = branch.column;
  Column &variant = columns_.columns[reader.column];
  const std::size_t row = variant.tags.size();
  variant.tags.push_back(arm);
  variant.rows.push_back(columns_.columns[record].records);
  columns_.columns[record].owners.push_back(row);
  push_frame();
  records_.push_back({.entry = item.start, .first_token = item.start});
  if (branch.fallback) {
    // The block reads the untouched item
    if (reader.whole_line)
      cursor_.release_line();
    else
      cursor_.consume(entry);
  } else {
    read_captures(reader, branch, item);
  }
  statements(branch.body);
  static_cast<void>(close_record());
  pop_frame();
  static_cast<void>(finish_record(record, item.start));
  added(reader.column, {.kind = OriginKind::Start,
                        .bytes = {.start = item.start, .end = item.start}});
  return row;
}

void Executor::read_captures(const PlanReader &reader, const PlanBranch &branch,
                             Bytes item) {
  std::size_t capture = 0;
  for (const PlanPatternPart &part : branch.parts) {
    if (part.kind != PatternPartKind::Capture)
      continue;
    work_.charge();
    const Bytes bytes = captures_[capture++];
    const PlanReader &scalar = *part.reader;
    const bool named = !part.name.empty();
    if (named)
      path_.emplace_back(std::string_view(part.name));
    const Limits limits = this->limits(scalar);
    const std::size_t stored = store(scalar, limits, bytes);
    if (named) {
      path_.pop_back();
      bind({.column = scalar.column, .row = stored});
    }
  }
  if (reader.whole_line) {
    cursor_.consume(cursor_.rest_of_line().end);
    end_line(reader.keyword);
  } else {
    cursor_.consume(item.end);
  }
}

} // namespace iris::detail
