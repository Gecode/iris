#include "state.hpp"

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <ranges>
#include <source_location>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace iris::build::detail {

namespace {

/// `segments` joined by dots
std::string joined(const std::vector<std::string_view> &segments) {
  std::string text;
  for (const std::string_view segment : segments) {
    if (!text.empty())
      text += '.';
    text += segment;
  }
  return text;
}

Op path_op(std::string text) {
  Op op;
  op.kind = OpKind::Path;
  op.text = std::move(text);
  return op;
}

} // namespace

void State::issue(BuildErrorKind kind, std::string message,
                  std::source_location site) {
  issues.push_back({.kind = kind, .message = std::move(message), .site = site});
}

void State::check_open(std::size_t scope, std::source_location site) {
  if (open.empty() || (open.back() != scope))
    issue(BuildErrorKind::Scope,
          "this statement goes to a block that is not the innermost open one",
          site);
  const auto begun =
      std::ranges::find_if(std::ranges::reverse_view(pending),
                           [&](const Pending &p) { return p.scope == scope; });
  if (begun != std::ranges::reverse_view(pending).end()) {
    issues.push_back({.kind = BuildErrorKind::Scope,
                      .message = "this statement starts before the reader "
                                 "begun at the other call site is finished",
                      .site = site,
                      .other = begun->site});
    std::erase_if(pending, [&](const Pending &p) { return p.scope == scope; });
  }
}

std::uint32_t State::begin_reader(std::source_location site,
                                  std::size_t scope) {
  next_reader++;
  pending.push_back({.reader = next_reader, .scope = scope, .site = site});
  return next_reader;
}

void State::finish_reader(std::uint32_t reader) {
  std::erase_if(pending, [&](const Pending &p) { return p.reader == reader; });
}

std::size_t State::slot() {
  slots.emplace_back();
  return slots.size() - 1;
}

void State::fill(std::size_t at, Tokens filled, std::source_location site) {
  if (slots[at])
    issue(BuildErrorKind::Scope, "this block already has its pattern", site);
  else
    slots[at] = std::move(filled);
}

std::size_t State::record(std::size_t parent, std::string_view segment) {
  records.push_back(
      {.parent = parent, .segment = intern(segment), .detached = false});
  return records.size() - 1;
}

std::size_t State::detached_record(std::size_t parent) {
  const std::size_t made = record(parent, "");
  records[made].detached = true;
  return made;
}

std::size_t State::scope(std::size_t parent, std::size_t record) {
  scopes.push_back({.parent = parent, .record = record});
  return scopes.size() - 1;
}

std::size_t State::define(std::size_t scope,
                          std::optional<std::string_view> name, Kind kind,
                          std::source_location site) {
  definitions.push_back({.name = name,
                         .kind = kind,
                         .scope = scope,
                         .record = scopes[scope].record,
                         .site = site});
  const std::size_t made = definitions.size() - 1;
  if (name)
    scopes[scope].names.emplace_back(*name, made);
  return made;
}

void State::export_to(std::size_t scope, std::size_t definition) {
  if (const std::optional<std::string_view> name = definitions[definition].name)
    scopes[scope].names.emplace_back(*name, definition);
}

Origin State::origin(std::size_t definition) const {
  return {.owner = id, .definition = static_cast<std::uint32_t>(definition)};
}

void State::returned_handle(std::size_t record, Origin origin,
                            std::source_location site, Typed typed) {
  if (in_result(record))
    returned.push_back({.path = origin.path,
                        .site = site,
                        .typed = typed,
                        .arms = arms(origin)});
}

std::vector<std::string_view> State::arms(Origin origin) const {
  std::vector<std::string_view> tags;
  if ((origin.owner != id) || (origin.definition >= definitions.size()))
    return tags;
  std::optional<std::size_t> scope = definitions[origin.definition].scope;
  while (scope) {
    if (!scopes[*scope].tag.empty())
      tags.push_back(scopes[*scope].tag);
    scope = scopes[*scope].parent;
  }
  std::ranges::reverse(tags);
  return tags;
}

bool State::in_result(std::size_t record) const {
  while (const std::optional<std::size_t> parent = records[record].parent) {
    if (records[record].detached || (records[record].segment == "_"))
      return false;
    record = *parent;
  }
  return true;
}

std::string_view State::path(std::size_t record, std::string_view name) const {
  std::vector<std::string_view> segments{name};
  std::size_t node = record;
  while (!records[node].detached) {
    segments.push_back(records[node].segment);
    const std::optional<std::size_t> parent = records[node].parent;
    if (!parent)
      break;
    node = *parent;
  }
  std::ranges::reverse(segments);
  return intern(joined(segments));
}

std::optional<std::size_t> State::lookup(std::size_t scope,
                                         std::string_view name) const {
  for (;;) {
    const auto &names = scopes[scope].names;
    for (const auto &[n, definition] : std::ranges::reverse_view(names))
      if (n == name)
        return definition;
    const std::optional<std::size_t> parent = scopes[scope].parent;
    if (!parent)
      return std::nullopt;
    scope = *parent;
  }
}

