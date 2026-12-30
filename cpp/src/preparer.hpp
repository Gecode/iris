#pragma once

#include "diagnostics.hpp"
#include "facts.hpp"
#include "memory.hpp"
#include "plan.hpp"
#include "syntax.hpp"

#include <iris/library.hpp>

#include <algorithm>
#include <cstddef>
#include <deque>
#include <limits>
#include <map>
#include <memory>
#include <optional>
#include <span>
#include <string_view>
#include <tuple>
#include <utility>

namespace iris::detail {

/*
 * The preparation of a reader spec: name resolution, typing and the
 * context checks of spec/1.0/reading.md, before any input is read. The
 * statements and readers are in prepare.cpp, conditional readers in
 * prepare_conditional.cpp, choices in prepare_choice.cpp, `sections` in
 * prepare_sections.cpp, the expressions in prepare_expressions.cpp and the
 * schema of the data in prepare_settle.cpp.
 */

/// Whether a reader is inside a bounded line. A named reader is checked
/// where it is defined without knowing where it will be used.
enum class LineContext { Unbounded, Bounded, Unknown };

/// The type of an expression or binding: a scalar that is no field, or
/// the values of a schema node inside layers of arrays and optional values.
/// The type of a projection through arrays has an array layer for each,
/// and one of a value that may be absent has an optional layer.
struct Type {
  /// Whether it is a boolean
  bool boolean = false;
  /// Whether it is a string that is no field, such as a literal
  bool string = false;
  /// Whether it is a float that is no field, such as a literal
  bool floating = false;
  /// Whether it is a bigint that is no field, such as a literal or a sum
  bool bigint = false;
  /// The layers around the values of the node, outermost first
  Seq<Layer> layers{};
  /// The schema node, which the layers do not include, or no_node for a
  /// scalar that is no field
  std::size_t node = no_node;

  [[nodiscard]] bool may_be_absent() const {
    return !layers.empty() && (layers.front() == Layer::Optional);
  }
};

/// A prepared expression, its type, the facts it establishes and, for a
/// boolean, how facts decide it
struct Typed {
  Node<PlanExpr> expr{};
  Type type{};
  Facts facts{};
  const Decision *decision = nullptr;
  /// The path it names, with an open step for each array that a projection
  /// goes through, if it is one whose subscripts are literals
  std::optional<FactPath> place{};
  /// The path of the size it is, if it is `size` of a direct path
  std::optional<FactPath> measured{};

  /// Return the path that it names directly, without a projection, or null
  [[nodiscard]] const FactPath *direct() const {
    return (place && !place->has(FactStepKind::Open)) ? &*place : nullptr;
  }
};

/// The section arm that binds a value
struct BoundArm {
  /// The number of its sections and their place among the open ones
  std::size_t sections = 0;
  std::size_t place = 0;
  std::size_t index = 0;
  /// Whether it occurs exactly once, or has a default
  bool once = false;
};

/// A name bound in a scope: a value in a slot, or a named reader
struct Entry {
  std::string_view name;
  /// The definition of a named reader
  std::optional<std::size_t> definition{};
  /// The type and slot of a value
  Type type{};
  std::size_t slot = 0;
  /// The number of the value, which facts name it by
  std::size_t value = 0;
  /// The path a binding names directly, and the facts of a boolean one and
  /// how facts decide it, which later facts follow
  std::optional<FactPath> alias{};
  std::optional<Facts> test{};
  const Decision *decision = nullptr;
  /// The section arm that binds a value, if one does
  std::optional<BoundArm> arm{};
};

/// A `sections` statement whose arms are being prepared
struct OpenSections {
  /// Its number, which the values of its arms name it by
  std::size_t number = 0;
  /// Whether the reader or the key bounds of an arm are being prepared. A
  /// `required when` condition is tested only when the sections close.
  bool in_arm = false;
  /// The earlier arms that this arm uses
  Set<std::size_t> uses{};
};

/// The names of one scope level, which has a frame of values when reading
struct Scope {
  Seq<Entry> entries;
  /// The index of the first entry of each name
  Map<std::string_view, std::size_t> names{};
  /// The index of the entry of each value, by its slot
  Seq<std::size_t> values{};
  /// The number of entries a lookup sees: all but while a named reader
  /// defined before some of them expands
  std::size_t visible = std::numeric_limits<std::size_t>::max();
  /// The facts that hold wherever reading continues, in the rest of the
  /// scope, or until a logical operand, filter or conditional reader that
  /// assumes them ends, and the number of them a named reader sees as
  /// `visible` does
  FactList always{};
  std::size_t visible_always = std::numeric_limits<std::size_t>::max();
  /// The same with those that the checks of an instance establish, in one
  /// order, seen likewise. A rejected instance is still read and computed, so
  /// only later checks and the public schema rely on them
  FactList accepted{};
  std::size_t visible_accepted = std::numeric_limits<std::size_t>::max();

