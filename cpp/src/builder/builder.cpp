// The untyped runtime of iris/build.hpp: what each statement records, and
// building the reader spec

#include "state.hpp"

#include "../diagnostics.hpp"
#include "../spec_access.hpp"

#include <iris/handle.hpp>

#include <algorithm>
#include <array>
#include <atomic>
#include <cstddef>
#include <cstdint>
#include <expected>
#include <initializer_list>
#include <memory>
#include <mutex>
#include <optional>
#include <source_location>
#include <span>
#include <string>
#include <string_view>
#include <unordered_set>
#include <utility>
#include <vector>

namespace iris::build {

namespace {

/// `line` with its control characters escaped, as Rust's escape_default
/// writes them
std::string escape_controls(std::string_view line) {
  std::string escaped;
  for (std::size_t i = 0; i < line.size(); i++) {
    const auto byte = static_cast<unsigned char>(line[i]);
    unsigned code = 0;
    if ((byte < 0x20) || (byte == 0x7f)) {
      code = byte;
    } else if ((byte == 0xc2) && (i + 1 < line.size()) &&
               (static_cast<unsigned char>(line[i + 1]) >= 0x80) &&
               (static_cast<unsigned char>(line[i + 1]) <= 0x9f)) {
      code = static_cast<unsigned char>(line[++i]);
    } else {
      escaped += line[i];
      continue;
    }
    switch (code) {
    case '\t':
      escaped += "\\t";
      break;
    case '\n':
      escaped += "\\n";
      break;
    case '\r':
      escaped += "\\r";
      break;
    default: {
      constexpr std::string_view hex = "0123456789abcdef";
      escaped += "\\u{";
      if (code >= 16)
        escaped += hex[code / 16];
      escaped += hex[code % 16];
      escaped += '}';
    }
    }
  }
  return escaped;
}

/// The line of `text` that holds byte `offset`, with its number
std::pair<std::size_t, std::string> line_at(std::string_view text,
                                            std::size_t offset) {
  offset = std::min(offset, text.size());
  const std::size_t newline = text.rfind('\n', offset == 0 ? 0 : offset - 1);
  const std::size_t start =
      (newline == std::string_view::npos || newline >= offset) ? 0
                                                               : newline + 1;
  std::size_t number = 1;
  for (std::size_t i = 0; i < start; i++)
    number += (text[i] == '\n') ? 1U : 0U;
  std::string_view rest = text.substr(start);
  rest = rest.substr(0, rest.find('\n'));
  if (rest.ends_with('\r'))
    rest.remove_suffix(1);
  return {number, std::string(rest)};
}

std::string what_of(std::string_view message, const std::optional<Error> &error,
                    const std::optional<std::string> &text,
                    const std::optional<std::source_location> &call_site,
                    const std::optional<std::source_location> &other) {
  std::string what;
  if (error) {
    what += code_name(error->code());
    what += ": ";
  }
  what += message;
  if (error && error->spec_span() && text) {
    const auto [number, line] = line_at(*text, error->spec_span()->start);
    const std::string digits = std::to_string(number);
    what += '\n' +
            std::string(6 - std::min<std::size_t>(6, digits.size()), ' ') +
            digits + " | " + escape_controls(line);
  }
  if (call_site)
    what += "\ncall site: " +
            escape_controls(iris::detail::call_site_text(*call_site));
  if (other)
    what += "\nother call site: " +
            escape_controls(iris::detail::call_site_text(*other));
  return what;
}

BuildError from_issue(const detail::Issue &issue,
                      std::optional<std::string> text) {
  return {issue.kind,  issue.message, issue.site,
          issue.other, std::nullopt,  std::move(text)};
}

/// The issue of a returned handle that does not fit `schema`, if any
std::optional<detail::Issue> mismatch(const Schema &schema,
                                      const detail::Returned &returned) {
  const iris::detail::Misfit misfit = iris::detail::fit(
      schema, returned.path, returned.typed.leaf, returned.typed.depth,
      returned.typed.required, returned.arms);
  const std::string path(returned.path);
  detail::Issue issue{.kind = BuildErrorKind::Handle, .site = returned.site};
  switch (misfit) {
  case iris::detail::Misfit::None:
    return std::nullopt;
  case iris::detail::Misfit::Absent:
    issue.kind = BuildErrorKind::Presence;
    issue.message = "'" + path +
                    "' is not present on every successful read, so its "
                    "handle is `Presence::Maybe`";
    break;
  case iris::detail::Misfit::Depth:
    issue.message = "the handle of '" + path +
                    "' has another depth than the arrays its path crosses; "
                    "give a computed field its depth with `compute_as`";
    break;
  case iris::detail::Misfit::ValueType:
    issue.message =
        "the handle of '" + path + "' has another value type than its field";
    break;
  case iris::detail::Misfit::UnknownEntry:
    issue.message = "the handle of '" + path +
                    "' names no field of the result: a record on its path "
                    "has no field of the name";
    break;
  case iris::detail::Misfit::ExpectedRecord:
    issue.message = "the handle of '" + path +
                    "' names no field of the result: its path goes on below "
                    "a value that is not a record";
    break;
  }
  return issue;
}

} // namespace

BuildError::BuildError(BuildErrorKind kind, std::string message,
                       std::optional<std::source_location> call_site,
                       std::optional<std::source_location> other_call_site,
                       std::optional<Error> error,
                       std::optional<std::string> text)
    : std::runtime_error(
          what_of(message, error, text, call_site, other_call_site)),
      kind_(kind), message_(std::move(message)), call_site_(call_site),
      other_call_site_(other_call_site), error_(std::move(error)),
      text_(std::move(text)) {}

std::optional<std::pair<std::size_t, std::string>>
BuildError::emitted_line() const {
  if (!text_ || !error_ || !error_->spec_span())
    return std::nullopt;
  return line_at(*text_, error_->spec_span()->start);
}

namespace detail {

std::string_view intern(std::string_view text) {
  // Handles keep their paths as views, so the texts live as long as the
  // program; each distinct text is kept once
  static std::mutex mutex;
  static auto *texts = new std::unordered_set<std::string>();
  const std::scoped_lock lock(mutex);
  return *texts->emplace(text).first;
}

std::uint32_t next_binder() {
  static std::atomic<std::uint32_t> next{1};
  return next.fetch_add(1, std::memory_order_relaxed);
}

Tokens range_tokens(std::optional<Ops> from, std::optional<Ops> below,
                    std::optional<Ops> to) {
  Tokens tokens;
  if (from)
    tokens.push_back(expr_token(std::move(*from), Level::Sum));
  tokens.push_back(text_token(below ? "..<" : ".."));
  if (below)
    tokens.push_back(expr_token(std::move(*below), Level::Sum));
  else if (to)
    tokens.push_back(expr_token(std::move(*to), Level::Sum));
  return tokens;
}

std::string labels(std::initializer_list<std::string_view> labels) {
  std::string text;
  for (const std::string_view label : labels) {
    if (!text.empty())
      text += " | ";
    text += string_literal(label);
  }
  return text;
}

Tokens layouts_tokens(std::initializer_list<Layout> packings,
                      std::source_location site) {
  static constexpr std::array<std::string_view, 9> names{
      "full",
      "lower by rows",
      "lower by columns",
      "lower diagonal by rows",
      "lower diagonal by columns",
      "upper by rows",
      "upper by columns",
      "upper diagonal by rows",
      "upper diagonal by columns",
  };
  Tokens tokens{text_token("layouts"), {.kind = Token::Kind::Open}};
  for (const Layout &layout : packings) {
    tokens.push_back({.kind = Token::Kind::Statement, .site = site});
    tokens.push_back(text_token(
        string_literal(layout.label) + " => " +
        std::string(names.at(static_cast<std::size_t>(layout.packing)))));
  }
  tokens.push_back({.kind = Token::Kind::Close});
  return tokens;
}

Shared new_state() {
  static std::atomic<std::uint32_t> next{1};
  auto state = std::make_shared<State>();
  state->id = next.fetch_add(1, std::memory_order_relaxed);
  state->records.push_back({.parent = std::nullopt, .detached = true});
  state->scopes.push_back({.parent = std::nullopt, .record = 0});
  state->open.push_back(0);
  return state;
}

std::string_view checked_name(State &state, std::string_view name,
                              std::source_location site) {
  if (std::optional<std::string> problem = name_problem(name))
    state.issue(BuildErrorKind::Printable, *std::move(problem), site);
  return intern(name);
}

void statement(State &state, std::size_t scope, std::source_location site,
               Tokens tokens) {
  state.check_open(scope, site);
  state.tokens.push_back({.kind = Token::Kind::Statement, .site = site});
  state.push(scope, std::move(tokens), site);
}

void push(State &state, std::size_t scope, std::source_location site,
          Tokens tokens) {
  state.push(scope, std::move(tokens), site);
}

void push_token(State &state, Token token) {
  state.tokens.push_back(std::move(token));
}

ReadCore begin_read(const Shared &state, std::size_t scope, TargetKind target,
                    std::string_view name, std::source_location site,
                    std::string text) {
  state->check_open(scope, site);
  const std::uint32_t reader = state->begin_reader(site, scope);
  state->tokens.push_back({.kind = Token::Kind::Statement, .site = site});
  state->tokens.push_back(text_token(std::move(text)));
  return {.state = state,
          .scope = scope,
          .home = scope,
          .reader = reader,
          .site = site,
          .target = target,
          .live = true,
          .name = name};
}

void abandon_read(ReadCore &read) {
  read.live = false;
  read.state->finish_reader(read.reader);
  read.state->issue(BuildErrorKind::Scope,
                    "this reader was left without its final part", read.site);
}

Origin each_as(ReadCore &read) {
  State &state = *read.state;
  const std::size_t index_scope =
      state.scope(read.scope, state.scopes[read.scope].record);
  const std::size_t definition =
      state.define(index_scope, std::nullopt, Kind::Index, read.site);
  const Origin origin = state.origin(definition);
  read.scope = index_scope;
  Op op;
  op.kind = OpKind::Ref;
  op.origin = origin;
  state.push(read.scope, {expr_token({op}, Level::Atom), text_token("] ")},
             read.site);
  return origin;
}

namespace {

/// Define the field of a named reader in `home`: its handle, and the record
/// it opens when `opens`, else 0
std::pair<Made, std::size_t> define_named(State &state, std::size_t home,
                                          std::string_view name, bool opens,
                                          std::source_location site) {
  const std::size_t definition = state.define(home, name, Kind::Field, site);
  const std::size_t parent = state.scopes[home].record;
  std::optional<std::size_t> own;
  if (opens)
    own = state.record(parent, name);
  state.definitions[definition].own = own;
  Origin origin = state.origin(definition);
  origin.path = state.path(parent, name);
  return {{.path = origin.path, .origin = origin}, own.value_or(0)};
}

} // namespace

Finished finish_read(ReadCore &read, bool opens, Typed typed) {
  State &state = *read.state;
  read.live = false;
  state.finish_reader(read.reader);
  const std::size_t parent = state.scopes[read.home].record;
  switch (read.target) {
  case TargetKind::Named: {
    const auto [made, own] =
        define_named(state, read.home, read.name, opens, read.site);
    state.returned_handle(parent, made.origin, read.site, typed);
    return {.field = made, .record = own};
  }
  case TargetKind::Discard:
    return {.record = opens ? state.record(parent, "_") : 0};
  case TargetKind::Inline:
    state.returned_handle(read.inline_record, read.inline_field.origin,
                          read.site, typed);
    return {.field = read.inline_field,
            .record = opens ? read.inline_record : 0};
  }
  return {};
}

void split_if(ReadCore &read) {
  State &state = *read.state;
  read.live = false;
  state.finish_reader(read.reader);
  switch (read.target) {
  case TargetKind::Named: {
    const auto [made, own] =
        define_named(state, read.home, read.name, true, read.site);
    read.inline_field = made;
    read.inline_record = own;
    break;
  }
  case TargetKind::Discard:
    read.inline_field = {};
    read.inline_record = state.record(state.scopes[read.home].record, "_");
    break;
  case TargetKind::Inline:
    break;
  }
  read.target = TargetKind::Inline;
}

ReadCore if_arm(const ReadCore &read) {
  ReadCore arm = read;
  arm.reader = arm.state->begin_reader(read.site, read.scope);
  arm.home = read.scope;
  arm.live = true;
  return arm;
}

void if_else(const ReadCore &read) {
  read.state->tokens.push_back(text_token(" else "));
}

std::size_t new_slot(State &state) { return state.slot(); }

std::size_t enter(State &state, std::size_t parent, std::size_t record,
                  std::string_view tag) {
  const std::size_t made = state.scope(parent, record);
  if (!tag.empty())
    state.scopes[made].tag = intern(tag);
  return made;
}

void open(State &state, std::size_t scope) { state.open.push_back(scope); }

void close(State &state, const Context &context) {
  state.open.pop_back();
  if (context.pattern && !state.slots[*context.pattern])
    state.issue(BuildErrorKind::Scope,
                "this pattern reader needs its pattern; give it with "
                "`pattern`",
                context.site);
}

Made compute(State &state, std::size_t scope, std::string_view name, Ops value,
             std::source_location site, Typed typed) {
  name = checked_name(state, name, site);
  statement(state, scope, site,
            {text_token(std::string(name) + " = "),
             expr_token(std::move(value), Level::Expr)});
  const std::size_t definition = state.define(scope, name, Kind::Field, site);
  const std::size_t record = state.scopes[scope].record;
  Origin origin = state.origin(definition);
  origin.path = state.path(record, name);
  state.returned_handle(record, origin, site, typed);
  return {.path = origin.path, .origin = origin};
}

Origin let(State &state, std::size_t scope, std::string_view name, Ops value,
           std::source_location site) {
  name = checked_name(state, name, site);
  statement(state, scope, site,
            {text_token("let " + std::string(name) + " = "),
             expr_token(std::move(value), Level::Expr)});
  return state.origin(state.define(scope, name, Kind::Local, site));
}

ReadCore begin_type(const Shared &state, std::size_t scope,
                    std::string_view name, std::source_location site) {
  name = checked_name(*state, name, site);
  state->check_open(scope, site);
  state->tokens.push_back({.kind = Token::Kind::Statement, .site = site});
  state->tokens.push_back(text_token("type " + std::string(name) + " = "));
  const std::size_t record =
      state->detached_record(state->scopes[scope].record);
  const std::uint32_t reader = state->begin_reader(site, scope);
  return {.state = state,
          .scope = scope,
          .home = scope,
          .reader = reader,
          .site = site,
          .target = TargetKind::Inline,
          .live = true,
          .inline_record = record};
}

std::string_view end_type(State &state, std::size_t scope,
                          std::string_view name, std::source_location site) {
  name = intern(name);
  state.define(scope, name, Kind::Type, site);
  return name;
}

void check(State &state, std::size_t scope, Ops condition,
           std::optional<Ops> at, std::string_view message,
           std::source_location site) {
  Tokens tokens{text_token("check "),
                expr_token(std::move(condition), Level::Expr)};
  if (at) {
    tokens.push_back(text_token(" at "));
    tokens.push_back(expr_token(std::move(*at), Level::Atom));
  }
  tokens.push_back(text_token(" " + string_literal(message)));
  statement(state, scope, site, std::move(tokens));
}

void line(State &state, std::size_t scope, const Pattern &pattern,
          std::source_location site) {
  statement(state, scope, site, {text_token("line ")});
  Tokens tokens = state.pattern_tokens(pattern, scope, site);
  for (Token &token : tokens)
    state.tokens.push_back(std::move(token));
}

std::size_t begin_line_block(State &state, std::size_t scope,
                             std::source_location site) {
  statement(state, scope, site,
            {text_token("line "), {.kind = Token::Kind::Open}});
  return state.scope(scope, state.scopes[scope].record);
}

void end_line_block(State &state, std::size_t scope, std::size_t block,
                    std::size_t first) {
  for (std::size_t definition = first; definition < state.definitions.size();
       definition++)
    if ((state.definitions[definition].scope == block) &&
        (state.definitions[definition].kind == Kind::Field))
      state.export_to(scope, definition);
  state.tokens.push_back({.kind = Token::Kind::Close});
}

std::size_t definitions(const State &state) { return state.definitions.size(); }

Made capture(State &state, std::size_t scope, std::string_view name,
             Tokens scalar, std::source_location site, Typed typed) {
  name = checked_name(state, name, site);
  for (Token &token : scalar)
    if (token.kind == Token::Kind::Expr)
      token.ops = state.resolve(scope, std::move(token.ops), site);
  const std::size_t definition = state.define(scope, name, Kind::Field, site);
  state.captures.push_back(
      {.definition = definition, .scalar = std::move(scalar)});
  const std::size_t record = state.scopes[scope].record;
  Origin origin = state.origin(definition);
  origin.path = state.path(record, name);
  state.returned_handle(record, origin, site, typed);
  return {.path = origin.path, .origin = origin};
}

void set_pattern(State &state, std::size_t scope, const Context &context,
                 const Pattern &pattern, std::source_location site) {
  if (!context.pattern) {
    state.issue(BuildErrorKind::Scope,
                "this block takes no pattern; use `line` for a line "
                "statement",
                site);
    return;
  }
  state.fill(*context.pattern, state.pattern_tokens(pattern, scope, site),
             site);
}

Made required(State &state, Origin origin, std::source_location site,
              Typed typed) {
  std::size_t record = 0;
  if ((origin.owner == state.id) &&
      (origin.definition < state.definitions.size()))
    record = state.definitions[origin.definition].record;
  state.returned_handle(record, origin, site, typed);
  return {.path = origin.path, .origin = origin};
}

std::size_t begin_sections(State &state, std::size_t scope, const Until &until,
                           bool skip_other, std::source_location site) {
  statement(state, scope, site, {text_token("sections until ")});
  if (until.pattern()) {
    Tokens tokens = state.pattern_tokens(*until.pattern(), scope, site);
    for (Token &token : tokens)
      state.tokens.push_back(std::move(token));
  } else {
    state.tokens.push_back(text_token("eof"));
  }
  if (skip_other)
    state.tokens.push_back(text_token(" skip other"));
  state.tokens.push_back({.kind = Token::Kind::Open});
  const std::size_t id = state.scope(scope, state.scopes[scope].record);
  state.open.push_back(id);
  return id;
}

void end_scope(State &state, bool close) {
  state.open.pop_back();
  if (close)
    state.tokens.push_back({.kind = Token::Kind::Close});
}

void begin_arm(const ArmCore &arm, Tokens tokens) {
  State &state = *arm.state;
  state.check_open(arm.arms, arm.site);
  state.tokens.push_back({.kind = Token::Kind::Statement, .site = arm.site});
  state.push(arm.arms, std::move(tokens), arm.site);
}

namespace {

/// Define the field of `arm`: its handle, and the record it opens when
/// `opens`, else 0
std::pair<Made, std::size_t> define_arm(const ArmCore &arm, bool opens) {
  State &state = *arm.state;
  const std::size_t definition =
      state.define(arm.arms, arm.name, Kind::Field, arm.site);
  state.export_to(arm.parent, definition);
  const std::size_t parent = state.scopes[arm.arms].record;
  std::optional<std::size_t> own;
  if (opens)
    own = state.record(parent, arm.name);
  state.definitions[definition].own = own;
  Origin origin = state.origin(definition);
  origin.path = state.path(parent, arm.name);
  return {{.path = origin.path, .origin = origin}, own.value_or(0)};
}

} // namespace

Finished arm_field(const ArmCore &arm, bool opens, std::optional<Typed> typed) {
  const auto [made, own] = define_arm(arm, opens);
  if (typed)
    arm.state->returned_handle(arm.state->scopes[arm.arms].record, made.origin,
                               arm.site, *typed);
  return {.field = made, .record = own};
}

Tokens arm_head(const ArmCore &arm, bool after) {
  Tokens tokens = arm.modifier;
  tokens.push_back(text_token(std::string(arm.name) + ": " +
                              (after ? "after " : "") + arm.labels + " "));
  return tokens;
}

ReadCore arm_reader(const ArmCore &arm, TargetKind target) {
  ReadCore read{.state = arm.state,
                .scope = arm.arms,
                .home = arm.arms,
                .site = arm.site,
                .target = target,
                .live = true};
  if (target == TargetKind::Inline)
    std::tie(read.inline_field, read.inline_record) = define_arm(arm, true);
  read.reader = arm.state->begin_reader(arm.site, arm.arms);
  return read;
}

std::size_t discard_record(const ArmCore &arm) {
  State &state = *arm.state;
  return state.record(state.scopes[arm.arms].record, "_");
}

std::size_t begin_choice(State &state, std::size_t scope, std::size_t record) {
  state.tokens.push_back({.kind = Token::Kind::Open});
  const std::size_t id = state.scope(scope, record);
  state.open.push_back(id);
  return id;
}

std::optional<std::size_t> begin_branch(State &state, std::size_t choice,
                                        int kind, std::string_view tag,
                                        std::source_location site) {
  tag = checked_name(state, tag, site);
  state.check_open(choice, site);
  state.tokens.push_back({.kind = Token::Kind::Statement, .site = site});
  std::optional<std::size_t> pattern;
  if (kind == 2) {
    state.tokens.push_back(text_token("otherwise"));
  } else {
    if (kind == 1)
      state.tokens.push_back(text_token("line "));
    pattern = state.slot();
    state.tokens.push_back({.kind = Token::Kind::Slot, .slot = *pattern});
  }
  state.tokens.push_back(text_token(" => " + std::string(tag)));
  state.tokens.push_back({.kind = Token::Kind::Open});
  return pattern;
}

void param(State &state, std::string_view name, Tokens scalar,
           std::optional<Ops> fallback, std::source_location site,
           Origin &origin, std::string_view &interned) {
  interned = checked_name(state, name, site);
  Tokens tokens{text_token("param " + std::string(interned) + ": ")};
  for (Token &token : scalar)
    tokens.push_back(std::move(token));
  if (fallback) {
    tokens.push_back(text_token(" = "));
    tokens.push_back(expr_token(std::move(*fallback), Level::Expr));
  }
  statement(state, 0, site, std::move(tokens));
  origin = state.origin(state.define(0, interned, Kind::Param, site));
}

std::size_t begin_instances(State &state, std::source_location site,
                            std::size_t &count, std::size_t &key) {
  statement(state, 0, site, {text_token("instances")});
  count = state.slot();
  key = state.slot();
  state.tokens.push_back({.kind = Token::Kind::Slot, .slot = count});
  state.tokens.push_back({.kind = Token::Kind::Slot, .slot = key});
  state.tokens.push_back({.kind = Token::Kind::Open});
  const std::size_t id = state.scope(0, 0);
  state.open.push_back(id);
  return id;
}

void end_instances(State &state, std::size_t count, std::size_t key) {
  state.open.pop_back();
  for (const std::size_t slot : {count, key})
    if (!state.slots[slot])
      state.slots[slot] = Tokens{};
  state.tokens.push_back({.kind = Token::Kind::Close});
}

void fill(State &state, std::size_t scope, std::size_t slot, Tokens tokens,
          std::source_location site) {
  for (Token &token : tokens)
    if (token.kind == Token::Kind::Expr)
      token.ops = state.resolve(scope, std::move(token.ops), site);
  state.fill(slot, std::move(tokens), site);
}

std::string source(const State &state) { return render(state).text; }

std::expected<Spec, BuildError> build(const State &state,
                                      std::string_view origin,
                                      std::span<const Library> libraries) {
  Rendered rendered = render(state);
  std::vector<Issue> issues = state.issues;
  issues.insert(issues.end(), rendered.issues.begin(), rendered.issues.end());
  for (const CaptureEntry &capture : state.captures)
    if (!capture.bound) {
      const Definition &definition = state.definitions[capture.definition];
      issues.push_back({.kind = BuildErrorKind::Reference,
                        .message = "the capture '" +
                                   std::string(definition.name.value_or("_")) +
                                   "' is in no pattern",
                        .site = definition.site});
    }
  if (!issues.empty())
    return std::unexpected(from_issue(issues.front(), rendered.text));
  std::optional<Spec> spec;
  try {
    spec = iris::detail::SpecAccess::parse(rendered.text, origin, libraries,
                                           rendered.sites);
  } catch (const Error &error) {
    std::optional<std::source_location> site = error.call_site();
    return std::unexpected(BuildError(BuildErrorKind::Language, error.message(),
                                      site, std::nullopt, error,
                                      rendered.text));
  }
  const Schema schema = spec->schema();
  for (const Returned &returned : state.returned)
    if (const std::optional<Issue> issue = mismatch(schema, returned))
      return std::unexpected(from_issue(*issue, rendered.text));
  return std::move(*spec);
}

} // namespace detail

} // namespace iris::build