std::vector<std::size_t> State::ancestors(std::size_t record) const {
  std::vector<std::size_t> chain{record};
  while (const std::optional<std::size_t> parent = records[record].parent) {
    record = *parent;
    chain.push_back(record);
  }
  return chain;
}

std::optional<std::size_t> State::definition(Origin origin,
                                             std::source_location site) {
  if (origin.owner == id)
    return origin.definition;
  if (origin.owner != 0) {
    issue(BuildErrorKind::Provenance, "this handle belongs to another builder",
          site);
    return std::nullopt;
  }
  issue(BuildErrorKind::Provenance,
        "the declared field '" + std::string(origin.path) +
            "' is not a handle of this builder",
        site);
  return std::nullopt;
}

std::optional<Op> State::name_from(std::size_t scope, Origin origin,
                                   std::source_location site) {
  const std::optional<std::size_t> found_definition = definition(origin, site);
  if (!found_definition)
    return std::nullopt;
  const std::size_t target_id = *found_definition;
  const Definition &target = definitions[target_id];
  if (!target.name) {
    if (reaches(scope, target.scope)) {
      Op op;
      op.kind = OpKind::Index;
      op.binder = static_cast<std::uint32_t>(target_id);
      return op;
    }
    unreachable(target_id, site);
    return std::nullopt;
  }
  const std::string_view name = *target.name;
  if (target.kind != Kind::Field) {
    const std::optional<std::size_t> found = lookup(scope, name);
    if (found == target_id)
      return path_op(std::string(name));
    if (found)
      shadowed(name, *found, site);
    else
      unreachable(target_id, site);
    return std::nullopt;
  }
  // Name a field from the nearest record that encloses both
  const std::vector<std::size_t> use_chain = ancestors(scopes[scope].record);
  const std::vector<std::size_t> target_chain = ancestors(target.record);
  std::size_t common = 0;
  while (std::ranges::find(use_chain, target_chain[common]) == use_chain.end())
    common++;
  std::vector<std::string_view> segments;
  for (std::size_t i = common; i > 0; i--)
    segments.push_back(records[target_chain[i - 1]].segment);
  segments.push_back(name);
  const std::string_view first = segments.front();
  std::size_t expected = target_id;
  if (common != 0) {
    // The field that opens the outermost record on the way down
    const std::optional<std::size_t> outer = opener(target_chain[common - 1]);
    if (!outer)
      return path_op(joined(segments));
    expected = *outer;
  }
  const std::optional<std::size_t> found = lookup(scope, first);
  if (found && ((*found == expected) || same_field(*found, expected)))
    return path_op(joined(segments));
  if (found)
    shadowed(first, *found, site);
  else
    unreachable(target_id, site);
  return std::nullopt;
}

std::optional<std::size_t> State::opener(std::size_t record) const {
  const auto found = std::ranges::find_if(
      definitions, [&](const Definition &d) { return d.own == record; });
  if (found == definitions.end())
    return std::nullopt;
  return static_cast<std::size_t>(found - definitions.begin());
}

bool State::same_field(std::size_t left, std::size_t right) const {
  const Definition &l = definitions[left];
  const Definition &r = definitions[right];
  return (l.kind == Kind::Field) && (l.name == r.name) &&
         (l.record == r.record);
}

bool State::reaches(std::size_t scope, std::size_t target) const {
  for (;;) {
    if (scope == target)
      return true;
    const std::optional<std::size_t> parent = scopes[scope].parent;
    if (!parent)
      return false;
    scope = *parent;
  }
}

void State::unreachable(std::size_t definition, std::source_location site) {
  const Definition &target = definitions[definition];
  issues.push_back(
      {.kind = BuildErrorKind::Reference,
       .message = "'" + std::string(target.name.value_or("the index")) +
                  "' is out of reach here; it is defined at the other call "
                  "site",
       .site = site,
       .other = target.site});
}

void State::shadowed(std::string_view name, std::size_t found,
                     std::source_location site) {
  issues.push_back({.kind = BuildErrorKind::Reference,
                    .message = "'" + std::string(name) +
                               "' here names the definition at the other "
                               "call site",
                    .site = site,
                    .other = definitions[found].site});
}

std::optional<std::string> State::member_path(std::optional<Origin> base,
                                              Origin target,
                                              std::source_location site) {
  if (target.owner == 0) {
    if (base && (base->owner == 0)) {
      const std::string prefix = std::string(base->path) + '.';
      if (target.path.starts_with(prefix))
        return std::string(target.path.substr(prefix.size()));
    }
    return std::string(target.path);
  }
  const std::optional<std::size_t> found = definition(target, site);
  if (!found)
    return std::nullopt;
  const Definition &target_definition = definitions[*found];
  const std::vector<std::size_t> chain = ancestors(target_definition.record);
  std::optional<std::size_t> base_record;
  if (base && (base->owner != 0)) {
    const std::optional<std::size_t> base_definition = definition(*base, site);
    if (!base_definition)
      return std::nullopt;
    base_record = definitions[*base_definition].own;
  }
  std::size_t stop = chain.size() - 1;
  if (base_record) {
    const auto at = std::ranges::find(chain, *base_record);
    if (at != chain.end())
      stop = static_cast<std::size_t>(at - chain.begin());
  }
  std::vector<std::string_view> segments;
  for (std::size_t i = stop; i > 0; i--)
    segments.push_back(records[chain[i - 1]].segment);
  segments.push_back(target_definition.name.value_or("_"));
  return joined(segments);
}