  Entry &add(Entry entry) {
    names.try_emplace(entry.name, entries.size());
    return entries.emplace_back(std::move(entry));
  }
  /// Add the value `entry` in the next slot
  Entry &add_value(Entry entry) {
    entry.slot = values.size();
    values.push_back(entries.size());
    return add(std::move(entry));
  }
};

/// A bound value, by its number
struct Value {
  /// The type of a binding, or the column of a field without layers, whose
  /// schema is that of the data
  Type type{};
  bool field = false;
  /// The path that computes it, if one does
  std::optional<FactPath> origin{};
};

/// The schema that the data show of the values at a path
struct View {
  /// Whether each array around the values may be absent, outermost first
  Seq<bool> levels{};
  /// The schema node of the values, and whether one may be absent
  std::size_t node = no_node;
  bool optional = false;
  /// Whether the schema below the node is the declared one
  bool declared = false;
  /// The paths that name these values on the way, about which facts tell
  Seq<FactPath> paths{};
};

/// A `required when` field: how facts decide its condition, the number of its
/// value and the record that has it
struct Requirement {
  const Decision *condition = nullptr;
  std::size_t value = 0;
  std::size_t record = 0;
};

/// The indices of requirements by a bigint, in the order of the bigints
using Compared = std::map<String, Seq<std::size_t>, BigIntLess,
                          Allocator<std::pair<const String, Seq<std::size_t>>>>;

/// The member of a variant that the uses of its name select while no tag is
/// known
struct Member {
  std::shared_ptr<MemberArms> arms{};
  /// Its node in the first of them, from its first use, which checks them
  std::size_t node = no_node;
  /// Whether every arm has it, and none may lack a value
  bool required = true;
  /// How the data show it, once a computed field has asked
  struct Shown {
    /// The paths of its variant whose facts narrow it, and the number of the
    /// record whose end has those facts
    Seq<FactPath> paths{};
    std::size_t settled = 0;
    /// Whether every arm that has it shows one schema
    bool agree = true;
    /// Whether an arm lacks it or shows it as optional
    bool lacking = false;
  };
  std::optional<Shown> shown{};
};

/// The names of a schema node with many fields or tags, each with the index
/// of its first, up to the number `count` that were there when it was last
/// asked
struct NameIndex {
  Map<String, std::size_t> first{};
  std::size_t count = 0;
};

/// The numbers of facts of a scope: those that always hold and the accepted
/// ones
using Assumptions = std::pair<std::size_t, std::size_t>;

/// A named reader and the entries and facts of each scope it sees
struct Definition {
  const Reader *reader = nullptr;
  Seq<std::size_t> snapshot{};
  Seq<std::size_t> always_snapshot{};
  Seq<std::size_t> accepted_snapshot{};
};

/// Where the statements of a scope write their fields
struct Target {
  /// The record whose fields they declare
  std::size_t record = 0;
  /// The level of the scope that a line block or pattern adds its fields
  /// to, besides its own
  std::optional<std::size_t> enclosing{};
  /// Whether they are in a fresh scope, as an instance body is, whose names
  /// shadow those of the enclosing scope and collide only with the record's
  /// fields
  bool fresh = false;
};

/// A library namespace as the reader spec sees it
struct Namespace {
  std::string_view name;
  std::span<const Library::Constant> constants;
};

/// Prepares one reader spec
class Preparer {
public:
  Preparer(std::span<const Library> libraries, const Text &spec);

