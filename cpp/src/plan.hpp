#pragma once

#include "diagnostics.hpp"
#include "memory.hpp"
#include "prefixes.hpp"
#include "syntax.hpp"

#include <iris/data.hpp>
#include <iris/library.hpp>

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <limits>
#include <memory>
#include <optional>
#include <span>
#include <string_view>
#include <utility>

namespace iris::detail {

/// The index of no node
inline constexpr std::size_t no_node = std::numeric_limits<std::size_t>::max();

/**
 * The words of a vocabulary, alphabet or layouts reader, sorted, each with
 * its position in the reader
 *
 * Finding the word of a token costs a logarithmic number of comparisons
 * however many words the reader lists, and preparation finds a repeated
 * word in the same time. A sorted table, unlike a hash table, keeps that
 * bound for any words a reader spec chooses.
 */
class WordIndex {
public:
  /// Index `words`, in their order, and return the position of the first
  /// of them that repeats an earlier one, if one does
  template <class Words>
  std::optional<std::size_t> assign(const Words &words, auto spelling) {
    entries_.clear();
    std::size_t position = 0;
    for (const auto &word : words)
      entries_.emplace_back(String(std::invoke(spelling, word)), position++);
    std::ranges::sort(entries_);
    std::optional<std::size_t> repeated;
    for (std::size_t i = 1; i < entries_.size(); i++)
      if ((entries_[i].first == entries_[i - 1].first) &&
          (!repeated || (entries_[i].second < *repeated)))
        repeated = entries_[i].second;
    return repeated;
  }
  /// Return the position of `word`, if it is indexed
  [[nodiscard]] std::optional<std::size_t> find(std::string_view word) const {
    const auto found = std::ranges::lower_bound(
        entries_, word, std::less{},
        [](const auto &entry) { return std::string_view(entry.first); });
    if ((found == entries_.end()) || (std::string_view(found->first) != word))
      return std::nullopt;
    return found->second;
  }

private:
  /// The words in byte order, each with its position, the first of equal
  /// words first
  Seq<std::pair<String, std::size_t>> entries_;
};

/// A node of a schema. Every node is also the column that holds its values
/// in the data (see Columns).
///
/// The result of a discarded read `_: R` has nodes too, so that the paths of
/// its values can be found, but its record does not list it: its `parent`
/// is set, and it is not among the `children` of the parent. So do the
/// payloads of a keyed arm before they move to their keys.
///
/// A node whose values may be absent, an optional value in
/// spec/1.0/values.md, has `may_be_absent`, and its column keeps whether
/// each value is present. Its schema in the data is optional until a check
/// establishes that the values are present: `optional` is the schema the
/// data shows, which a check can clear (spec/1.0/values.md, what a
/// successful check establishes). Likewise `known_arm` is the one arm of a
/// variant that the data show after a check establishes its tag.
struct SchemaNode {
  Kind kind{};
  /// The places of an int read by a decimal reader, which the canonical
  /// schema shows; a computed int has none
  std::optional<int> places{};
  /// Whether a value may be absent, as declared
  bool may_be_absent = false;
  /// Whether the schema of the data shows the values as optional
  bool optional = false;
  /// The arm of a variant that every value has once a check establishes
  /// its tag, which the schema of the data then shows alone
  std::optional<std::size_t> known_arm{};
  /// The record, array, matrix or variant that holds this node, or no_node
  /// for the root
  std::size_t parent = no_node;
  /// The field names of a record, or the tags of a variant
  Seq<String> names{};
  /// The fields of a record, the element of an array, the cells of a
  /// matrix or the arm records of a variant
  Seq<std::size_t> children{};
};

/// The schema of a reader spec: its nodes in the order the reader writes
/// them, the root record first
struct SchemaTable {
  Seq<SchemaNode> nodes;
};

struct PlanExpr;

/// The kind of a step of a resolved path
enum class PathStepKind {
  Field,     ///< Select field `field` of a record, of the records of an
             ///< array or of a present optional record
  Subscript, ///< Select the element of an array that `subscript` gives
  Member,    ///< Select the field `name` of the selected arm of a variant,
             ///< which is absent when that arm has none
};

/// The arms of a variant that have a member, in order, each with the field
/// index of the member in its record
using MemberArms = Seq<std::pair<std::size_t, std::size_t>>;

/// A step of a resolved path
struct PlanPathStep {
  PathStepKind kind{};
  std::size_t field = 0;
  /// The subscript and its brackets, which a bad index reports
  Node<PlanExpr> subscript{};
  Bytes range{};
  /// The path before a subscript, which must be present
  Bytes base{};
  /// The arms that have the member, which every use of it shares, and its
  /// name
  std::shared_ptr<const MemberArms> arms{};
  String name{};
};

/// A layer of a value around its elements or its present value
enum class Layer {
  Array,    ///< An array of values
  Optional, ///< A value that may be absent
};

/// The kind of a prepared expression
enum class PlanExprKind {
  Int,        ///< An integer known at preparation
  BigInt,     ///< A bigint literal
  Float,      ///< A float literal
  String,     ///< A string literal
  Bool,       ///< A boolean literal
  Path,       ///< A binding followed by steps through records and arrays
  Negate,     ///< Negation of a number
  Not,        ///< Negation of a boolean
  Arithmetic, ///< Checked arithmetic on two integers, or binary64
              ///< arithmetic on two floats
  Compare,    ///< A comparison of two scalars of one type
  Logical,    ///< `&&` or `||`, which evaluates its right operand only when
              ///< the left one does not decide
  Length,     ///< The number of Unicode scalar values of a string
  Aggregate,  ///< A function of the elements of one array level: `size`,
              ///< `sum`, `min`, `max` or `distinct`
  Present,    ///< Whether a value is present
  Flatten,    ///< The present elements of an array of optional values, or
              ///< the elements of an array of arrays
  Quantifier, ///< `all` or `any` over the elements of an array, or the
              ///< sum of a term over them, each bound in a scope of its own
  Round,      ///< `floor`, `ceil` or `round` of a float, an int
  TagTest,    ///< Whether a variant has the arm `arm`
};

/// The type of the operands of a negation, an arithmetic operation, a
/// comparison or an aggregate
enum class Operand { Int, BigInt, Float, String, Bool };

/// A prepared expression
struct PlanExpr {
  PlanExprKind kind{};
  Bytes range{};
  /// The value of an integer
  std::int64_t value = 0;
  /// The value of a float literal
  double number = 0.0;
  /// The type of the operands, or of the elements of an aggregate
  Operand operand = Operand::Int;
  /// The text of a string literal, or the canonical text of a bigint
  String text{};
  /// The value of a boolean literal
  bool truth = false;
  /// The scope level and slot of the binding a path starts from, or the
  /// scope level of the binder of a quantifier
  std::size_t level = 0;
  std::size_t slot = 0;
  /// The steps of a path
  Seq<PlanPathStep> steps{};
  /// The operator of an operation
  Comparison comparison = Comparison::Equal;
  Arithmetic arithmetic = Arithmetic::Add;
  Logical logical = Logical::And;
  /// The function of an aggregate, quantifier or rounding
  Function function = Function::Sum;
  /// The arm that a tag test tests for
  std::size_t arm = 0;
  /// The layer that a flatten removes from the elements of its array
  Layer layer = Layer::Array;
  /// The operator, or the function name of a call
  Bytes op{};
  /// The operands of an operation, or the operand of a negation, the
  /// string of a length or the argument of a function in `left`; the array
  /// of a quantifier in `left` and its condition in `right`
  Node<PlanExpr> left{};
  Node<PlanExpr> right{};
  /// The `where` filter of a quantifier, if it has one
  Node<PlanExpr> filter{};
};

struct PlanStmt;
struct PlanPatternPart;
struct PlanBranch;

/// The kind of a prepared reader. A named reader is prepared as its
/// definition, once for each use.
enum class PlanReaderKind {
  Scalar,      ///< One token, or a part of a bounded line
  Block,       ///< A record of statements
  Repeat,      ///< An array
  Line,        ///< A reader bounded to one line
  Pattern,     ///< A record of the captures of a line pattern
  Matrix,      ///< Rows of numeric cells within a row boundary, or a triangle
               ///< of them in a packed layout
  Conditional, ///< One of two readers of one schema, which write the same
               ///< columns, as a condition decides
  Keyed,       ///< Lines of records placed by their keys
  Choice,      ///< The arm of a variant whose branch first matches the next
               ///< token or line by spelling
  Chars,       ///< The rest of a bounded line, an array of one element for
               ///< each Unicode scalar value
};

/// What a scalar reader reads and how it converts it
enum class ScalarKind {
  Int,        ///< A token, converted to an integer
  BigInt,     ///< A token, converted to an exact bigint
  Float,      ///< A token, converted to the nearest binary64 number
  Decimal,    ///< A token with a fraction, scaled exactly to an integer
  Layouts,    ///< A token that must be a word of the layouts, as a string
  Word,       ///< A token, as a string
  Rest,       ///< The rest of a bounded line, without its outer blanks
  Raw,        ///< The rest of a bounded line as it is
  Vocabulary, ///< A token that must be one of the words, as a string or
              ///< as the index base plus its position
};

/// Where an element of an open repetition starts reading, which decides
/// whether there is a next one (spec/1.0/reading.md, repetition)
enum class StartMode {
  Token, ///< At the next token
  Line,  ///< At the next line boundary
};

/// A prepared reader. A reader that writes values writes them to the column
/// of its node; the reader of a count writes none.
struct PlanReader {
  PlanReaderKind kind{};
  /// The span that errors of the reader report
  Bytes range{};
  /// What a scalar reader reads
  ScalarKind scalar = ScalarKind::Int;
  /// The bounds of a numeric reader, absent when open, and whether each
  /// excludes its value. The bounds of a decimal bound its scaled integer,
  /// and those of a bigint reader are bigints.
  Node<PlanExpr> lower{};
  Node<PlanExpr> upper{};
  bool lower_exclusive = false;
  bool exclusive = false;
  /// The places of a decimal
  int places = 0;
  /// The `subtract` keyword of an integer reader, and the amount
  Bytes subtract{};
  Node<PlanExpr> adjustment{};
  /// The statements of a block
  Seq<Node<PlanStmt>> body{};
  /// How a repetition counts its elements
  RepeatForm form = RepeatForm::Count;
  /// The evaluated count of a repetition, or the reader of its count
  Node<PlanExpr> count{};
  Node<PlanReader> count_reader{};
  /// The brackets `[]` of an open repetition, or the `until` keyword of a
  /// delimited one
  Bytes delimiter{};
  /// The integer, bigint or string literal that ends a sentinel list
  Node<PlanExpr> sentinel{};
  /// Whether each element binds its index in a scope of its own
  bool indexed = false;
  /// Where an element of an open repetition starts, and the keyword of the
  /// line it starts there
  StartMode start = StartMode::Token;
  Bytes start_keyword{};
  /// The dimensions of a matrix, its row boundary and the keyword of the
  /// boundary
  Node<PlanExpr> row_count{};
  Node<PlanExpr> column_count{};
  RowBoundary boundary = RowBoundary::Free;
  Bytes boundary_keyword{};
  /// The element of a repetition, the reader of a line or the cell reader
  /// of a matrix
  Node<PlanReader> element{};
  /// The quoted string and the parts of a pattern
  Bytes literal{};
  Seq<PlanPatternPart> parts;
  /// The words of a vocabulary, or the symbols of the alphabet of `chars`,
  /// which has none when it reads every scalar
  Seq<String> words{};
  /// The words, or the words of the layouts, to find a token's among
  WordIndex word_index{};
  /// The base that the first word or symbol reads as, when they read as
  /// indices
  std::optional<std::int64_t> index_base{};
  /// The words of a layouts reader, or the layouts that the selector of a
  /// matrix chooses from
  Seq<LayoutEntry> layouts{};
  /// The value that names the cell order of a matrix, and the `layout`
  /// keyword
  Node<PlanExpr> layout{};
  Bytes layout_keyword{};
  /// The condition of a conditional, whose reader is `element` when it
  /// holds and `otherwise` when it fails
  Node<PlanExpr> condition{};
  Node<PlanReader> otherwise{};
  /// The `keyed` keyword of keyed rows and the key of their first row;
  /// `count` is the number of rows, `element` the block of a row, which
  /// writes a record column of its own, and `start_keyword` the `line`
  Bytes keyword{};
  std::int64_t base = 0;
  /// The branches of a choice, whose `keyword` is its `choice`, and whether
  /// they match whole lines rather than tokens
  Seq<PlanBranch> branches;
  bool whole_line = false;
  /// The index of each branch by the literal text its items start with, or
  /// empty when the branches are few and tested one by one
  Prefixes<std::size_t> leading{};
  /// The column the reader writes, or no_node for a count
  std::size_t column = no_node;
};

/// A part of a prepared pattern
struct PlanPatternPart {
  PatternPartKind kind{};
  /// The text of a literal
  String text{};
  /// Whether a blank run may be empty
  bool optional = false;
  /// The scalar reader of a capture, and its field name, which is empty
  /// for a discarded capture
  Node<PlanReader> reader{};
  String name{};
};

/// The kind of a prepared statement
enum class PlanStmtKind {
  Read,           ///< Read a field, or discard what a reader reads
  Compute,        ///< Compute a field
  Let,            ///< Bind a local value
  Check,          ///< Check a condition
  Expect,         ///< Consume one token equal to a literal
  SkipBlankLines, ///< Consume the blank lines at a line boundary
  LineOf,         ///< Consume a line of copies of one scalar
  LineBlock,      ///< Read a block bounded to one line into the record
  LinePattern,    ///< Match a line pattern into the record
  Sections,       ///< Read sections into the record
  Param,          ///< Bind a parameter: the caller's argument, or else the
                  ///< default
};

struct PlanSections;

/// A prepared statement
struct PlanStmt {
  PlanStmtKind kind{};
  /// The name of a field or binding, for error paths; empty for a discarded
  /// read
  String name{};
  /// The reader of a read, the pattern of a line pattern, or the token
  /// scalar reader of a parameter, which converts its argument and checks
  /// its value
  Node<PlanReader> reader{};
  /// The expression of a computed field, binding or check, or the default
  /// of a parameter
  Node<PlanExpr> expr{};
  /// The path whose value a failed check locates, if the check names one
  Node<PlanExpr> at{};
  /// The keyword of a check, `skip blank lines` or a line statement, or the
  /// name of a parameter
  Bytes keyword{};
  /// The message of a check
  String message{};
  /// The literal of `expect`, or the scalar of `line of`, and its quoted
  /// string
  String text{};
  Bytes literal{};
  /// The statements of a line block, which write the fields of the
  /// enclosing record
  Seq<Node<PlanStmt>> body{};
  /// The slots that the fields of a line block or pattern have in its own
  /// scope, in order, which the enclosing scope binds after it
  Seq<std::size_t> exports{};
  /// The column of a computed field
  std::size_t column = no_node;
  /// The arms and terminator of `sections`
  Node<PlanSections> sections{};
};

/// A prepared branch of a choice
struct PlanBranch {
  /// Whether it is the fallback, which has no pattern
  bool fallback = false;
  /// The quoted string and the parts of its pattern, whose captures are the
  /// first fields of its arm record
  Bytes literal{};
  Seq<PlanPatternPart> parts;
  /// The statements of its block, which write the rest of the record
  Seq<Node<PlanStmt>> body{};
  /// The record column of its arm
  std::size_t column = no_node;
};

/// How often the section of an arm occurs (spec/1.0/reading.md, sections)
enum class Occurrence {
  Required,     ///< Exactly once
  Default,      ///< At most once, with a default value otherwise
  Optional,     ///< At most once, its value absent otherwise
  Many,         ///< Any number of times, into an array
  Keyed,        ///< At most once for each key in a range, into an array whose
                ///< element for a missing key is the default or absent
  RequiredWhen, ///< At most once, its value absent otherwise, and once when
                ///< a condition holds as the sections close
};

/// A label of an arm, with its runs of blanks normalized
struct PlanLabel {
  String text{};
  /// The quoted string
  Bytes range{};
};

/// The literal of `default`: an integer, a bigint in its canonical text,
/// or a string
struct DefaultValue {
  /// Whether it is an integer, a decimal in its units included, a bigint
  /// or a float; otherwise it is a word
  bool integer = false;
  bool bigint = false;
  bool floating = false;
  std::int64_t value = 0;
  double number = 0.0;
  String text{};
  Bytes range{};
};

/// A prepared arm of `sections`
struct PlanArm {
  Occurrence occurrence{};
  /// The field name, or empty when the arm discards what it reads
  String name{};
  /// The column of the field: the column of the reader, or of the array
  /// of a many or keyed arm
  std::size_t column = no_node;
  Seq<PlanLabel> labels{};
  /// Whether the payload follows the header line
  bool after = false;
  /// The reader of the payload. The payloads of a keyed arm go to columns
  /// of their own, which move to the keyed array when the sections close.
  Node<PlanReader> reader{};
  std::optional<DefaultValue> default_value{};
  /// The `keyed` keyword and the bounds of the keys of a keyed arm
  Bytes keyed{};
  Node<PlanExpr> lower{};
  Node<PlanExpr> upper{};
  /// The condition of a `required when` arm
  Node<PlanExpr> condition{};
  /// The earlier arms whose values this arm uses, which must occur or
  /// settle before its header
  Seq<std::size_t> prerequisites{};
};

/// How a line commits to the terminator of `sections`
enum class Commit {
  Word,    ///< Its first token, up to a colon, is the word
  Integer, ///< Its first token is an integer
};

/// A prepared `sections` statement
struct PlanSections {
  /// The `sections` keyword
  Bytes keyword{};
  /// The terminator line, its `until` keyword, and how a line commits to
  /// it; no pattern for `until eof`
  Node<PlanReader> terminator{};
  Bytes until{};
  Commit commit = Commit::Word;
  String commit_word{};
  bool skip_other = false;
  Seq<PlanArm> arms{};
  /// The labels of the arms, each with the index of its arm and its own
  /// among the labels of the arm
  Prefixes<std::pair<std::size_t, std::size_t>> labels{};
};

/// The prepared `instances` statement (spec/1.0/reading.md, whole files and
/// instances): its body is read once for each instance, in a scope inside
/// the prefix's, and writes the fields after the prefix's
struct PlanInstances {
  /// The `instances` keyword
  Bytes keyword{};
  /// The count, evaluated after the prefix, or absent when the instances
  /// go on while input remains
  Node<PlanExpr> count{};
  /// Where an uncounted body starts reading, which decides whether another
  /// instance follows, and the keyword of the line it starts there
  StartMode start = StartMode::Token;
  Bytes start_keyword{};
  Seq<Node<PlanStmt>> body{};
  /// The first column of the body: its fields, their values and its
  /// discarded reads, which each instance clears for the next
  std::size_t first_column = 0;
  /// The key of an instance, if it has one, an int or a string that may be
  /// absent
  Node<PlanExpr> key{};
  Kind key_kind = Kind::Int;
};

/// A prepared reader spec: what reading executes, and the schema of what it
/// writes
struct Plan {
  /// The format name
  std::optional<String> format;
  /// The settings that shape the input
  InputSettings input;
  /// The schema, which the data read with this plan share
  std::shared_ptr<const SchemaTable> schema;
  /// The outermost block, which writes the root record: all of it, or the
  /// prefix before the instances
  Node<PlanReader> root;
  /// The instances, if the reader spec reads them
  std::optional<PlanInstances> instances;
  /// For each column, whether reading keeps the input location of each of
  /// its values, which a failed check can select
  Seq<bool> kept;
  /// The number of statements, readers and expressions
  std::size_t size = 0;
  /// The names of the parameters, in declaration order
  Seq<String> params;
};

/// Prepare the parsed reader spec `syntax` of `spec` with the host
/// libraries `libraries`. Throws Error for every source error.
Plan prepare(const SpecSyntax &syntax, std::span<const Library> libraries,
             const Text &spec);

} // namespace iris::detail