Ops State::resolve(std::size_t scope, Ops ops, std::source_location site) {
  std::vector<std::optional<Origin>> bases;
  Ops resolved;
  resolved.reserve(ops.size());
  for (Op &op : ops) {
    std::size_t pops = 0;
    std::optional<Origin> base;
    switch (op.kind) {
    case OpKind::Ref:
      base = op.origin;
      break;
    case OpKind::Binder:
      if (op.flag)
        base = op.origin;
      break;
    case OpKind::At:
    case OpKind::Binary:
      pops = 2;
      break;
    case OpKind::MemberOf:
      pops = 1;
      base = op.origin;
      break;
    case OpKind::Neg:
    case OpKind::Not:
    case OpKind::Is:
    case OpKind::Member:
    case OpKind::Call:
      pops = 1;
      break;
    case OpKind::Comprehension:
      pops = op.flag ? 3 : 2;
      break;
    default:
      break;
    }
    std::optional<Origin> operand;
    if ((pops > 0) && (bases.size() >= pops))
      operand = bases[bases.size() - pops];
    bases.resize(bases.size() - std::min(pops, bases.size()));
    if (op.kind == OpKind::Ref) {
      std::optional<Op> named = name_from(scope, op.origin, site);
      op = named ? std::move(*named) : path_op("_");
    } else if (op.kind == OpKind::MemberOf) {
      const std::optional<std::string> member =
          member_path(operand, op.origin, site);
      Op made;
      made.kind = OpKind::Member;
      made.text = member.value_or("_");
      op = std::move(made);
    }
    bases.push_back((op.kind == OpKind::At) ? operand : base);
    resolved.push_back(std::move(op));
  }
  return resolved;
}

void State::push(std::size_t scope, Tokens pushed, std::source_location site) {
  for (Token &token : pushed) {
    if (token.kind == Token::Kind::Expr)
      token.ops = resolve(scope, std::move(token.ops), site);
    tokens.push_back(std::move(token));
  }
}

std::optional<std::pair<std::string_view, Tokens>>
State::bind_capture(Origin origin, std::source_location site) {
  const std::optional<std::size_t> found = definition(origin, site);
  if (!found)
    return std::nullopt;
  const auto entry = std::ranges::find_if(
      captures, [&](const CaptureEntry &c) { return c.definition == *found; });
  if (entry == captures.end()) {
    issue(BuildErrorKind::Reference,
          "this handle is not a capture; make one with `capture`", site);
    return std::nullopt;
  }
  if (entry->bound) {
    issues.push_back(
        {.kind = BuildErrorKind::Reference,
         .message = "this capture is already bound in another pattern",
         .site = site,
         .other = definitions[*found].site});
    return std::nullopt;
  }
  entry->bound = true;
  return std::pair{definitions[*found].name.value_or("_"), entry->scalar};
}

Tokens State::pattern_tokens(const Pattern &pattern, std::size_t scope,
                             std::source_location site) {
  Tokens made{text_token("\"")};
  bool previous_capture = false;
  for (const Part &part : pattern.parts()) {
    const bool capture = part.kind != Part::Kind::Text;
    if (capture && previous_capture)
      issue(BuildErrorKind::Printable,
            "a pattern cannot hold two adjacent captures", site);
    previous_capture = capture;
    switch (part.kind) {
    case Part::Kind::Text: {
      const std::string literal = string_literal(part.text);
      std::string inner;
      for (const char c :
           std::string_view(literal).substr(1, literal.size() - 2)) {
        inner += c;
        if ((c == '{') || (c == '}'))
          inner += c;
      }
      made.push_back(text_token(std::move(inner)));
      break;
    }
    case Part::Kind::Capture:
      if (auto bound = bind_capture(part.capture, site)) {
        made.push_back(text_token("{" + std::string(bound->first) + ":"));
        made.push_back({.kind = Token::Kind::InString, .inside = true});
        for (Token &token : bound->second)
          made.push_back(std::move(token));
        made.push_back({.kind = Token::Kind::InString});
        made.push_back(text_token("}"));
      } else {
        made.push_back(text_token("{_:word}"));
      }
      break;
    case Part::Kind::Discard:
      made.push_back(text_token("{_:"));
      made.push_back({.kind = Token::Kind::InString, .inside = true});
      for (Token token : part.scalar) {
        if (token.kind == Token::Kind::Expr)
          token.ops = resolve(scope, std::move(token.ops), site);
        made.push_back(std::move(token));
      }
      made.push_back({.kind = Token::Kind::InString});
      made.push_back(text_token("}"));
      break;
    }
  }
  made.push_back(text_token("\""));
  return made;
}

} // namespace iris::build::detail