  Plan plan(const SpecSyntax &syntax);
  /// Return the place of `error`, found where preparation has come, among
  /// the errors of the reader spec: an error in the definition of a reader
  /// comes no earlier than the statement that uses it
  [[nodiscard]] std::size_t place(const Error &error) const {
    const auto &span = error.spec_span();
    return span ? std::max(span->start, reached_) : reached_;
  }

private:
  [[noreturn]] void fail(ErrorCode code, std::string_view message,
                         Bytes range) const;

  // Libraries
  void check_libraries(std::span<const Library> libraries);
  [[nodiscard]] const Namespace *find_namespace(std::string_view name) const;

  // Schema
  std::size_t add_node(Kind kind);
  [[nodiscard]] const SchemaNode &node(std::size_t i) const {
    return schema_.nodes[i];
  }
  void add_field(std::size_t record, std::string_view name, std::size_t child);
  void add_element(std::size_t collection, std::size_t element);
  /// Return the index of the field or tag `name` of `node`, if it has one
  [[nodiscard]] std::optional<std::size_t> find_name(std::size_t node,
                                                     std::string_view name);
  /// Drop the nodes after the first `kept`, and what is known of them
  void drop_nodes(std::size_t kept);
  /// Make the values of `node` optional
  void make_optional(std::size_t node);
  /// Return a kept copy of the subtree of `node`, whose values come from
  /// elsewhere, with its declared schema if `declared` and otherwise the
  /// schema its data show
  std::size_t copy_node(std::size_t node, bool declared);
  /// Drop the places of the ints of the subtree of `node`: a computed
  /// value is unscaled
  void unscale(std::size_t node);
  /// Return whether the subtrees of `a` and `b` have one declared schema,
  /// whether a value may be absent at their roots included if `presence`
  [[nodiscard]] bool same_schema(std::size_t a, std::size_t b,
                                 bool presence = true) const;
  /// Return a kept column tree for the values of `type` inside its layers
  /// from `layer` on
  std::size_t type_node(const Type &type, std::size_t layer);
  /// Keep the input location of each value of `node` and of the elements
  /// of its arrays and matrices, which can locate a failed check
  void keep(std::size_t node);
  /// Keep the input location of each value of the subtree of `node`
  void keep_tree(std::size_t node);

  // Scopes
  void push_scope() { scopes_.emplace_back(); }
  void pop_scope() { scopes_.pop_back(); }
  [[nodiscard]] std::size_t level() const { return scopes_.size() - 1; }
  [[nodiscard]] const Entry *lookup(std::string_view name,
                                    std::size_t &level) const;
  std::size_t bind_value(std::string_view name, Type type);
  /// Add the field `name` with the node `node` to `record`, bind it in the
  /// innermost scope and return its entry
  Entry &declare_field(std::string_view name, std::size_t record,
                       std::size_t node);
  [[nodiscard]] const Entry *entry_at(std::size_t level,
                                      std::size_t slot) const;
  void bindable(const Name &name) const;
  void declarable(const Name &name, const Target &target);
  /// End the innermost scope, whose statements belong to the record of the
  /// scope around it, and keep its facts there
  void pop_into_enclosing();
  /// Assume in the innermost scope the facts of a boolean with the value
  /// `holds`. One that contradicts the facts before it adds nothing
  void assume(const Facts &facts, bool holds);
  /// Return the number of facts of the innermost scope, and drop those after
  /// the first `kept`
  [[nodiscard]] Assumptions assumptions() const {
    return {scopes_.back().always.size(), scopes_.back().accepted.size()};
  }
  void forget(const Assumptions &kept) {
    scopes_.back().always.truncate(kept.first);
    scopes_.back().accepted.truncate(kept.second);
  }
  /// Return the facts visible in every scope, outermost first, with those
  /// of the checks of an instance if `accepted`
  [[nodiscard]] KnownFacts visible_facts(bool accepted) const;
  /// Return the arm of the variant at `path` that a visible tag fact gives,
  /// also one that the checks of an instance establish if `accepted`
  [[nodiscard]] std::optional<std::size_t> known_tag(const FactPath &path,
                                                     bool accepted) const;

