#pragma once

#include <iris/build.hpp>

#include "../spec_access.hpp"

#include <cstddef>
#include <cstdint>
#include <optional>
#include <source_location>
#include <string>
#include <string_view>
#include <vector>

namespace iris::build::detail {

/// A problem a builder recorded, reported by build()
struct Issue {
  BuildErrorKind kind = BuildErrorKind::Scope;
  std::string message{};
  std::source_location site{};
  std::optional<std::source_location> other = std::nullopt;
};

enum class Kind { Field, Local, Param, Type, Index };

/// A name a builder defined, or an index, which is named when printed
struct Definition {
  std::optional<std::string_view> name;
  Kind kind = Kind::Field;
  std::size_t scope = 0;
  /// The record a field belongs to
  std::size_t record = 0;
  /// The record a field opens, when it is a record or an array of them
  std::optional<std::size_t> own = std::nullopt;
  std::source_location site;
};

/// A handle of a result field that the builder returned, with the check of
/// its value type, depth and presence
struct Returned {
  std::string_view path;
  std::source_location site;
  Typed typed;
  /// The tags of the choice arms the field is defined in, outermost first
  std::vector<std::string_view> arms;
};

struct RecordNode {
  std::optional<std::size_t> parent{};
  /// The field that opens this record, from its parent
  std::string_view segment{};
  /// The body of a `type`, whose paths start at the record itself
  bool detached = false;
};

struct LexicalScope {
  std::optional<std::size_t> parent;
  std::size_t record = 0;
  /// The tag of the choice arm that the scope is the block of, or empty
  std::string_view tag{};
  std::vector<std::pair<std::string_view, std::size_t>> names{};
};

/// A reader begun and not finished
struct Pending {
  std::uint32_t reader = 0;
  std::size_t scope = 0;
  std::source_location site;
};

/// A capture: the scalar it reads, and whether a pattern holds it yet
struct CaptureEntry {
  std::size_t definition = 0;
  Tokens scalar;
  bool bound = false;
};

/// What a builder has recorded: the text as tokens, and the definitions,
/// records and lexical scopes that name its handles
struct State {
  std::uint32_t id = 0;
  Tokens tokens;
  std::vector<std::optional<Tokens>> slots;
  std::vector<Definition> definitions;
  std::vector<RecordNode> records;
  std::vector<LexicalScope> scopes;
  /// The scopes whose functions are running, innermost last
  std::vector<std::size_t> open;
  std::vector<Issue> issues;
  /// The handles of result fields the builder returned, which build()
  /// checks against the schema
  std::vector<Returned> returned;
  std::vector<Pending> pending;
  std::vector<CaptureEntry> captures;
  std::uint32_t next_reader = 0;

  void issue(BuildErrorKind kind, std::string message,
             std::source_location site);
  /// Record a scope problem unless `scope` is the innermost open scope and
  /// no reader is half written
  void check_open(std::size_t scope, std::source_location site);
  std::uint32_t begin_reader(std::source_location site, std::size_t scope);
  void finish_reader(std::uint32_t reader);
  std::size_t slot();
  void fill(std::size_t at, Tokens filled, std::source_location site);
  std::size_t record(std::size_t parent, std::string_view segment);
  /// The record of a type body: named from the enclosing block, with paths
  /// that start at itself
  std::size_t detached_record(std::size_t parent);
  std::size_t scope(std::size_t parent, std::size_t record);
  std::size_t define(std::size_t scope, std::optional<std::string_view> name,
                     Kind kind, std::source_location site);
  /// Also make `definition` visible by name in `scope`, as the fields of a
  /// `line { ... }` are in the enclosing block
  void export_to(std::size_t scope, std::size_t definition);
  [[nodiscard]] Origin origin(std::size_t definition) const;
  /// Keep the handle of the field `origin`, defined in `record`, for
  /// build() to check when the field is part of the result
  void returned_handle(std::size_t record, Origin origin,
                       std::source_location site, Typed typed);
  /// The result path of a field defined in `record`
  [[nodiscard]] std::string_view path(std::size_t record,
                                      std::string_view name) const;
  /// `ops` with every handle named from `scope`. Problems become issues,
  /// and their handles print as `_`.
  Ops resolve(std::size_t scope, Ops ops, std::source_location site);
  /// Push `pushed`, with their expressions resolved from `scope`
  void push(std::size_t scope, Tokens pushed, std::source_location site);
  /// Bind the capture `origin` into a pattern: its name and scalar
  std::optional<std::pair<std::string_view, Tokens>>
  bind_capture(Origin origin, std::source_location site);
  /// The tokens of `pattern`, used from `scope`
  Tokens pattern_tokens(const Pattern &pattern, std::size_t scope,
                        std::source_location site);

private:
  /// The tags of the choice arms `origin` is defined in, outermost first
  [[nodiscard]] std::vector<std::string_view> arms(Origin origin) const;
  [[nodiscard]] bool in_result(std::size_t record) const;
  [[nodiscard]] std::optional<std::size_t> lookup(std::size_t scope,
                                                  std::string_view name) const;
  [[nodiscard]] std::vector<std::size_t> ancestors(std::size_t record) const;
  [[nodiscard]] std::optional<std::size_t> opener(std::size_t record) const;
  [[nodiscard]] bool same_field(std::size_t left, std::size_t right) const;
  [[nodiscard]] bool reaches(std::size_t scope, std::size_t target) const;
  std::optional<std::size_t> definition(Origin origin,
                                        std::source_location site);
  std::optional<Op> name_from(std::size_t scope, Origin origin,
                              std::source_location site);
  std::optional<std::string> member_path(std::optional<Origin> base,
                                         Origin target,
                                         std::source_location site);
  void unreachable(std::size_t definition, std::source_location site);
  void shadowed(std::string_view name, std::size_t found,
                std::source_location site);
};

/// The text of a builder, the call sites of its statements and the
/// problems printing found
struct Rendered {
  std::string text;
  std::vector<iris::detail::CallSite> sites;
  std::vector<Issue> issues;
};

Rendered render(const State &state);

/// Whether `name` is an identifier
bool is_name(std::string_view name);

/// Return why `name` cannot be printed where a name is required, if it
/// cannot: it is not an identifier, or it is `_`
std::optional<std::string> name_problem(std::string_view name);

} // namespace iris::build::detail