  // Statements and readers
  PlanInstances instances(const InstanceBlock &block, std::size_t root);
  /// Note that preparation has come to `position` of the reader spec
  void reach(std::size_t position) { reached_ = std::max(reached_, position); }
  Seq<Node<PlanStmt>> statements(const Seq<Node<Stmt>> &body,
                                 const Target &target, LineContext context);
  Node<PlanStmt> statement(const Stmt &stmt, const Target &target,
                           LineContext context);
  Node<PlanStmt> read(const Stmt &stmt, const Target &target,
                      LineContext context);
  Node<PlanStmt> computed(const Stmt &stmt, const Target &target);
  Node<PlanStmt> check(const Stmt &stmt, const Target &target);
  Node<PlanStmt> param(const Stmt &stmt, const Target &target);
  Node<PlanExpr> check_location(const Expr &expr);
  void define(const Stmt &stmt, const Target &target);
  std::size_t add_definition(const Stmt &stmt);
  Node<PlanStmt> line_statement(const Stmt &stmt, const Target &target,
                                LineContext context);
  void line_boundary(Bytes keyword, LineContext context) const;
  Node<PlanReader> reader(const Reader &reader, LineContext context);
  Node<PlanReader> scalar(const Reader &reader, LineContext context,
                          bool stored);
  Node<PlanReader> named(const Reader &reader, LineContext context);
  Node<PlanReader> expand(std::size_t definition, LineContext context);
  Node<PlanReader> repeat(const Reader &reader, LineContext context);
  void finish_repeat(const Reader &reader, PlanReader &plan,
                     LineContext context) const;
  Node<PlanReader> matrix(const Reader &reader, LineContext context);
  void layout(const Reader &reader, PlanReader &plan);
  [[nodiscard]] Seq<std::size_t>
  columns_at(std::size_t node, const Seq<PlanPathStep> &steps) const;
  Node<PlanReader> keyed_rows(const Reader &reader, LineContext context);
  // Conditional readers (prepare_conditional.cpp)
  Node<PlanReader> conditional(const Reader &reader, LineContext context);
  void share_columns(const Reader &reader, PlanReader &plan, std::size_t mark);
  /// Point the columns of the else reader `plan`, whose nodes start at
  /// `mark`, at the nodes of the then reader that `nodes` maps them to
  void remap(PlanReader &plan, const Seq<std::size_t> &nodes,
             std::size_t mark) const;
  void remap(PlanStmt &plan, const Seq<std::size_t> &nodes,
             std::size_t mark) const;
  void until(const Reader &reader, PlanReader &plan, LineContext context) const;
  Node<PlanReader> pattern_reader(const Reader &reader, LineContext context);
  /// Prepare the parts `parts` of the pattern string at `literal`
  Seq<PlanPatternPart> pattern(const Seq<PatternPart> &parts, Bytes literal,
                               const Target &target);
  // Choices (prepare_choice.cpp)
  Node<PlanReader> choice(const Reader &reader, LineContext context);
  void start_branch(const Reader &reader, const Branch &branch,
                    PlanReader &plan, LineContext context);
  void branch(const Branch &branch, PlanReader &choice, LineContext context);
  void token_pattern(const Branch &branch,
                     const Seq<PlanPatternPart> &parts) const;
  Node<PlanReader> vocabulary(const Reader &reader);
  Node<PlanReader> chars(const Reader &reader, LineContext context);
  [[nodiscard]] std::optional<std::int64_t> index_base(const Reader &reader,
                                                       std::size_t count) const;
  /// Prepare the bounds of a numeric range of `plan`, which decide whether
  /// it reads ints, bigints or floats, and return the kind of its values
  Kind range(const Reader &reader, PlanReader &plan);
  void decimal(const Reader &reader, PlanReader &plan);
  void layouts(const Reader &reader, PlanReader &plan) const;

  // Sections (prepare_sections.cpp)
  Node<PlanStmt> sections(const Stmt &stmt, const Target &target,
                          LineContext context);
  void terminator(const Stmt &stmt, PlanSections &plan, const Target &target);
  void arm_of(const Arm &arm, PlanSections &plan, const Target &target,
              LineContext context);
  /// Note a use at `range` of the value `entry`. A use of an earlier arm in a
  /// later arm of the same sections makes it a prerequisite, wherever in that
  /// arm the use stands, also in a branch or a named reader that might not run
  void use_arm(const Entry &entry, Bytes range);
  Node<PlanExpr> requirement(const Expr &expr, const Decision *&decision);
  void arm(const Arm &arm, PlanArm &plan, const Target &target,
           LineContext context);
  static void add_label(PlanArm &plan, const Label &label);
  void occurrence(const Arm &arm, PlanArm &plan);
  void keyed(const Arm &arm, PlanArm &plan);
  /// Return the spelling of the number literal at `range`, with its sign
  [[nodiscard]] String number_spelling(Bytes range) const;
  [[nodiscard]] DefaultValue default_value(const Arm &arm,
                                           const PlanReader &reader) const;
  void disjoint(const PlanSections &plan) const;
  void commit(PlanSections &plan, Bytes literal) const;

  // Expressions (prepare_expressions.cpp)
  Typed expression(const Expr &expr);
  [[nodiscard]] Typed literal(const Expr &expr);
  Typed unary(const Expr &expr);
  Typed binary(const Expr &expr);
  Typed path(const Expr &expr);
  Typed start(const Expr &expr, const Entry &entry, std::size_t level);
  void select_element(Typed &typed, const PathStep &step) const;
  /// Let `place` name the element that `subscript` selects, which only a
  /// literal index names. After a projection that is an element of the first
  /// array that it goes through.
  static void index_place(std::optional<FactPath> &place,
                          const PlanExpr &subscript);
  static void add_subscript(PlanExpr &path, const PathStep &step,
                            std::size_t end, Node<PlanExpr> subscript);
  void select_field(Typed &typed, const PathStep &step);
  Typed qualified(const Expr &expr);
  Typed call(const Expr &expr);
  Typed quantifier(const Expr &expr, const Name &binder);
  void bind_elements(const Expr &expr, const Name &binder, const Type &source);
  Node<PlanExpr> filter(const Expr &expr);
  // Each of these prepares `expr` from its prepared operands, which it may
  // move from
  Typed negation(const Expr &expr, Typed &operand) const;
  Typed complement(const Expr &expr, Typed &operand);
  Typed tag_test(const Expr &expr, Typed &operand);
  Typed arithmetic(const Expr &expr, Typed &left, Typed &right) const;
  Typed comparison(const Expr &expr, Typed &left, Typed &right);
  Typed logical(const Expr &expr, Typed &left, Typed &right);
  Typed present(const Expr &expr, Typed &arg);
  Typed aggregate(const Expr &expr, Typed &arg) const;
  Typed rounding(const Expr &expr, Typed &arg) const;
  Typed flatten(const Expr &expr, Typed &arg) const;
  Typed quantified(const Expr &expr, Typed &source, Typed &body) const;
  /// Replace `type` by the type of its field `step`, a member of the arm
  /// `known` alone of a variant if a tag fact gives it, and return the step
  PlanPathStep field_step(Type &type, const PathStep &step,
                          std::optional<std::size_t> known);
  PlanPathStep member_step(Seq<Layer> layers, std::size_t variant, Type &type,
                           const PathStep &step,
                           std::optional<std::size_t> known);
  /// Return the member at `step` of the variant `variant`, on whose schema
  /// its arms must agree, or null if no arm has it
  const Member *member(std::size_t variant, const PathStep &step);
  /// Return the members of the complete variant `variant`
  Map<String, Member> &members(std::size_t variant);
  /// Prepare the int `expr`; an expression of another type selects `range`,
  /// with the message `needs`
  Node<PlanExpr> integer(const Expr &expr, Bytes range,
                         std::string_view needs = "an integer is needed here");
  Typed condition(const Expr &expr);
  /// Keep `decision` for as long as this prepares
  const Decision *decided(Decision decision);
  /// Add the `facts` of a passed check to those of the rest of the scope. One
  /// that contradicts the facts before it adds nothing
  void establish(const Facts &facts, const Target &target);
  /// Add the requirement `requirement`
  void require(Requirement requirement);
  /// Add the fact that each `required when` field of the record of `target`
  /// is present whose condition the visible facts decide true, of the
  /// requirements after the first `first`. It is one for those after it. A
  /// later check visits those that its own facts can decide, so each fact
  /// counts from where it is established.
  void require_decided(std::size_t first, const Target &target);
  /// Add to `guaranteed` the presence of each `required when` field of the
  /// record of `target` whose condition `known`, the visible facts `visible`
  /// followed by `guaranteed`, decide true, where it can decide others
  void require_guaranteed(FactList &guaranteed, const KnownFacts &visible,
                          const KnownFacts &known, const Target &target);
  /// Return the requirements of `record` that `fact` can help to decide, in
  /// ascending order
  [[nodiscard]] Seq<std::size_t> decided_by(const FactPath &fact,
                                            const KnownFacts &visible,
                                            std::size_t record) const;
  /// Return the requirements of `record` that `fact`, a bound, can help to
  /// decide where `known` or no bound was known before: those that compare
  /// its value with an integer from the one bound to the other. The earlier
  /// bound decides an order comparison with any integer that it excludes,
  /// and equality too. Each requirement thus counts once for each bound that
  /// passes it, however many checks tighten the bounds.
  [[nodiscard]] Set<std::size_t> newly_compared(const FactPath &fact,
                                                const FactPath *known,
                                                std::size_t record) const;
  /// Return the fact that the field of the requirement `index` is present if
  /// `decider` decides its condition true, unless it is one already
  std::optional<FactPath> require_if_decided(std::size_t index,
                                             Decider &decider) const;

  // The schema of the data (prepare_settle.cpp)
  /// Give each field of `record`, which ends here, its schema in the data: a
  /// field that a path computes has the one of the values there, and the
  /// visible facts narrow it
  void settle(std::size_t record);
  /// Give the field that stands at `column` and computes the values at the
  /// path `origin` the schema that the data show there
  void deliver(std::size_t column, const FactPath &origin,
               const KnownFacts &known);
  /// Return what the data show of the values at `place`, or nothing where
  /// checks that contradict each other leave no arm that has them
  std::optional<View> view(const FactPath &place, const KnownFacts &known);
  /// Move `view` to what `step` selects from its values, one of which is at
  /// `at`, and return whether one may be absent, or nothing as `view` does
  std::optional<bool> select(View &view, const FactStep &step,
                             const FactPath &at, const KnownFacts &known);
  /// Do so for a member of a variant that has the arm `tag` if one is known
  std::optional<bool> select_member(View &view, const FactStep &step,
                                    std::optional<std::size_t> tag,
                                    const KnownFacts &known);
  /// Move `view` to the child `child` of its node, which `step` selects
  bool enter(View &view, std::size_t child, const FactStep &step,
             const KnownFacts &known) const;
  /// Return how the data show `member`, which `step` selects from the variant
  /// `variant` that `paths` name
  const Member::Shown &shown(Member &member, std::size_t variant,
                             const Seq<FactPath> &paths, const FactStep &step,
                             const KnownFacts &known) const;
  /// Return whether the data show one schema for the values of `a` and `b`,
  /// which `paths` name
  [[nodiscard]] bool same_shown(std::size_t a, std::size_t b,
                                const Seq<FactPath> &paths,
                                const KnownFacts &known) const;
  /// Return whether the fields `a` and `b`, which `step` selects from values
  /// that `paths` name, show one schema and both or neither as optional
  [[nodiscard]] bool same_field(std::size_t a, std::size_t b,
                                const Seq<FactPath> &paths,
                                const FactStep &step,
                                const KnownFacts &known) const;
  /// Return whether the subtree of `node` has the kinds and names of that of
  /// `column`
  [[nodiscard]] bool same_shape(std::size_t node, std::size_t column) const;
  /// Let the data show the subtree of `column` as that of `node`, or as
  /// declared there if `declared`
  void show(std::size_t column, std::size_t node, bool declared);
  /// Narrow the subtree of `node`, whose values are at `path`, to what the
  /// facts tell: required values, and of a variant with a known tag that arm
  /// alone. A fact about a single element does not narrow the schema that all
  /// elements share. `path` is the same afterwards.
  void narrow(std::size_t node, FactPath &path, const KnownFacts &known);
  /// Forget how the data show the members of the variant `variant`
  void forget_shown(std::size_t variant);

  // Types (prepare_expressions.cpp)
  [[nodiscard]] Type node_type(std::size_t node) const;
  [[nodiscard]] bool is_integer(const Type &type) const;
  [[nodiscard]] bool is_float(const Type &type) const;
  [[nodiscard]] bool is_bigint(const Type &type) const;
  [[nodiscard]] bool is_boolean(const Type &type) const;
  /// Return the operand type of a scalar of `type`, if it is one
  [[nodiscard]] std::optional<Operand> operand_of(const Type &type) const;
  [[nodiscard]] bool is_string(const Type &type) const;
  [[nodiscard]] bool is_kind(const Type &type, Kind kind) const;
  [[nodiscard]] std::optional<Type> element_type(const Type &type) const;
  /// Return the type of the elements of an array, or of the rows of a
  /// matrix, each an array of its cells
  [[nodiscard]] std::optional<Type> rows_or_elements(const Type &type) const;

  const Text &spec_;
  /// The error that the parser deferred, if there is one
  const Error *deferred_ = nullptr;
  /// How far into the reader spec preparation has come: the start of the
  /// last statement that it began, or the end of the body of `instances`
  std::size_t reached_ = 0;
  InputSettings input_;
  Seq<Namespace> namespaces_;
  Seq<Scope> scopes_;
  Seq<Definition> definitions_;
  SchemaTable schema_;
  Seq<bool> kept_;
  /// Every Decision, at an address of its own
  std::deque<Decision, Allocator<Decision>> decisions_;
  /// The `required when` fields declared so far
  Seq<Requirement> requirements_;
  /// The indices of the requirements by their record and the key of a fact
  /// that can decide them
  Map<std::pair<std::size_t, FactPath>, Seq<std::size_t>> decided_by_;
  /// The indices of the requirements by their record, the path of an integer
  /// or a size, and the bigints that their conditions compare it with
  Map<std::pair<std::size_t, FactPath>, Compared> compared_;
  /// The names of the nodes with many
  Map<std::size_t, NameIndex> names_;
  /// The members, by name, of each variant that a path has selected one of
  Map<std::size_t, Map<String, Member>> members_;
  /// The columns that layouts readers read, each with its table in the order
  /// of the words, so that equal tables compare equal
  Map<std::size_t, Seq<LayoutEntry>> layout_columns_;
  /// The bound values by their number
  Seq<Value> values_;
  /// The numbers of the values that are fields of each record that has not
  /// ended
  Map<std::size_t, Seq<std::size_t>> fields_;
  /// The number of records settled so far
  std::size_t settled_ = 0;
  std::size_t size_ = 0;
  /// The levels around the reader or expression being prepared, with named
  /// readers expanded
  std::size_t depth_ = 0;
  /// The `sections` statements around the reader being prepared, which can
  /// use the arms before its own, and the number of those begun so far
  Seq<OpenSections> sections_;
  std::size_t sections_begun_ = 0;
  /// Whether the statements belong to an instance, and whether the
  /// expression belongs to a check, which relies on the checks before it
  bool in_instance_ = false;
  bool checking_ = false;
  /// The names of the parameters
  Seq<String> params_;
};

} // namespace iris::detail
