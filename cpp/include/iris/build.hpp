#pragma once

/**
 * @file
 * Build Iris 1.0 reader specs in C++, with typed handles to their fields
 *
 * An iris::build::SpecBuilder records statements that read like the text
 * they print:
 *
 *     SpecBuilder b;
 *     auto n = b.field("n").read(range({.from = 1}));
 *     auto [jobs, r1] = b.field("jobs").each(n).line().block([&](auto &s) {
 *       auto m = s.field("m").read(range({.from = 0}));
 *       return std::tuple{m};
 *     });
 *
 * prints `n: 1..` and `jobs: [n] line { m: 0.. }`. Each field statement
 * returns an iris::Field handle whose type says how iris::Data::get()
 * returns it: its value type, the number of arrays its path crosses and
 * whether it can be absent. Expressions are typed iris::build::Expr values
 * without numeric promotion, so an int is never compared with a float or a
 * string. SpecBuilder::build() prints the text, checks it with
 * iris::Spec::parse() and maps any failure to the call site of the statement
 * that caused it: every statement records its std::source_location.
 *
 * Statements are printed in the order in which they run, so give each its
 * own C++ statement and return the handles afterwards. C++ leaves the order
 * of function arguments open, and MSVC also runs the elements of a braced
 * `std::tuple{s.field("x").read(int_()), s.field("y").read(int_())}` in
 * another order than the one written.
 *
 * The paths and names of a builder's handles are interned for the life of
 * the program, so handles outlive the builder and every spec it built; each
 * distinct path is kept once. Building the same reader spec again therefore
 * retains nothing more, but a program that generates names without limit
 * grows without limit.
 */

#include <iris/data.hpp>
#include <iris/error.hpp>
#include <iris/export.hpp>
#include <iris/handle.hpp>
#include <iris/library.hpp>
#include <iris/spec.hpp>

#include <concepts>
#include <cstddef>
#include <cstdint>
#include <expected>
#include <initializer_list>
#include <memory>
#include <optional>
#include <source_location>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <type_traits>
#include <utility>
#include <vector>

namespace iris::build {

using iris::BigInt;
using iris::Dynamic;
using iris::dynamic_depth;
using iris::Field;
using iris::Matrix;
using iris::Presence;
using iris::Record;

/// The deepest handle with a static depth; one more array makes the depth
/// iris::dynamic_depth
inline constexpr std::size_t deepest_static = 8;

/// Which check of a builder failed. The language's own errors are Language.
enum class BuildErrorKind {
  /// A statement went to a block that was not the innermost open one, or a
  /// reader was left without its final part
  Scope,
  /// A handle came from another builder, or from a view
  Provenance,
  /// A name, string, number or pattern has no spelling in Iris text
  Printable,
  /// A handle cannot be named where it is used: it is out of reach, its
  /// first name is shadowed, or a capture is unbound or bound twice
  Reference,
  /// A Required handle whose field the success schema leaves optional
  Presence,
  /// A handle whose value type or depth differs from its field in the
  /// success schema, such as a computed array given the depth of its block
  Handle,
  /// The emitted text failed in iris::Spec::parse()
  Language,
};

namespace detail {

struct State;
using Shared = std::shared_ptr<State>;

/// Where a handle comes from: definition `definition` of the builder
/// `owner`, or, when `owner` is 0, the dotted path `path` written out
struct Origin {
  std::uint32_t owner = 0;
  std::uint32_t definition = 0;
  std::string_view path{};
};

enum class OpKind {
  Int,
  BigInt,
  Float,
  Str,
  Bool,
  Ref,
  Binder,
  Name,
  Library,
  Neg,
  Not,
  Binary,
  Is,
  Member,
  MemberOf,
  At,
  Call,
  Comprehension,
  Path,
  Index,
};

enum class BinaryOp {
  Or,
  And,
  Eq,
  Ne,
  Lt,
  Le,
  Gt,
  Ge,
  Add,
  Sub,
  Mul,
  Div,
  Rem
};

enum class Function {
  Size,
  Distinct,
  Sum,
  Min,
  Max,
  Flatten,
  Present,
  Floor,
  Ceil,
  Round,
};

enum class Quantifier { All, Any, Sum };

/// One postfix operation of an expression
struct Op {
  OpKind kind = OpKind::Int;
  std::int64_t integer = 0;
  double number = 0;
  /// BigInt digits, a string, a name, a tag, a member or a resolved path
  std::string text{};
  Origin origin{};
  BinaryOp binary = BinaryOp::Add;
  Function function = Function::Size;
  Quantifier quantifier = Quantifier::All;
  /// A binder's id, or an index's definition
  std::uint32_t binder = 0;
  /// Whether a binder ranges over one field, or a comprehension filters
  bool flag = false;
  /// The name a comprehension gives its binder, if any
  std::optional<std::string_view> name{};
};

using Ops = std::vector<Op>;

/// The precedence an expression is printed at. Count is the count of
/// `instances`: an atom, but not a path whose first name is `key`, which
/// would begin the key clause instead.
enum class Level { Expr, Sum, Atom, Count };

/// One piece of the emitted text. An InString token starts (`inside`) or
/// ends a capture's reader inside a pattern string, whose text is escaped
/// once more, since the reader is read from the decoded pattern.
struct Token {
  enum class Kind { Statement, Text, Expr, Open, Close, Slot, InString };
  Kind kind = Kind::Text;
  std::string text{};
  Ops ops{};
  Level level = Level::Expr;
  std::size_t slot = 0;
  std::source_location site{};
  bool inside = false;
};

using Tokens = std::vector<Token>;

[[nodiscard]] inline Token text_token(std::string text) {
  return {.kind = Token::Kind::Text, .text = std::move(text)};
}

[[nodiscard]] inline Token expr_token(Ops ops, Level level) {
  return {.kind = Token::Kind::Expr, .ops = std::move(ops), .level = level};
}

/// The depth after one more array
[[nodiscard]] constexpr std::size_t next_depth(std::size_t depth) {
  return (depth >= deepest_static) ? dynamic_depth : depth + 1;
}

/// The depth after `arrays` more arrays
[[nodiscard]] constexpr std::size_t raise(std::size_t depth,
                                          std::size_t arrays) {
  if (arrays == dynamic_depth)
    return dynamic_depth;
  for (std::size_t i = 0; i < arrays; i++)
    depth = next_depth(depth);
  return depth;
}

/// The value type of a field of value type `V` in an expression: a matrix
/// is indexed like an array of its cells
template <class V> struct InExpression {
  using Type = V;
};
template <class C> struct InExpression<Matrix<C>> {
  using Type = C;
};

/// The value types of expressions
template <class V>
concept ExprValue = std::same_as<V, std::int64_t> || std::same_as<V, BigInt> ||
                    std::same_as<V, double> || std::same_as<V, bool> ||
                    std::same_as<V, std::string> || std::same_as<V, Record> ||
                    std::same_as<V, Dynamic>;

/// Value types that convert into `To`: every type into itself, and a static
/// type into and out of Dynamic
template <class From, class To>
concept Coerces = ExprValue<From> && ExprValue<To> &&
                  (std::same_as<From, To> || std::same_as<From, Dynamic> ||
                   std::same_as<To, Dynamic>);

template <class V>
concept Additive = std::same_as<V, std::int64_t> || std::same_as<V, BigInt> ||
                   std::same_as<V, double> || std::same_as<V, Dynamic>;
template <class V>
concept Multiplicative = std::same_as<V, std::int64_t> ||
                         std::same_as<V, double> || std::same_as<V, Dynamic>;
template <class V>
concept Integral = std::same_as<V, std::int64_t> || std::same_as<V, Dynamic>;
template <class V>
concept Ordered = std::same_as<V, std::int64_t> || std::same_as<V, BigInt> ||
                  std::same_as<V, double> || std::same_as<V, std::string> ||
                  std::same_as<V, Dynamic>;
template <class V>
concept Equatable = ExprValue<V> && !std::same_as<V, Record>;
template <class V>
concept Logical = std::same_as<V, bool> || std::same_as<V, Dynamic>;
template <class V>
concept Fields = std::same_as<V, Record> || std::same_as<V, Dynamic>;

/// Host integers that are int literals
template <class T>
concept IntLiteral =
    std::integral<T> && !std::same_as<T, bool> && !std::same_as<T, char> &&
    !std::same_as<T, wchar_t> && !std::same_as<T, char8_t> &&
    !std::same_as<T, char16_t> && !std::same_as<T, char32_t> &&
    sizeof(T) <= sizeof(std::int64_t);

struct HandleOrigin;
using iris::detail::HandleAccess;

} // namespace detail

template <class V> class Expr;
template <class V> class Local;
template <class V> class Param;
template <class V> class Binder;
class Index;

namespace detail {

/// The value type of an expression-like `X`, and its operations
template <class X> struct ExprOf;

template <class V> struct ExprOf<Expr<V>> {
  using Value = V;
  static constexpr bool builder = true;
};
template <class V, std::size_t D, Presence P> struct ExprOf<Field<V, D, P>> {
  using Value = InExpression<V>::Type;
  static constexpr bool builder = true;
};
template <class V> struct ExprOf<Local<V>> {
  using Value = V;
  static constexpr bool builder = true;
};
template <class V> struct ExprOf<Param<V>> {
  using Value = V;
  static constexpr bool builder = true;
};
template <class V> struct ExprOf<Binder<V>> {
  using Value = V;
  static constexpr bool builder = true;
};
template <> struct ExprOf<Index> {
  using Value = std::int64_t;
  static constexpr bool builder = true;
};

/// The value type of the host literal `T`, or void
template <class T> struct LiteralOf {
  using Value = void;
};
template <> struct LiteralOf<bool> {
  using Value = bool;
};
template <IntLiteral T> struct LiteralOf<T> {
  using Value = std::int64_t;
};
template <std::floating_point T> struct LiteralOf<T> {
  using Value = double;
};

template <class T>
using LiteralValue =
    std::conditional_t<std::convertible_to<const T &, std::string_view> &&
                           !std::same_as<T, bool>,
                       std::string, typename LiteralOf<T>::Value>;

/// Builder expressions: expressions and handles, which have operators
template <class X>
concept Builder = requires { ExprOf<std::remove_cvref_t<X>>::builder; };

/// Host literals: integers, floats, bools and strings
template <class X>
concept Literal =
    !Builder<X> && !std::same_as<LiteralValue<std::remove_cvref_t<X>>, void>;

template <class X> struct ValueOfImpl {
  using Type = LiteralValue<std::remove_cvref_t<X>>;
};
template <Builder X> struct ValueOfImpl<X> {
  using Type = ExprOf<std::remove_cvref_t<X>>::Value;
};

/// The value type of the expression `X`
template <class X> using ValueOf = ValueOfImpl<X>::Type;

/// Anything that is an expression: a builder expression or a literal
template <class X>
concept IntoExpr = Builder<X> || Literal<X>;

/// Return the operations of the literal `value`
template <class T> Ops literal_ops(const T &value) {
  Op op;
  using Value = LiteralValue<std::remove_cvref_t<T>>;
  if constexpr (std::same_as<Value, bool>) {
    op.kind = OpKind::Bool;
    op.integer = value ? 1 : 0;
  } else if constexpr (std::same_as<Value, std::int64_t>) {
    op.kind = OpKind::Int;
    op.integer = static_cast<std::int64_t>(value);
  } else if constexpr (std::same_as<Value, double>) {
    op.kind = OpKind::Float;
    op.number = static_cast<double>(value);
  } else {
    op.kind = OpKind::Str;
    op.text = std::string(std::string_view(value));
  }
  return {std::move(op)};
}

/// Return the operations of the expression `x`
template <class X> Ops ops_of(const X &x);

} // namespace detail

/// An expression whose values have type `V`
///
/// A handle, a local, a parameter, a binder, an index, a host literal of
/// the same type, or any expression of type iris::Dynamic converts into one.
template <class V> class Expr {
public:
  /// The value type of the expression
  using Value = V;

  /// The expression `x`, whose type converts into `V`
  template <class X>
    requires detail::IntoExpr<X> && detail::Coerces<detail::ValueOf<X>, V> &&
             (!std::same_as<std::remove_cvref_t<X>, Expr>)
  Expr(const X &x) // NOLINT(google-explicit-constructor)
      : ops_(detail::ops_of(x)) {}

  /// The same expression, with its value type left to the reader spec
  [[nodiscard]] Expr<Dynamic> dynamic() const {
    return Expr<Dynamic>::from_ops(ops_);
  }

  /// `self is tag`: whether a variant has the arm `tag`
  [[nodiscard]] Expr<bool> is(std::string_view tag) const
    requires detail::Fields<V>;

  /// `self.name`, for a field that has no handle here
  [[nodiscard]] Expr<Dynamic> member(std::string_view name) const
    requires detail::Fields<V>;

  /// `self.path`: the path from this record to the field `field`
  template <class W, std::size_t D, Presence P>
  [[nodiscard]] Expr<typename detail::InExpression<W>::Type>
  get(const Field<W, D, P> &field) const
    requires detail::Fields<V>;

  /// `self[index]`
  [[nodiscard]] Expr operator[](const Expr<std::int64_t> &index) const;

  /// The postfix operations
  [[nodiscard]] const detail::Ops &ops() const { return ops_; }

  /// The expression of the operations `ops`
  [[nodiscard]] static Expr from_ops(detail::Ops ops) {
    Expr expr;
    expr.ops_ = std::move(ops);
    return expr;
  }

private:
  Expr() = default;

  detail::Ops ops_;
};

/// A `let` binding: a value used in expressions and absent from the result
template <class V> class Local {
public:
  /// The same local, without a static type
  [[nodiscard]] Local<Dynamic> dynamic() const {
    return Local<Dynamic>(origin_);
  }

private:
  friend struct detail::HandleOrigin;
  template <class> friend class Local;
  explicit Local(detail::Origin origin) : origin_(origin) {}
  detail::Origin origin_;
};

/// A parameter declared with `param`, which iris::Params::set() takes
template <class V> class Param {
public:
  /// The value type of the parameter
  using Value = V;
  /// A parameter is a single value
  static constexpr std::size_t depth = 0;

  /// The name of the parameter
  [[nodiscard]] std::string_view name() const { return name_; }

  /// The same parameter, without a static type
  [[nodiscard]] Param<Dynamic> dynamic() const { return {origin_, name_}; }

private:
  friend struct detail::HandleOrigin;
  template <class> friend class Param;
  Param(detail::Origin origin, std::string_view name)
      : origin_(origin), name_(name) {}
  detail::Origin origin_;
  std::string_view name_;
};

/// The binder of a comprehension, such as `x` in `all(x in xs: x > 0)`
template <class V> class Binder {
public:
  /// The same binder, without a static type
  [[nodiscard]] Binder<Dynamic> dynamic() const { return {id_, domain_}; }

private:
  friend struct detail::HandleOrigin;
  template <class> friend class Binder;
  template <class> friend class Over;
  Binder(std::uint32_t id, std::optional<detail::Origin> domain)
      : id_(id), domain_(domain) {}
  std::uint32_t id_;
  std::optional<detail::Origin> domain_;
};

/// The index of a counted array, as in `[n as i]`
class Index {
private:
  friend struct detail::HandleOrigin;
  explicit Index(detail::Origin origin) : origin_(origin) {}
  detail::Origin origin_;
};

namespace detail {

/// Make handles and read their origins
struct HandleOrigin {
  template <class V, std::size_t D, Presence P>
  static Origin of(const Field<V, D, P> &field) {
    const std::uint32_t owner = HandleAccess::owner(field);
    return {.owner = owner,
            .definition = HandleAccess::definition(field),
            .path = field.path()};
  }
  template <class V> static Origin of(const Local<V> &local) {
    return local.origin_;
  }
  template <class V> static Origin of(const Param<V> &param) {
    return param.origin_;
  }
  static Origin of(const Index &index) { return index.origin_; }
  template <class V> static Local<V> local(Origin origin) {
    return Local<V>(origin);
  }
  template <class V> static Param<V> param(Origin origin, std::string_view n) {
    return Param<V>(origin, n);
  }
  static Index index(Origin origin) { return Index(origin); }
  template <class V>
  static Binder<V> binder(std::uint32_t id, std::optional<Origin> domain) {
    return Binder<V>(id, domain);
  }
  template <class V> static Op binder_op(const Binder<V> &binder) {
    Op op;
    op.kind = OpKind::Binder;
    op.binder = binder.id_;
    if (binder.domain_) {
      op.origin = *binder.domain_;
      op.flag = true;
    }
    return op;
  }
};

/// A reference to the handle `origin`
[[nodiscard]] inline Op reference(Origin origin) {
  Op op;
  op.kind = OpKind::Ref;
  op.origin = origin;
  return op;
}

template <class X> Ops ops_of(const X &x) {
  using T = std::remove_cvref_t<X>;
  if constexpr (!Builder<T>) {
    return literal_ops(x);
  } else if constexpr (requires { x.ops(); }) {
    return x.ops();
  } else if constexpr (requires { HandleOrigin::binder_op(x); }) {
    return {HandleOrigin::binder_op(x)};
  } else {
    return {reference(HandleOrigin::of(x))};
  }
}

/// Return `x` followed by the operation `op`
template <class V, class X> Expr<V> then(const X &x, Op op) {
  Ops ops = ops_of(x);
  ops.push_back(std::move(op));
  return Expr<V>::from_ops(std::move(ops));
}

/// Return the binary operation `op` of `left` and `right`
template <class V, class L, class R>
Expr<V> binary(const L &left, const R &right, BinaryOp op) {
  Ops ops = ops_of(left);
  Ops more = ops_of(right);
  ops.insert(ops.end(), std::make_move_iterator(more.begin()),
             std::make_move_iterator(more.end()));
  Op operation;
  operation.kind = OpKind::Binary;
  operation.binary = op;
  ops.push_back(std::move(operation));
  return Expr<V>::from_ops(std::move(ops));
}

/// An expression of type `T` from `x`, whose value type converts into it
template <class T, class X>
concept Operand = IntoExpr<X> && Coerces<ValueOf<X>, T>;

/// Return an interned copy of `text`, which lives as long as the program
[[nodiscard]] IRIS_API std::string_view intern(std::string_view text);

[[nodiscard]] inline Op named_op(OpKind kind, std::string_view text) {
  Op op;
  op.kind = kind;
  op.text = std::string(text);
  return op;
}

/// The next id of a comprehension's binder
[[nodiscard]] IRIS_API std::uint32_t next_binder();

} // namespace detail

template <class V>
Expr<bool> Expr<V>::is(std::string_view tag) const
  requires detail::Fields<V>
{
  return detail::then<bool>(*this, detail::named_op(detail::OpKind::Is, tag));
}

template <class V>
Expr<Dynamic> Expr<V>::member(std::string_view name) const
  requires detail::Fields<V>
{
  return detail::then<Dynamic>(*this,
                               detail::named_op(detail::OpKind::Member, name));
}

template <class V>
template <class W, std::size_t D, Presence P>
Expr<typename detail::InExpression<W>::Type>
Expr<V>::get(const Field<W, D, P> &field) const
  requires detail::Fields<V>
{
  detail::Op op;
  op.kind = detail::OpKind::MemberOf;
  op.origin = detail::HandleOrigin::of(field);
  return detail::then<typename detail::InExpression<W>::Type>(*this,
                                                              std::move(op));
}

template <class V>
Expr<V> Expr<V>::operator[](const Expr<std::int64_t> &index) const {
  detail::Ops ops = ops_;
  ops.insert(ops.end(), index.ops().begin(), index.ops().end());
  ops.push_back({.kind = detail::OpKind::At});
  return from_ops(std::move(ops));
}

/// The expression `x`, such as a handle, as an Expr
template <detail::IntoExpr X> Expr<detail::ValueOf<X>> expr(const X &x) {
  return Expr<detail::ValueOf<X>>::from_ops(detail::ops_of(x));
}

/// A literal: `lit(3)`, `lit(1.5)`, `lit("x")` or `lit(true)`
template <detail::Literal L> Expr<detail::ValueOf<L>> lit(const L &value) {
  return expr(value);
}

/// A bigint literal from its decimal digits, with an optional leading `-`;
/// it prints with the `n` suffix
[[nodiscard]] inline Expr<BigInt> big(std::string_view digits) {
  return Expr<BigInt>::from_ops(
      {detail::named_op(detail::OpKind::BigInt, digits)});
}

/// A bigint literal of the integer `value`
template <detail::IntLiteral T> Expr<BigInt> big(T value) {
  return big(std::to_string(value));
}

/// The constant `name` of the host library `ns`, as `ns.name`, of the value
/// type `V`, which build() checks
template <detail::ExprValue V>
Expr<V> library(std::string_view ns, std::string_view name) {
  return Expr<V>::from_ops({detail::named_op(
      detail::OpKind::Library, std::string(ns) + '.' + std::string(name))});
}

/// A name written as given, for a binding that has no handle here, such as
/// a section arm that a condition names before its declaration
[[nodiscard]] inline Expr<Dynamic> name(std::string_view name) {
  return Expr<Dynamic>::from_ops(
      {detail::named_op(detail::OpKind::Name, name)});
}

/// `x is tag`
template <detail::IntoExpr X>
  requires detail::Fields<detail::ValueOf<X>>
Expr<bool> is(const X &x, std::string_view tag) {
  return expr(x).is(tag);
}

/// `x.name`, for a field that has no handle here
template <detail::IntoExpr X>
  requires detail::Fields<detail::ValueOf<X>>
Expr<Dynamic> member(const X &x, std::string_view name) {
  return expr(x).member(name);
}

/// `x.path`: the path from the record `x` to the field `field`
template <detail::IntoExpr X, class W, std::size_t D, Presence P>
  requires detail::Fields<detail::ValueOf<X>>
Expr<typename detail::InExpression<W>::Type> get(const X &x,
                                                 const Field<W, D, P> &field) {
  return expr(x).get(field);
}

/// `x[index]`
template <detail::IntoExpr X>
Expr<detail::ValueOf<X>> at(const X &x, const Expr<std::int64_t> &index) {
  return expr(x)[index];
}

/// `x` with its value type left to the reader spec
template <detail::IntoExpr X> Expr<Dynamic> dynamic(const X &x) {
  return expr(x).dynamic();
}

namespace detail {

template <class V, class X> Expr<V> call(const X &x, Function function) {
  Op op;
  op.kind = OpKind::Call;
  op.function = function;
  return then<V>(x, std::move(op));
}

} // namespace detail

/// `size(x)`: the number of elements, matrix rows or characters
template <detail::IntoExpr X> Expr<std::int64_t> size(const X &x) {
  return detail::call<std::int64_t>(x, detail::Function::Size);
}

/// `distinct(x)`
template <detail::IntoExpr X> Expr<bool> distinct(const X &x) {
  return detail::call<bool>(x, detail::Function::Distinct);
}

/// `present(x)`
template <detail::IntoExpr X> Expr<bool> present(const X &x) {
  return detail::call<bool>(x, detail::Function::Present);
}

/// `sum(x)`
template <detail::IntoExpr X>
  requires detail::Additive<detail::ValueOf<X>>
Expr<detail::ValueOf<X>> sum(const X &x) {
  return detail::call<detail::ValueOf<X>>(x, detail::Function::Sum);
}

/// `min(x)`
template <detail::IntoExpr X>
  requires detail::Ordered<detail::ValueOf<X>>
Expr<detail::ValueOf<X>> min(const X &x) {
  return detail::call<detail::ValueOf<X>>(x, detail::Function::Min);
}

/// `max(x)`
template <detail::IntoExpr X>
  requires detail::Ordered<detail::ValueOf<X>>
Expr<detail::ValueOf<X>> max(const X &x) {
  return detail::call<detail::ValueOf<X>>(x, detail::Function::Max);
}

/// `flatten(x)`
template <detail::IntoExpr X> Expr<detail::ValueOf<X>> flatten(const X &x) {
  return detail::call<detail::ValueOf<X>>(x, detail::Function::Flatten);
}

/// `floor(x)`
[[nodiscard]] inline Expr<std::int64_t> floor(const Expr<double> &x) {
  return detail::call<std::int64_t>(x, detail::Function::Floor);
}

/// `ceil(x)`
[[nodiscard]] inline Expr<std::int64_t> ceil(const Expr<double> &x) {
  return detail::call<std::int64_t>(x, detail::Function::Ceil);
}

/// `round(x)`
[[nodiscard]] inline Expr<std::int64_t> round(const Expr<double> &x) {
  return detail::call<std::int64_t>(x, detail::Function::Round);
}

/**
 * A comprehension being written: `f(x in domain where filter: body)`
 *
 * Make one with over(), and finish it with all(), any() or sum(), each of
 * which calls a function with the binder.
 */
template <class V> class Over {
public:
  /// Name the binder in the text; by default it gets a fresh name
  [[nodiscard]] Over named(std::string_view name) const {
    Over copy = *this;
    copy.name_ = detail::intern(name);
    return copy;
  }

  /// Keep only the elements for which `predicate` holds: `where p`
  template <class F>
    requires detail::Operand<bool, std::invoke_result_t<F &, Binder<V>>>
  [[nodiscard]] Over filter(F predicate) const {
    Over copy = *this;
    copy.filter_ = Expr<bool>(predicate(binder_)).ops();
    return copy;
  }

  /// `all(x in xs: p)`
  template <class F>
    requires detail::Operand<bool, std::invoke_result_t<F &, Binder<V>>>
  [[nodiscard]] Expr<bool> all(F predicate) const {
    return finish<bool>(detail::Quantifier::All,
                        Expr<bool>(predicate(binder_)).ops());
  }

  /// `any(x in xs: p)`
  template <class F>
    requires detail::Operand<bool, std::invoke_result_t<F &, Binder<V>>>
  [[nodiscard]] Expr<bool> any(F predicate) const {
    return finish<bool>(detail::Quantifier::Any,
                        Expr<bool>(predicate(binder_)).ops());
  }

  /// `sum(x in xs: e)`
  template <class F,
            class Body = detail::ValueOf<std::invoke_result_t<F &, Binder<V>>>>
    requires detail::Additive<Body>
  [[nodiscard]] Expr<Body> sum(F body) const {
    return finish<Body>(detail::Quantifier::Sum, detail::ops_of(body(binder_)));
  }

private:
  template <detail::IntoExpr X>
  friend Over<detail::ValueOf<X>> over(const X &domain);

  Over(detail::Ops domain, Binder<V> binder)
      : domain_(std::move(domain)), binder_(binder) {}

  template <class U>
  [[nodiscard]] Expr<U> finish(detail::Quantifier quantifier,
                               detail::Ops body) const {
    detail::Ops ops = domain_;
    if (filter_)
      ops.insert(ops.end(), filter_->begin(), filter_->end());
    ops.insert(ops.end(), std::make_move_iterator(body.begin()),
               std::make_move_iterator(body.end()));
    detail::Op op;
    op.kind = detail::OpKind::Comprehension;
    op.quantifier = quantifier;
    op.binder = detail::HandleOrigin::binder_op(binder_).binder;
    op.name = name_;
    op.flag = filter_.has_value();
    ops.push_back(std::move(op));
    return Expr<U>::from_ops(std::move(ops));
  }

  detail::Ops domain_;
  Binder<V> binder_;
  std::optional<std::string_view> name_;
  std::optional<detail::Ops> filter_;
};

/// A comprehension over the elements of `domain`, finished by Over::all(),
/// Over::any() or Over::sum()
template <detail::IntoExpr X> Over<detail::ValueOf<X>> over(const X &domain) {
  detail::Ops ops = detail::ops_of(domain);
  // A binder's elements are the records of the field that its domain ends
  // with, which its paths start from.
  std::optional<detail::Origin> field;
  if (((ops.size() == 1) && (ops.front().kind == detail::OpKind::Ref)) ||
      (!ops.empty() && (ops.back().kind == detail::OpKind::MemberOf)))
    field = ops.back().origin;
  return {std::move(ops), detail::HandleOrigin::binder<detail::ValueOf<X>>(
                              detail::next_binder(), field)};
}

/*
 * Operators. The left operand is a builder expression; the right one
 * converts into its value type, so an int never meets a float or a string.
 */

/// `left + right`
template <detail::Builder L, class R>
  requires detail::Additive<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<detail::ValueOf<L>> operator+(const L &left, const R &right) {
  return detail::binary<detail::ValueOf<L>>(left, right, detail::BinaryOp::Add);
}

/// `left - right`
template <detail::Builder L, class R>
  requires detail::Additive<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<detail::ValueOf<L>> operator-(const L &left, const R &right) {
  return detail::binary<detail::ValueOf<L>>(left, right, detail::BinaryOp::Sub);
}

/// `left * right`
template <detail::Builder L, class R>
  requires detail::Multiplicative<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<detail::ValueOf<L>> operator*(const L &left, const R &right) {
  return detail::binary<detail::ValueOf<L>>(left, right, detail::BinaryOp::Mul);
}

/// `left / right`
template <detail::Builder L, class R>
  requires detail::Multiplicative<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<detail::ValueOf<L>> operator/(const L &left, const R &right) {
  return detail::binary<detail::ValueOf<L>>(left, right, detail::BinaryOp::Div);
}

/// `left % right`
template <detail::Builder L, class R>
  requires detail::Integral<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<detail::ValueOf<L>> operator%(const L &left, const R &right) {
  return detail::binary<detail::ValueOf<L>>(left, right, detail::BinaryOp::Rem);
}

/// `left && right`
template <detail::Builder L, class R>
  requires detail::Logical<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<detail::ValueOf<L>> operator&&(const L &left, const R &right) {
  return detail::binary<detail::ValueOf<L>>(left, right, detail::BinaryOp::And);
}

/// `left || right`
template <detail::Builder L, class R>
  requires detail::Logical<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<detail::ValueOf<L>> operator||(const L &left, const R &right) {
  return detail::binary<detail::ValueOf<L>>(left, right, detail::BinaryOp::Or);
}

/// `left < right`
template <detail::Builder L, class R>
  requires detail::Ordered<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<bool> operator<(const L &left, const R &right) {
  return detail::binary<bool>(left, right, detail::BinaryOp::Lt);
}

/// `left <= right`
template <detail::Builder L, class R>
  requires detail::Ordered<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<bool> operator<=(const L &left, const R &right) {
  return detail::binary<bool>(left, right, detail::BinaryOp::Le);
}

/// `left > right`
template <detail::Builder L, class R>
  requires detail::Ordered<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<bool> operator>(const L &left, const R &right) {
  return detail::binary<bool>(left, right, detail::BinaryOp::Gt);
}

/// `left >= right`
template <detail::Builder L, class R>
  requires detail::Ordered<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<bool> operator>=(const L &left, const R &right) {
  return detail::binary<bool>(left, right, detail::BinaryOp::Ge);
}

/// `left == right`
template <detail::Builder L, class R>
  requires detail::Equatable<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<bool> operator==(const L &left, const R &right) {
  return detail::binary<bool>(left, right, detail::BinaryOp::Eq);
}

/// `left != right`
template <detail::Builder L, class R>
  requires detail::Equatable<detail::ValueOf<L>> &&
           detail::Operand<detail::ValueOf<L>, R>
Expr<bool> operator!=(const L &left, const R &right) {
  return detail::binary<bool>(left, right, detail::BinaryOp::Ne);
}

/// `-x`
template <detail::Builder X>
  requires detail::Additive<detail::ValueOf<X>>
Expr<detail::ValueOf<X>> operator-(const X &x) {
  return detail::then<detail::ValueOf<X>>(x, {.kind = detail::OpKind::Neg});
}

/// `!x`
template <detail::Builder X>
  requires detail::Logical<detail::ValueOf<X>>
Expr<detail::ValueOf<X>> operator!(const X &x) {
  return detail::then<detail::ValueOf<X>>(x, {.kind = detail::OpKind::Not});
}

/*
 * Readers
 */

/// The bounds of a range reader: `from` and either `below` (`a..<b`) or
/// `to` (`a..b`), each optional
template <class V> struct Bounds {
  /// The first value, inclusive
  std::optional<Expr<V>> from{};
  /// The end, exclusive: `from..<below`
  std::optional<Expr<V>> below{};
  /// The end, inclusive: `from..to`
  std::optional<Expr<V>> to{};
};

/// The bounds of an int range
using Range = Bounds<std::int64_t>;

namespace detail {

/// The tokens of `bounds`, at the call site `site` for a misuse
IRIS_API Tokens range_tokens(std::optional<Ops> from, std::optional<Ops> below,
                             std::optional<Ops> to);

template <class V> Tokens range_tokens(const Bounds<V> &bounds) {
  const auto ops = [](const std::optional<Expr<V>> &end) {
    return end ? std::optional<Ops>(end->ops()) : std::nullopt;
  };
  return range_tokens(ops(bounds.from), ops(bounds.below), ops(bounds.to));
}

/// `labels` as quoted strings joined by ` | `
IRIS_API std::string labels(std::initializer_list<std::string_view> labels);

/// `text` as an Iris string literal
IRIS_API std::string string_literal(std::string_view text);

} // namespace detail

/// A scalar reader, such as `int`, `0..<n` or `one of "a" | "b"`
template <class V> class Scalar {
public:
  /// The value type the reader reads
  using ReadValue = V;
  /// The arrays the reader adds to a field's depth
  static constexpr std::size_t arrays = 0;

  /// A reader of the tokens `tokens`, which the builder's functions make
  explicit Scalar(detail::Tokens tokens) : tokens_(std::move(tokens)) {}

  /// `subtract k`: the value read less `k`
  [[nodiscard]] Scalar subtract(const Expr<std::int64_t> &k) const
    requires std::same_as<V, std::int64_t>
  {
    Scalar copy = *this;
    copy.tokens_.push_back(detail::text_token(" subtract "));
    copy.tokens_.push_back(detail::expr_token(k.ops(), detail::Level::Atom));
    return copy;
  }

  /// `... as indices from b`: the position of the label, counting from `b`;
  /// applies to `one of`
  [[nodiscard]] Scalar<std::int64_t> as_indices_from(std::int64_t base) const
    requires std::same_as<V, std::string>
  {
    detail::Tokens tokens = tokens_;
    tokens.push_back(
        detail::text_token(" as indices from " + std::to_string(base)));
    return Scalar<std::int64_t>(std::move(tokens));
  }

  /// The tokens the reader prints
  [[nodiscard]] const detail::Tokens &tokens() const { return tokens_; }

private:
  detail::Tokens tokens_;
};

/// `int`
// NOLINTNEXTLINE(readability-identifier-naming): `int` is a keyword
[[nodiscard]] inline Scalar<std::int64_t> int_() {
  return Scalar<std::int64_t>({detail::text_token("int")});
}

/// `float`
// NOLINTNEXTLINE(readability-identifier-naming): `float` is a keyword
[[nodiscard]] inline Scalar<double> float_() {
  return Scalar<double>({detail::text_token("float")});
}

/// `bigint`
[[nodiscard]] inline Scalar<BigInt> bigint() {
  return Scalar<BigInt>({detail::text_token("bigint")});
}

/// `word`
[[nodiscard]] inline Scalar<std::string> word() {
  return Scalar<std::string>({detail::text_token("word")});
}

/// `rest`: the rest of the line
[[nodiscard]] inline Scalar<std::string> rest() {
  return Scalar<std::string>({detail::text_token("rest")});
}

/// `raw`: the line as it is
[[nodiscard]] inline Scalar<std::string> raw() {
  return Scalar<std::string>({detail::text_token("raw")});
}

/// An int reader restricted to a range: `range({.from = 0, .below = n})`
/// prints `0..<n`
[[nodiscard]] inline Scalar<std::int64_t> range(const Range &bounds) {
  return Scalar<std::int64_t>(detail::range_tokens(bounds));
}

/// A float reader restricted to a range
[[nodiscard]] inline Scalar<double> float_range(const Bounds<double> &bounds) {
  return Scalar<double>(detail::range_tokens(bounds));
}

/// A bigint reader restricted to a range
[[nodiscard]] inline Scalar<BigInt> bigint_range(const Bounds<BigInt> &bounds) {
  return Scalar<BigInt>(detail::range_tokens(bounds));
}

/// A decimal reader, with an optional bound
class Decimal {
public:
  /// The value type the reader reads: the integer scaled by its places
  using ReadValue = std::int64_t;
  /// The arrays the reader adds to a field's depth
  static constexpr std::size_t arrays = 0;

  /// `decimal(places)`
  explicit Decimal(unsigned places)
      : scalar_(
            {detail::text_token("decimal places " + std::to_string(places))}) {}

  /// `decimal places p < x`
  [[nodiscard]] Scalar<std::int64_t> lt(const Expr<std::int64_t> &x) const {
    return bound(" < ", x);
  }
  /// `decimal places p <= x`
  [[nodiscard]] Scalar<std::int64_t> le(const Expr<std::int64_t> &x) const {
    return bound(" <= ", x);
  }
  /// `decimal places p > x`
  [[nodiscard]] Scalar<std::int64_t> gt(const Expr<std::int64_t> &x) const {
    return bound(" > ", x);
  }
  /// `decimal places p >= x`
  [[nodiscard]] Scalar<std::int64_t> ge(const Expr<std::int64_t> &x) const {
    return bound(" >= ", x);
  }
  /// `decimal places p in a..b`, or `in a..<b` with `below`
  [[nodiscard]] Scalar<std::int64_t> within(const Range &bounds) const {
    detail::Tokens tokens = scalar_.tokens();
    tokens.push_back(detail::text_token(" in "));
    detail::Tokens range = detail::range_tokens(bounds);
    tokens.insert(tokens.end(), range.begin(), range.end());
    return Scalar<std::int64_t>(std::move(tokens));
  }
  /// The decimal reader without a bound
  [[nodiscard]] Scalar<std::int64_t> unbounded() const { return scalar_; }

  /// The tokens the reader prints
  [[nodiscard]] const detail::Tokens &tokens() const {
    return scalar_.tokens();
  }

private:
  [[nodiscard]] Scalar<std::int64_t> bound(const char *op,
                                           const Expr<std::int64_t> &x) const {
    detail::Tokens tokens = scalar_.tokens();
    tokens.push_back(detail::text_token(op));
    tokens.push_back(detail::expr_token(x.ops(), detail::Level::Sum));
    return Scalar<std::int64_t>(std::move(tokens));
  }

  Scalar<std::int64_t> scalar_;
};

/// `decimal places p`: an exact decimal, stored as an int in units of
/// `10^-p`
[[nodiscard]] inline Decimal decimal(unsigned places) {
  return Decimal(places);
}

/// `one of "a" | "b"`: one of the labels, as a string
[[nodiscard]] inline Scalar<std::string>
one_of(std::initializer_list<std::string_view> choices) {
  return Scalar<std::string>(
      {detail::text_token("one of " + detail::labels(choices))});
}

/// A packing of a matrix layout, named as Iris writes it:
/// LowerDiagonalByRows is `lower diagonal by rows`
enum class Packing {
  Full,
  LowerByRows,
  LowerByColumns,
  LowerDiagonalByRows,
  LowerDiagonalByColumns,
  UpperByRows,
  UpperByColumns,
  UpperDiagonalByRows,
  UpperDiagonalByColumns,
};

/// A label and the packing it names, in layouts()
struct Layout {
  /// The label of the layout, as Iris spells it
  std::string_view label;
  /// How the cells are packed
  Packing packing;
};

namespace detail {
IRIS_API Tokens layouts_tokens(std::initializer_list<Layout> packings,
                               std::source_location site);
} // namespace detail

/// `layouts { "LABEL" => packing, ... }`: a label naming a matrix layout
[[nodiscard]] inline Scalar<std::string>
layouts(std::initializer_list<Layout> packings,
        std::source_location site = std::source_location::current()) {
  return Scalar<std::string>(detail::layouts_tokens(packings, site));
}

/// A matrix reader, with its layout
template <class C> class MatrixReader {
public:
  /// The value type the reader reads
  using ReadValue = Matrix<C>;
  /// The arrays the reader adds to a field's depth
  static constexpr std::size_t arrays = 0;

  /// A reader of the tokens `tokens`, which the builder's functions make
  explicit MatrixReader(detail::Tokens tokens) : tokens_(std::move(tokens)) {}

  /// `strict`: each row on its own line
  [[nodiscard]] MatrixReader strict() const { return with(" strict"); }
  /// `wrapped`: rows across lines
  [[nodiscard]] MatrixReader wrapped() const { return with(" wrapped"); }
  /// `layout path`: the packing that a `layouts` field names
  template <detail::IntoExpr X>
  [[nodiscard]] MatrixReader layout(const X &path) const {
    MatrixReader copy = with(" layout ");
    copy.tokens_.push_back(
        detail::expr_token(detail::ops_of(path), detail::Level::Atom));
    return copy;
  }

  /// The tokens the reader prints
  [[nodiscard]] const detail::Tokens &tokens() const { return tokens_; }

private:
  [[nodiscard]] MatrixReader with(const char *text) const {
    MatrixReader copy = *this;
    copy.tokens_.push_back(detail::text_token(text));
    return copy;
  }

  detail::Tokens tokens_;
};

/// `matrix[rows, columns] cell`
template <class C>
  requires std::same_as<C, std::int64_t> || std::same_as<C, double> ||
           std::same_as<C, BigInt>
MatrixReader<C> matrix(const Expr<std::int64_t> &rows,
                       const Expr<std::int64_t> &columns,
                       const Scalar<C> &cell) {
  detail::Tokens tokens{
      detail::text_token("matrix["),
      detail::expr_token(rows.ops(), detail::Level::Expr),
      detail::text_token(", "),
      detail::expr_token(columns.ops(), detail::Level::Expr),
      detail::text_token("] "),
  };
  tokens.insert(tokens.end(), cell.tokens().begin(), cell.tokens().end());
  return MatrixReader<C>(std::move(tokens));
}

/// A `chars` reader: one element per character
template <class V> class Chars {
public:
  /// The value type of each character
  using ReadValue = V;
  /// The array of characters the reader adds to a field's depth
  static constexpr std::size_t arrays = 1;

  /// A reader of the tokens `tokens`, which the builder's functions make
  explicit Chars(detail::Tokens tokens) : tokens_(std::move(tokens)) {}

  /// `... as indices from b`: each character's position in the alphabet
  [[nodiscard]] Chars<std::int64_t> as_indices_from(std::int64_t base) const
    requires std::same_as<V, std::string>
  {
    detail::Tokens tokens = tokens_;
    tokens.push_back(
        detail::text_token(" as indices from " + std::to_string(base)));
    return Chars<std::int64_t>(std::move(tokens));
  }

  /// The tokens the reader prints
  [[nodiscard]] const detail::Tokens &tokens() const { return tokens_; }

private:
  detail::Tokens tokens_;
};

/// `chars`: the characters of a line
[[nodiscard]] inline Chars<std::string> chars() {
  return Chars<std::string>({detail::text_token("chars")});
}

/// `chars "abc"`: the characters of a line, each one of `alphabet`
[[nodiscard]] inline Chars<std::string> chars_of(std::string_view alphabet) {
  return Chars<std::string>(
      {detail::text_token("chars " + detail::string_literal(alphabet))});
}

/// A reader defined with `type Name = reader`, used by its name, of value
/// type `V` and adding `A` arrays
template <class V, std::size_t A = 0> class NamedReader {
public:
  /// The value type the named reader reads
  using ReadValue = V;
  /// The arrays the named reader adds to a field's depth
  static constexpr std::size_t arrays = A;

  /// The named reader where a scalar is expected, as in a capture
  [[nodiscard]] Scalar<V> scalar() const
    requires(A == 0)
  {
    return Scalar<V>({detail::text_token(std::string(name_))});
  }

  /// The tokens the reader prints: its name
  [[nodiscard]] detail::Tokens tokens() const {
    return {detail::text_token(std::string(name_))};
  }

  /// The name of the type
  [[nodiscard]] std::string_view name() const { return name_; }

private:
  template <std::size_t, Presence> friend class Scope;
  explicit NamedReader(std::string_view name) : name_(name) {}
  std::string_view name_;
};

/// `ty(named)`: a named reader, read in place
template <class V, std::size_t A>
NamedReader<V, A> ty(const NamedReader<V, A> &named) {
  return named;
}

/// Readers written without a function: scalars, matrices, `chars` and named
/// readers
template <class R>
concept Reads = requires(const R &reader) {
  typename R::ReadValue;
  { R::arrays } -> std::convertible_to<std::size_t>;
  { reader.tokens() } -> std::convertible_to<detail::Tokens>;
};

/*
 * Patterns
 */

/// A capture that checks its text and keeps nothing, `{_:T}`
struct DiscardCapture {
  /// The tokens of the scalar the discarded capture reads
  detail::Tokens scalar;
};

/// `{_:T}`: a capture of `scalar` that keeps nothing
template <class V> DiscardCapture discard_capture(const Scalar<V> &scalar) {
  return {scalar.tokens()};
}

namespace detail {

/// A piece of a pattern: literal text, a capture or a discarded capture
struct Part {
  enum class Kind { Text, Capture, Discard };
  Kind kind = Kind::Text;
  std::string text{};
  Origin capture{};
  Tokens scalar{};
};

// Called only where a pattern string is wrong, so that the compiler names
// the mistake: none of them is constexpr.
void pattern_has_an_unpaired_brace();
void pattern_placeholders_do_not_match_its_arguments();

/// The pieces of patterns
template <class T>
concept PatternPart = std::same_as<T, DiscardCapture> ||
                      std::convertible_to<const T &, std::string_view> ||
                      requires(const T &field) { HandleOrigin::of(field); };

template <PatternPart T> Part part_of(const T &part) {
  if constexpr (std::same_as<T, DiscardCapture>)
    return {.kind = Part::Kind::Discard, .scalar = part.scalar};
  else if constexpr (std::convertible_to<const T &, std::string_view>)
    return {.kind = Part::Kind::Text, .text = std::string(part)};
  else
    return {.kind = Part::Kind::Capture, .capture = HandleOrigin::of(part)};
}

} // namespace detail

/**
 * A pattern string with one `{}` for each of the types Parts, checked at
 * compile time
 *
 * `{{` and `}}` are literal braces, as in Iris patterns; any other brace
 * must be part of a `{}`.
 */
template <class... Parts> class PatternString {
public:
  /// The pattern string `text`, a string literal
  template <class S>
    requires std::convertible_to<const S &, std::string_view>
  consteval PatternString(const S &text) // NOLINT(google-explicit-constructor)
      : text_(text) {
    std::size_t placeholders = 0;
    for (std::size_t i = 0; i < text_.size(); i++) {
      const char c = text_[i];
      const char next = (i + 1 < text_.size()) ? text_[i + 1] : '\0';
      if ((c == '{') && (next == '}')) {
        placeholders++;
        i++;
      } else if (((c == '{') && (next == '{')) ||
                 ((c == '}') && (next == '}'))) {
        i++;
      } else if ((c == '{') || (c == '}')) {
        detail::pattern_has_an_unpaired_brace();
      }
    }
    if (placeholders != sizeof...(Parts))
      detail::pattern_placeholders_do_not_match_its_arguments();
  }

  /// The text of the pattern
  [[nodiscard]] constexpr std::string_view text() const { return text_; }

private:
  std::string_view text_;
};

/// A line pattern: literal text and captures. Build one with pattern().
class Pattern {
public:
  Pattern() = default;
  /// The pattern of the parts `parts`
  explicit Pattern(std::vector<detail::Part> parts)
      : parts_(std::move(parts)) {}

  /// Append literal text
  [[nodiscard]] Pattern text(std::string_view text) const {
    Pattern copy = *this;
    copy.parts_.push_back(
        {.kind = detail::Part::Kind::Text, .text = std::string(text)});
    return copy;
  }

  /// Append a part: text, a capture handle or a discarded capture
  template <detail::PatternPart T>
  [[nodiscard]] Pattern part(const T &part) const {
    Pattern copy = *this;
    copy.parts_.push_back(detail::part_of(part));
    return copy;
  }

  /// The parts of the pattern, text and captures
  [[nodiscard]] const std::vector<detail::Part> &parts() const {
    return parts_;
  }

private:
  std::vector<detail::Part> parts_;
};

/**
 * A line pattern, written like std::format: `pattern("n = {}", n)`
 * interpolates the capture `n`, made by Scope::capture(). Anything
 * Pattern::part() takes can be interpolated. The placeholders are checked
 * against the arguments at compile time.
 */
template <detail::PatternPart... Parts>
Pattern pattern(PatternString<std::type_identity_t<Parts>...> text,
                const Parts &...parts) {
  std::vector<detail::Part> given;
  given.reserve(sizeof...(Parts));
  (given.push_back(detail::part_of(parts)), ...);
  std::vector<detail::Part> made;
  std::string literal;
  const auto flush = [&] {
    if (!literal.empty())
      made.push_back({.kind = detail::Part::Kind::Text, .text = literal});
    literal.clear();
  };
  const std::string_view source = text.text();
  std::size_t next = 0;
  for (std::size_t i = 0; i < source.size(); i++) {
    const char c = source[i];
    const char after = (i + 1 < source.size()) ? source[i + 1] : '\0';
    if ((c == '{') && (after == '}')) {
      flush();
      made.push_back(std::move(given[next++]));
      i++;
    } else {
      literal.push_back(c);
      if (((c == '{') && (after == '{')) || ((c == '}') && (after == '}')))
        i++;
    }
  }
  flush();
  return Pattern(std::move(made));
}

/// Where `sections` stop: `until eof`, or a line matching a pattern, whose
/// captures become fields after the arms
class Until {
public:
  /// Stop at a line matching `pattern`, or at the end of the input
  explicit Until(std::optional<Pattern> pattern)
      : pattern_(std::move(pattern)) {}

  /// The pattern of the line that ends the sections, or nothing for `eof`
  [[nodiscard]] const std::optional<Pattern> &pattern() const {
    return pattern_;
  }

private:
  std::optional<Pattern> pattern_;
};

/// `until eof`
[[nodiscard]] inline Until eof() { return Until(std::nullopt); }

/// `until "pattern"`
[[nodiscard]] inline Until until(Pattern pattern) {
  return Until(std::move(pattern));
}

/// `until "text"`, a pattern of literal text
[[nodiscard]] inline Until until(std::string_view text) {
  return until(Pattern().text(text));
}

/*
 * The builder's error
 */

/// The first failure of a builder, or of parsing the text it emitted
class IRIS_EXCEPTION BuildError : public std::runtime_error {
public:
  /// A failure of the kind `kind` with `message`, made at `call_site`
  IRIS_API BuildError(BuildErrorKind kind, std::string message,
                      std::optional<std::source_location> call_site,
                      std::optional<std::source_location> other_call_site,
                      std::optional<Error> error,
                      std::optional<std::string> text);

  /// Which check failed
  [[nodiscard]] BuildErrorKind kind() const { return kind_; }
  /// The message, without the code, the line and the call sites
  [[nodiscard]] const std::string &message() const { return message_; }
  /// The language error, when the emitted text was rejected
  [[nodiscard]] const std::optional<Error> &error() const { return error_; }
  /// The emitted text, when it was rejected or a handle did not fit it
  [[nodiscard]] const std::optional<std::string> &text() const { return text_; }
  /// The host code of the statement that failed
  [[nodiscard]] const std::optional<std::source_location> &call_site() const {
    return call_site_;
  }
  /// A second call site the error names: the definition that shadows a
  /// handle's name
  [[nodiscard]] const std::optional<std::source_location> &
  other_call_site() const {
    return other_call_site_;
  }
  /// The number and text of the line of emitted text that the language
  /// error points at
  [[nodiscard]] IRIS_API std::optional<std::pair<std::size_t, std::string>>
  emitted_line() const;

private:
  BuildErrorKind kind_;
  std::string message_;
  std::optional<std::source_location> call_site_;
  std::optional<std::source_location> other_call_site_;
  std::optional<Error> error_;
  std::optional<std::string> text_;
};

/*
 * The runtime of the builder, which the typed classes below call
 */

namespace detail {

/// A handle's path and origin, which the typed classes make an
/// iris::Field of
struct Made {
  std::string_view path{};
  Origin origin{};
};

/// The checks of a handle of a result field, which build() runs
struct Typed {
  iris::detail::Leaf leaf = iris::detail::Leaf::Dynamic;
  std::size_t depth = 0;
  bool required = true;
};

template <class V, std::size_t D, Presence P> constexpr Typed typed() {
  return {.leaf = iris::detail::LeafOf<V>::leaf,
          .depth = D,
          .required = P == Presence::Required};
}

/// What a finished reader produces: a field `name: reader`, nothing for
/// `_: reader`, or the field being written for an inline reader
enum class TargetKind { Named, Discard, Inline };

/// The untyped state of a field statement being written
struct ReadCore {
  Shared state{};
  /// The scope that names handles in this statement
  std::size_t scope = 0;
  /// The scope that receives the field
  std::size_t home = 0;
  std::uint32_t reader = 0;
  std::source_location site{};
  TargetKind target = TargetKind::Named;
  /// Whether its final part is still to come
  bool live = false;
  /// The name of a named field
  std::string_view name{};
  /// The field of an inline reader, and the record it belongs to or opens
  Made inline_field{};
  std::size_t inline_record = 0;
};

/// What finishing a reader gives: the field's handle, when it has one, and
/// the record it opens
struct Finished {
  std::optional<Made> field{};
  std::size_t record = 0;
};

/// The context of a block: the slot of the pattern its statements must
/// supply, if any
struct Context {
  std::optional<std::size_t> pattern{};
  std::source_location site{};
};

[[nodiscard]] IRIS_API Shared new_state();
[[nodiscard]] IRIS_API std::string_view
checked_name(State &state, std::string_view name, std::source_location site);
IRIS_API void statement(State &state, std::size_t scope,
                        std::source_location site, Tokens tokens);
IRIS_API void push(State &state, std::size_t scope, std::source_location site,
                   Tokens tokens);
IRIS_API void push_token(State &state, Token token);

[[nodiscard]] IRIS_API ReadCore begin_read(const Shared &state,
                                           std::size_t scope, TargetKind target,
                                           std::string_view name,
                                           std::source_location site,
                                           std::string text);
IRIS_API void abandon_read(ReadCore &read);
[[nodiscard]] IRIS_API Origin each_as(ReadCore &read);
[[nodiscard]] IRIS_API Finished finish_read(ReadCore &read, bool opens,
                                            Typed typed);
/// Finish the target of `read` as the field both arms of an `if` finish
IRIS_API void split_if(ReadCore &read);
[[nodiscard]] IRIS_API ReadCore if_arm(const ReadCore &read);
IRIS_API void if_else(const ReadCore &read);
[[nodiscard]] IRIS_API std::size_t new_slot(State &state);

/// Open the scope of a block, or of the choice arm `tag` when it has one
[[nodiscard]] IRIS_API std::size_t enter(State &state, std::size_t parent,
                                         std::size_t record,
                                         std::string_view tag = {});
IRIS_API void open(State &state, std::size_t scope);
IRIS_API void close(State &state, const Context &context);

[[nodiscard]] IRIS_API Made compute(State &state, std::size_t scope,
                                    std::string_view name, Ops value,
                                    std::source_location site, Typed typed);
[[nodiscard]] IRIS_API Origin let(State &state, std::size_t scope,
                                  std::string_view name, Ops value,
                                  std::source_location site);
[[nodiscard]] IRIS_API ReadCore begin_type(const Shared &state,
                                           std::size_t scope,
                                           std::string_view name,
                                           std::source_location site);
[[nodiscard]] IRIS_API std::string_view end_type(State &state,
                                                 std::size_t scope,
                                                 std::string_view name,
                                                 std::source_location site);
IRIS_API void check(State &state, std::size_t scope, Ops condition,
                    std::optional<Ops> at, std::string_view message,
                    std::source_location site);
IRIS_API void line(State &state, std::size_t scope, const Pattern &pattern,
                   std::source_location site);
[[nodiscard]] IRIS_API std::size_t
begin_line_block(State &state, std::size_t scope, std::source_location site);
IRIS_API void end_line_block(State &state, std::size_t scope, std::size_t block,
                             std::size_t first);
[[nodiscard]] IRIS_API std::size_t definitions(const State &state);
[[nodiscard]] IRIS_API Made capture(State &state, std::size_t scope,
                                    std::string_view name, Tokens scalar,
                                    std::source_location site, Typed typed);
IRIS_API void set_pattern(State &state, std::size_t scope,
                          const Context &context, const Pattern &pattern,
                          std::source_location site);
[[nodiscard]] IRIS_API Made required(State &state, Origin origin,
                                     std::source_location site, Typed typed);
[[nodiscard]] IRIS_API std::size_t
begin_sections(State &state, std::size_t scope, const Until &until,
               bool skip_other, std::source_location site);
IRIS_API void end_scope(State &state, bool close);

/// An arm of `sections` being written
struct ArmCore {
  Shared state{};
  std::size_t arms = 0;
  std::size_t parent = 0;
  std::string_view name{};
  std::string labels{};
  Tokens modifier{};
  std::source_location site{};
};

IRIS_API void begin_arm(const ArmCore &arm, Tokens tokens);
[[nodiscard]] IRIS_API Finished arm_field(const ArmCore &arm, bool opens,
                                          std::optional<Typed> typed);
[[nodiscard]] IRIS_API Tokens arm_head(const ArmCore &arm, bool after);
/// The reader of an arm's field, or of a discarded arm
[[nodiscard]] IRIS_API ReadCore arm_reader(const ArmCore &arm,
                                           TargetKind target);
[[nodiscard]] IRIS_API std::size_t discard_record(const ArmCore &arm);

[[nodiscard]] IRIS_API std::size_t begin_choice(State &state, std::size_t scope,
                                                std::size_t record);
[[nodiscard]] IRIS_API std::optional<std::size_t>
begin_branch(State &state, std::size_t choice, int kind, std::string_view tag,
             std::source_location site);

IRIS_API void param(State &state, std::string_view name, Tokens scalar,
                    std::optional<Ops> fallback, std::source_location site,
                    Origin &origin, std::string_view &interned);
[[nodiscard]] IRIS_API std::size_t begin_instances(State &state,
                                                   std::source_location site,
                                                   std::size_t &count,
                                                   std::size_t &key);
IRIS_API void end_instances(State &state, std::size_t count, std::size_t key);
IRIS_API void fill(State &state, std::size_t scope, std::size_t slot,
                   Tokens tokens, std::source_location site);

[[nodiscard]] IRIS_API std::string source(const State &state);
[[nodiscard]] IRIS_API std::expected<Spec, BuildError>
build(const State &state, std::string_view origin,
      std::span<const Library> libraries);

/// Make the typed handles of the runtime's results
template <class V, std::size_t D, Presence P> Field<V, D, P> field(Made made) {
  return HandleAccess::make<Field<V, D, P>>(made.path, made.origin.owner,
                                            made.origin.definition);
}

/// The typed handle of the field that `finished` made; a discarded read
/// makes none
template <class V, std::size_t D, Presence P>
Field<V, D, P> field(const Finished &finished) {
  if (!finished.field)
    throw std::logic_error("iris::build: a discarded read has no handle");
  return field<V, D, P>(*finished.field);
}

template <class X> Tokens tokens_of(const X &reader) { return reader.tokens(); }

/// The value of a block whose output is `out` and whose function returned
/// `result`: both as a pair, or the one that is not void
template <class Out, class R> struct Joined {
  using Type = std::pair<Out, R>;
};
template <class R> struct Joined<void, R> {
  using Type = R;
};
template <class Out> struct Joined<Out, void> {
  using Type = Out;
};
template <> struct Joined<void, void> {
  using Type = void;
};

} // namespace detail

template <std::size_t D, Presence P> class Scope;
template <std::size_t D, Presence P> class Choice;
template <std::size_t D, Presence P, detail::TargetKind T> class Read;

namespace detail {

/// The handle a reader of `T` gives for a field of `V`, `D` and `P`
template <TargetKind T, class V, std::size_t D, Presence P> struct OutOf {
  using Type = Field<V, D, P>;
};
template <class V, std::size_t D, Presence P>
struct OutOf<TargetKind::Discard, V, D, P> {
  using Type = void;
};

template <TargetKind T, class V, std::size_t D, Presence P>
using Out = OutOf<T, V, D, P>::Type;

/// Run `body` with `scope`, returning what it returns
template <class F, class S> auto run(F &body, S &scope) { return body(scope); }

/// Join `out`, a handle or nothing, with the value `body` makes of `scope`
template <TargetKind T, class V, std::size_t D, Presence P, class F, class S>
auto joined(const Finished &finished, F &body, S &scope) {
  using R = std::invoke_result_t<F &, S &>;
  if constexpr (T == TargetKind::Discard) {
    return body(scope);
  } else {
    Field<V, D, P> handle = field<V, D, P>(finished);
    if constexpr (std::is_void_v<R>) {
      body(scope);
      return handle;
    } else {
      return std::pair<Field<V, D, P>, R>(handle, body(scope));
    }
  }
}

} // namespace detail

/**
 * A field statement being written, left to right: `name:`, then prefixes
 * such as `[n]` and `line`, then the reader that finishes it. `D` and `P`
 * are the depth and presence of the field so far.
 *
 * A reader left without its final part is a Scope error of build().
 */
template <std::size_t D, Presence P, detail::TargetKind T> class Read {
public:
  /// Moves the unfinished reader; the moved-from one is no longer live
  Read(Read &&other) noexcept : core_(std::move(other.core_)) {
    other.core_.live = false;
  }
  Read &operator=(Read &&) = delete;
  Read(const Read &) = delete;
  Read &operator=(const Read &) = delete;
  ~Read() {
    if (!core_.live)
      return;
    try {
      detail::abandon_read(core_);
    } catch (...) { // NOLINT(bugprone-empty-catch)
      // Recording the Scope issue ran out of memory, and a destructor
      // cannot report it.
    }
  }

  /// `[n] reader`: exactly `n` elements
  [[nodiscard]] Read<detail::next_depth(D), P, T>
  each(const Expr<std::int64_t> &count) {
    push({detail::text_token("["),
          detail::expr_token(count.ops(), detail::Level::Expr),
          detail::text_token("] ")});
    return raise<detail::next_depth(D)>();
  }

  /// `[n as i] reader`: exactly `n` elements, with the index `i` in reach
  /// of the element reader
  [[nodiscard]] std::pair<Read<detail::next_depth(D), P, T>, Index>
  each_as(const Expr<std::int64_t> &count) {
    push({detail::text_token("["),
          detail::expr_token(count.ops(), detail::Level::Expr),
          detail::text_token(" as ")});
    const detail::Origin index = detail::each_as(core_);
    return {raise<detail::next_depth(D)>(), detail::HandleOrigin::index(index)};
  }

  /// `[range] reader`: as many elements as the range allows
  [[nodiscard]] Read<detail::next_depth(D), P, T> count(const Range &bounds) {
    detail::Tokens tokens{detail::text_token("[")};
    detail::Tokens range = detail::range_tokens(bounds);
    tokens.insert(tokens.end(), range.begin(), range.end());
    tokens.push_back(detail::text_token("] "));
    push(std::move(tokens));
    return raise<detail::next_depth(D)>();
  }

  /// `[] reader`: elements until the reader no longer applies
  [[nodiscard]] Read<detail::next_depth(D), P, T> open() {
    return prefix("[] ");
  }

  /// `[until blank] reader`
  [[nodiscard]] Read<detail::next_depth(D), P, T> until_blank() {
    return prefix("[until blank] ");
  }

  /// `[until blank or eof] reader`
  [[nodiscard]] Read<detail::next_depth(D), P, T> until_blank_or_eof() {
    return prefix("[until blank or eof] ");
  }

  /// `[until "END"] scalar`: scalars up to a sentinel token
  [[nodiscard]] Read<detail::next_depth(D), P, T>
  until(std::string_view sentinel) {
    return prefix("[until " + detail::string_literal(sentinel) + "] ");
  }

  /// `[until -1] scalar`: scalars up to a sentinel number
  [[nodiscard]] Read<detail::next_depth(D), P, T>
  until_number(std::int64_t sentinel) {
    return prefix("[until " + std::to_string(sentinel) + "] ");
  }

  /// `[until 0n] scalar`, with a bigint sentinel given by its digits
  [[nodiscard]] Read<detail::next_depth(D), P, T>
  until_bigint(std::string_view sentinel) {
    push({detail::text_token("[until "),
          detail::expr_token(big(sentinel).ops(), detail::Level::Expr),
          detail::text_token("] ")});
    return raise<detail::next_depth(D)>();
  }

  /// `line reader`: the reader reads one whole line
  [[nodiscard]] Read line() {
    push({detail::text_token("line ")});
    return std::move(*this);
  }

  /// Finish with a reader written without a function: a scalar, a matrix,
  /// `raw`, `chars` or a named reader
  template <Reads R>
  detail::Out<T, typename R::ReadValue, detail::raise(D, R::arrays), P>
  read(const R &reader) {
    push(detail::tokens_of(reader));
    constexpr std::size_t depth = detail::raise(D, R::arrays);
    const detail::Finished finished = detail::finish_read(
        core_, false, detail::typed<typename R::ReadValue, depth, P>());
    if constexpr (T == detail::TargetKind::Discard)
      (void)finished;
    else
      return detail::field<typename R::ReadValue, depth, P>(finished);
  }

  /// `{ ... }`: a block of statements, one record, written by `body`
  template <class F> auto block(F body) {
    return scoped<D>({}, false,
                     [&](Scope<D, P> &scope) { return opened(body, scope); });
  }

  /// `line "pattern"`: one line matched against a pattern, whose captures
  /// are the fields of the record. Give the pattern with Scope::pattern()
  /// in `body`.
  template <class F> auto pattern(F body) {
    return scoped<D>({detail::text_token("line ")}, true, body);
  }

  /// `keyed n by NAME from b line { ... }`: `n` rows, placed by the key
  /// field `by` counting from `base`
  template <class F>
  auto keyed(const Expr<std::int64_t> &count, std::string_view by,
             std::int64_t base, F body) {
    const std::string_view name =
        detail::checked_name(*core_.state, by, core_.site);
    detail::Tokens open{
        detail::text_token("keyed "),
        detail::expr_token(count.ops(), detail::Level::Atom),
        detail::text_token(" by " + std::string(name) + " from " +
                           std::to_string(base) + " line"),
    };
    return raise<detail::next_depth(D)>()
        .template scoped<detail::next_depth(D)>(
            std::move(open), false,
            [&](Scope<detail::next_depth(D), P> &scope) {
              return opened(body, scope);
            });
  }

  /// `choice { ... }`: the first branch that matches. Its fields belong to
  /// the branch, so they are Presence::Maybe.
  template <class F> auto choice(F body) {
    push({detail::text_token("choice")});
    const detail::Finished finished =
        detail::finish_read(core_, true, detail::typed<Record, D, P>());
    Choice<D, P> branches(core_.state, core_.scope, finished.record);
    branches.begin();
    auto join = [&]() {
      return detail::joined<T, Record, D, P>(finished, body, branches);
    };
    if constexpr (std::is_void_v<decltype(join())>) {
      join();
      branches.end();
    } else {
      auto result = join();
      branches.end();
      return result;
    }
  }

  /// `if cond then A else B`. Each arm finishes the same field, and returns
  /// its handle as that arm reads it.
  template <class A, class B>
  // NOLINTNEXTLINE(readability-identifier-naming): `if` is a keyword
  auto if_(const Expr<bool> &condition, A then, B otherwise) {
    push({detail::text_token("if "),
          detail::expr_token(condition.ops(), detail::Level::Expr),
          detail::text_token(" then ")});
    detail::split_if(core_);
    auto a =
        then(Read<D, P, detail::TargetKind::Inline>(detail::if_arm(core_)));
    detail::if_else(core_);
    auto b = otherwise(
        Read<D, P, detail::TargetKind::Inline>(detail::if_arm(core_)));
    return std::pair<decltype(a), decltype(b)>(std::move(a), std::move(b));
  }

private:
  template <std::size_t, Presence, detail::TargetKind> friend class Read;
  template <std::size_t, Presence> friend class Scope;
  template <std::size_t, Presence, std::size_t, Presence> friend class Arm;

  explicit Read(detail::ReadCore core) : core_(std::move(core)) {}

  void push(detail::Tokens tokens) {
    detail::push(*core_.state, core_.scope, core_.site, std::move(tokens));
  }

  template <std::size_t E> Read<E, P, T> raise() {
    Read<E, P, T> next(std::move(core_));
    core_.live = false;
    return next;
  }

  [[nodiscard]] Read<detail::next_depth(D), P, T> prefix(std::string text) {
    push({detail::text_token(std::move(text))});
    return raise<detail::next_depth(D)>();
  }

  template <class F, class S> static auto opened(F &body, S &scope) {
    detail::push_token(*scope.core_state(),
                       {.kind = detail::Token::Kind::Open});
    if constexpr (std::is_void_v<std::invoke_result_t<F &, S &>>) {
      body(scope);
      detail::push_token(*scope.core_state(),
                         {.kind = detail::Token::Kind::Close});
    } else {
      auto result = body(scope);
      detail::push_token(*scope.core_state(),
                         {.kind = detail::Token::Kind::Close});
      return result;
    }
  }

  template <std::size_t E, class F>
  auto scoped(detail::Tokens open, bool slot, F body) {
    push(std::move(open));
    std::optional<std::size_t> pattern;
    if (slot) {
      pattern = detail::new_slot(*core_.state);
      detail::push_token(*core_.state,
                         {.kind = detail::Token::Kind::Slot, .slot = *pattern});
    }
    const detail::Shared state = core_.state;
    const std::size_t scope = core_.scope;
    const detail::Finished finished =
        detail::finish_read(core_, true, detail::typed<Record, E, P>());
    Scope<E, P> block(state, detail::enter(*state, scope, finished.record),
                      {.pattern = pattern, .site = core_.site});
    detail::open(*state, block.id_);
    auto join = [&]() {
      return detail::joined<T, Record, E, P>(finished, body, block);
    };
    if constexpr (std::is_void_v<decltype(join())>) {
      join();
      detail::close(*state, block.context_);
    } else {
      auto result = join();
      detail::close(*state, block.context_);
      return result;
    }
  }

  detail::ReadCore core_;
};

/**
 * An open block: its statements become fields of one record. `D` counts
 * the arrays between the root and that record, and `P` says whether the
 * record can be absent.
 */
template <std::size_t D, Presence P> class Scope {
public:
  Scope(const Scope &) = delete;
  Scope &operator=(const Scope &) = delete;
  Scope(Scope &&) = delete;
  Scope &operator=(Scope &&) = delete;
  ~Scope() = default;

  /// `name: reader`: a field, finished by its reader
  [[nodiscard]] Read<D, P, detail::TargetKind::Named>
  field(std::string_view name,
        std::source_location site = std::source_location::current()) const {
    const std::string_view checked = detail::checked_name(*state_, name, site);
    return Read<D, P, detail::TargetKind::Named>(
        detail::begin_read(state_, id_, detail::TargetKind::Named, checked,
                           site, std::string(checked) + ": "));
  }

  /// `_: reader`: a read whose value is not kept
  [[nodiscard]] Read<D, P, detail::TargetKind::Discard>
  discard(std::source_location site = std::source_location::current()) const {
    return Read<D, P, detail::TargetKind::Discard>(detail::begin_read(
        state_, id_, detail::TargetKind::Discard, {}, site, "_: "));
  }

  /// `name = expr`: a computed field, whose handle has the depth and
  /// presence of the block. A value with arrays of its own, such as the
  /// projection `xs.x`, or one that can be absent needs compute_as();
  /// build() reports a handle that does not fit.
  template <detail::IntoExpr X>
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard)
  Field<detail::ValueOf<X>, D, P>
  compute(std::string_view name, const X &value,
          std::source_location site = std::source_location::current()) const {
    return compute_as<D, P>(name, value, site);
  }

  /// `name = expr`: a computed field whose handle has depth `E` and
  /// presence `Q`, which build() checks against the schema
  template <std::size_t E, Presence Q, detail::IntoExpr X>
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard)
  Field<detail::ValueOf<X>, E, Q> compute_as(
      std::string_view name, const X &value,
      std::source_location site = std::source_location::current()) const {
    return detail::field<detail::ValueOf<X>, E, Q>(
        detail::compute(*state_, id_, name, detail::ops_of(value), site,
                        detail::typed<detail::ValueOf<X>, E, Q>()));
  }

  /// `let name = expr`: a value for later expressions, absent from the
  /// result
  template <detail::IntoExpr X>
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard)
  Local<detail::ValueOf<X>>
  let(std::string_view name, const X &value,
      std::source_location site = std::source_location::current()) const {
    return detail::HandleOrigin::local<detail::ValueOf<X>>(
        detail::let(*state_, id_, name, detail::ops_of(value), site));
  }

  /// `type Name = reader`: a reader used by its name later. `body`
  /// finishes the reader it is given and returns its handle, whose value
  /// type and depth the named reader keeps.
  template <class F>
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard)
  auto define_type(
      std::string_view name, F body,
      std::source_location site = std::source_location::current()) const {
    using Handle = std::invoke_result_t<
        F &, Read<0, Presence::Required, detail::TargetKind::Inline>>;
    (void)body(Read<0, Presence::Required, detail::TargetKind::Inline>(
        detail::begin_type(state_, id_, name, site)));
    return NamedReader<typename Handle::ValueType, Handle::depth>(
        detail::end_type(*state_, id_, name, site));
  }

  /// `check cond "message"`: fail the read with `message` unless `cond`
  /// holds
  void
  check(const Expr<bool> &condition, std::string_view message,
        std::source_location site = std::source_location::current()) const {
    detail::check(*state_, id_, condition.ops(), std::nullopt, message, site);
  }

  /// `check cond at path "message"`: as check(), reported at the field `at`
  template <detail::IntoExpr X>
  void
  check_at(const Expr<bool> &condition, const X &at, std::string_view message,
           std::source_location site = std::source_location::current()) const {
    detail::check(*state_, id_, condition.ops(), detail::ops_of(at), message,
                  site);
  }

  /// `expect "text"`: the next token is `text`
  void
  expect(std::string_view text,
         std::source_location site = std::source_location::current()) const {
    detail::statement(
        *state_, id_, site,
        {detail::text_token("expect " + detail::string_literal(text))});
  }

  /// `skip blank lines`
  void skip_blank_lines(
      std::source_location site = std::source_location::current()) const {
    detail::statement(*state_, id_, site,
                      {detail::text_token("skip blank lines")});
  }

  /// `line "pattern"`: one line, whose captures become fields of this record
  void line(const Pattern &pattern,
            std::source_location site = std::source_location::current()) const {
    detail::line(*state_, id_, pattern, site);
  }

  /// `line { ... }`: one line read by a block, whose fields join this record
  template <class F>
  auto line_block(F body, std::source_location site =
                              std::source_location::current()) const {
    const std::size_t first = detail::definitions(*state_);
    Scope block(state_, detail::begin_line_block(*state_, id_, site),
                {.site = site});
    detail::open(*state_, block.id_);
    auto finish = [&]() {
      detail::close(*state_, block.context_);
      detail::end_line_block(*state_, id_, block.id_, first);
    };
    if constexpr (std::is_void_v<std::invoke_result_t<F &, Scope &>>) {
      body(block);
      finish();
    } else {
      auto result = body(block);
      finish();
      return result;
    }
  }

  /// `line of "*"`: a line of copies of one text
  void
  line_of(std::string_view text,
          std::source_location site = std::source_location::current()) const {
    detail::statement(
        *state_, id_, site,
        {detail::text_token("line of " + detail::string_literal(text))});
  }

  /// A capture for a pattern of this block: a field of its record that the
  /// pattern reads with `scalar`
  template <class V>
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard)
  Field<V, D, P>
  capture(std::string_view name, const Scalar<V> &scalar,
          std::source_location site = std::source_location::current()) const {
    return detail::field<V, D, P>(detail::capture(
        *state_, id_, name, scalar.tokens(), site, detail::typed<V, D, P>()));
  }

  /// The pattern of a pattern reader or a choice branch
  void
  pattern(const Pattern &pattern,
          std::source_location site = std::source_location::current()) const {
    detail::set_pattern(*state_, id_, context_, pattern, site);
  }

  /// The same field, asserted to be present whenever a read succeeds;
  /// build() checks the assertion against the reader spec's schema
  template <class V, std::size_t E>
  [[nodiscard]] Field<V, E, Presence::Required>
  required(const Field<V, E, Presence::Maybe> &field,
           std::source_location site = std::source_location::current()) const {
    return detail::field<V, E, Presence::Required>(
        detail::required(*state_, detail::HandleOrigin::of(field), site,
                         detail::typed<V, E, Presence::Required>()));
  }

  /// `sections until ...`: sections in any order, each starting at one of
  /// its arm's labels. Give the arms with Sections::arms().
  [[nodiscard]] auto
  sections(Until until,
           std::source_location site = std::source_location::current()) const;

  /// The shared state of the builder, for the classes of this header
  [[nodiscard]] const detail::Shared &core_state() const { return state_; }

protected:
  /// A scope of the builder's state `state`, the block `id`, in `context`
  Scope(detail::Shared state, std::size_t id, detail::Context context)
      : state_(std::move(state)), id_(id), context_(context) {}

private:
  template <std::size_t, Presence, detail::TargetKind> friend class Read;
  template <std::size_t, Presence> friend class Scope;
  template <std::size_t, Presence> friend class Choice;
  template <std::size_t, Presence> friend class Sections;
  template <std::size_t, Presence> friend class Arms;
  template <std::size_t, Presence, std::size_t, Presence> friend class Arm;
  template <std::size_t, Presence, std::size_t> friend class KeyedArm;
  template <std::size_t, Presence, std::size_t, Presence>
  friend class DiscardArm;
  friend class SpecBuilder;
  friend class Instances;

  detail::Shared state_;
  std::size_t id_;
  detail::Context context_;
};

/// The arms of a `sections` statement
template <std::size_t D, Presence P> class Arms;
template <std::size_t D, Presence P, std::size_t E, Presence Q> class Arm;
template <std::size_t D, Presence P, std::size_t E, Presence Q>
class DiscardArm;
template <std::size_t D, Presence P, std::size_t E> class KeyedArm;
template <std::size_t D, Presence P, std::size_t E> class KeyedDiscardArm;

/// A `sections` statement being written
template <std::size_t D, Presence P> class Sections {
public:
  /// `skip other`: skip sections whose label no arm has
  [[nodiscard]] Sections skip_other() const {
    Sections copy = *this;
    copy.skip_other_ = true;
    return copy;
  }

  /// The arms, written by `body`
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard)
  template <class F> auto arms(F body) const {
    const std::size_t id = detail::begin_sections(*scope_->state_, scope_->id_,
                                                  until_, skip_other_, site_);
    Arms<D, P> arms(scope_->state_, id, scope_->id_);
    if constexpr (std::is_void_v<std::invoke_result_t<F &, Arms<D, P> &>>) {
      body(arms);
      detail::end_scope(*scope_->state_, true);
    } else {
      auto result = body(arms);
      detail::end_scope(*scope_->state_, true);
      return result;
    }
  }

private:
  friend class Scope<D, P>;
  Sections(const Scope<D, P> *scope, Until until, std::source_location site)
      : scope_(scope), until_(std::move(until)), site_(site) {}
  const Scope<D, P> *scope_;
  Until until_;
  bool skip_other_ = false;
  std::source_location site_;
};

template <std::size_t D, Presence P>
auto Scope<D, P>::sections(Until until, std::source_location site) const {
  return Sections<D, P>(this, std::move(until), site);
}

template <std::size_t D, Presence P> class Arms {
public:
  Arms(const Arms &) = delete;
  Arms &operator=(const Arms &) = delete;
  Arms(Arms &&) = delete;
  Arms &operator=(Arms &&) = delete;
  ~Arms() = default;

  /// `name: "LABEL" | "ALIAS" ...`: an arm, finished by its reader
  [[nodiscard]] Arm<D, P, D, P>
  arm(std::string_view name, std::initializer_list<std::string_view> labels,
      std::source_location site = std::source_location::current()) const {
    return Arm<D, P, D, P>({.state = state_,
                            .arms = id_,
                            .parent = parent_,
                            .name = detail::checked_name(*state_, name, site),
                            .labels = detail::labels(labels),
                            .site = site});
  }

  /// `_: "LABEL" | "ALIAS" ...`: an arm whose value is not kept, finished by
  /// its reader
  [[nodiscard]] DiscardArm<D, P, D, P>
  discard(std::initializer_list<std::string_view> labels,
          std::source_location site = std::source_location::current()) const {
    return DiscardArm<D, P, D, P>(
        Arm<D, P, D, P>({.state = state_,
                         .arms = id_,
                         .parent = parent_,
                         .name = "_",
                         .labels = detail::labels(labels),
                         .site = site}));
  }

private:
  friend class Sections<D, P>;
  Arms(detail::Shared state, std::size_t id, std::size_t parent)
      : state_(std::move(state)), id_(id), parent_(parent) {}
  detail::Shared state_;
  std::size_t id_;
  std::size_t parent_;
};

/// One arm being written. `E` and `Q` are the depth and presence of its
/// field so far.
template <std::size_t D, Presence P, std::size_t E, Presence Q> class Arm {
public:
  /// `optional`: the section may be missing
  [[nodiscard]] Arm<D, P, E, Presence::Maybe> optional() const {
    return modify<E, Presence::Maybe>({detail::text_token("optional ")});
  }

  /// `many`: any number of these sections, in order
  [[nodiscard]] Arm<D, P, detail::next_depth(E), Q> many() const {
    return modify<detail::next_depth(E), Q>({detail::text_token("many ")});
  }

  /// `required when cond`: the section must be present when `cond` holds,
  /// and may be missing otherwise
  [[nodiscard]] Arm<D, P, E, Presence::Maybe>
  required_when(const Expr<bool> &condition) const {
    return modify<E, Presence::Maybe>(
        {detail::text_token("required when "),
         detail::expr_token(condition.ops(), detail::Level::Expr),
         detail::text_token(" ")});
  }

  /// `name: "LABEL" reader`, with a reader written without a function
  template <Reads R>
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard)
  Field<typename R::ReadValue, detail::raise(E, R::arrays), Q>
  read(const R &reader) const {
    detail::Tokens tokens = detail::arm_head(core_, false);
    detail::Tokens more = detail::tokens_of(reader);
    tokens.insert(tokens.end(), more.begin(), more.end());
    detail::begin_arm(core_, std::move(tokens));
    constexpr std::size_t depth = detail::raise(E, R::arrays);
    return detail::field<typename R::ReadValue, depth, Q>(detail::arm_field(
        core_, false, detail::typed<typename R::ReadValue, depth, Q>()));
  }

  /// `name: "LABEL" scalar default value`: the value when the section is
  /// missing. The default makes the field as present as the block of the
  /// sections, so inside a choice arm it is Maybe.
  template <class V>
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard)
  Field<V, E, P>
  read_or(const Scalar<V> &scalar,
          const Expr<typename detail::InExpression<V>::Type> &fallback) const {
    detail::begin_arm(core_, defaulted(detail::arm_head(core_, false), scalar,
                                       fallback.ops()));
    return detail::field<V, E, P>(
        detail::arm_field(core_, false, detail::typed<V, E, P>()));
  }

  /// `name: "LABEL" { ... }`
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard)
  template <class F> auto block(F body) const {
    detail::Tokens tokens = detail::arm_head(core_, false);
    tokens.push_back({.kind = detail::Token::Kind::Open});
    detail::begin_arm(core_, std::move(tokens));
    const detail::Finished finished =
        detail::arm_field(core_, true, detail::typed<Record, E, Q>());
    return enter<E, Q>(finished, body);
  }

  /// `name: "LABEL" reader`, with a reader that takes a function or a prefix,
  /// such as `[n] int`, a `choice` or an `if`; it reads the rest of the
  /// label's line, and `body` finishes the reader it is given
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard,readability-identifier-naming)
  template <class F> auto inline_(F body) const {
    return reader<Q, detail::TargetKind::Inline>(detail::arm_head(core_, false),
                                                 body);
  }

  /// `name: after "LABEL" reader`: the section's reader starts after its
  /// label line; `body` finishes the reader it is given
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard)
  template <class F> auto after(F body) const {
    return reader<Q, detail::TargetKind::Inline>(detail::arm_head(core_, true),
                                                 body);
  }

  /// `name: "LABEL" keyed lo..hi of ...`: sections keyed by a number in the
  /// label's line, one element per key
  [[nodiscard]] KeyedArm<D, P, detail::next_depth(E)>
  keyed(const Expr<std::int64_t> &low, const Expr<std::int64_t> &high) const {
    return KeyedArm<D, P, detail::next_depth(E)>(keyed_core(low, high));
  }

private:
  friend class Arms<D, P>;
  template <std::size_t, Presence, std::size_t, Presence> friend class Arm;
  template <std::size_t, Presence, std::size_t, Presence>
  friend class DiscardArm;
  template <std::size_t, Presence, std::size_t> friend class KeyedArm;
  template <std::size_t, Presence, std::size_t> friend class KeyedDiscardArm;

  explicit Arm(detail::ArmCore core) : core_(std::move(core)) {}

  /// The arm of one key's element, whose modifier holds all text before it
  [[nodiscard]] detail::ArmCore
  keyed_core(const Expr<std::int64_t> &low,
             const Expr<std::int64_t> &high) const {
    detail::Tokens tokens = detail::arm_head(core_, false);
    tokens.push_back(detail::text_token("keyed "));
    tokens.push_back(detail::expr_token(low.ops(), detail::Level::Sum));
    tokens.push_back(detail::text_token(".."));
    tokens.push_back(detail::expr_token(high.ops(), detail::Level::Sum));
    tokens.push_back(detail::text_token(" of "));
    detail::ArmCore core = core_;
    core.labels.clear();
    core.modifier = std::move(tokens);
    return core;
  }

  /// The reader of the arm after `head`, which `body` finishes
  template <Presence R, detail::TargetKind T, class F>
  auto reader(detail::Tokens head, F &body) const {
    detail::begin_arm(core_, std::move(head));
    return body(Read<E, R, T>(detail::arm_reader(core_, T)));
  }

  template <Reads R>
  void discard_read(detail::Tokens head, const R &reader) const {
    detail::Tokens more = detail::tokens_of(reader);
    head.insert(head.end(), more.begin(), more.end());
    detail::begin_arm(core_, std::move(head));
  }

  template <class F> auto discard_block(detail::Tokens head, F &body) const {
    head.push_back({.kind = detail::Token::Kind::Open});
    detail::begin_arm(core_, std::move(head));
    const detail::Shared &state = core_.state;
    Scope<E, Q> block(
        state, detail::enter(*state, core_.arms, detail::discard_record(core_)),
        {.site = core_.site});
    detail::open(*state, block.id_);
    if constexpr (std::is_void_v<std::invoke_result_t<F &, Scope<E, Q> &>>) {
      body(block);
      detail::close(*state, block.context_);
      detail::push_token(*state, {.kind = detail::Token::Kind::Close});
    } else {
      auto result = body(block);
      detail::close(*state, block.context_);
      detail::push_token(*state, {.kind = detail::Token::Kind::Close});
      return result;
    }
  }

  template <std::size_t F, Presence R>
  [[nodiscard]] Arm<D, P, F, R> modify(detail::Tokens tokens) const {
    detail::ArmCore core = core_;
    core.modifier.insert(core.modifier.end(), tokens.begin(), tokens.end());
    return Arm<D, P, F, R>(std::move(core));
  }

  template <class V>
  static detail::Tokens defaulted(detail::Tokens tokens,
                                  const Scalar<V> &scalar, detail::Ops value) {
    tokens.insert(tokens.end(), scalar.tokens().begin(), scalar.tokens().end());
    tokens.push_back(detail::text_token(" default "));
    tokens.push_back(detail::expr_token(std::move(value), detail::Level::Atom));
    return tokens;
  }

  /// Run `body` in the block of the arm's record, which `finished` opens
  template <std::size_t F, Presence R, class B>
  auto enter(const detail::Finished &finished, B &body) const {
    const detail::Shared &state = core_.state;
    const Field<Record, F, R> field = detail::field<Record, F, R>(finished);
    Scope<F, R> block(state, detail::enter(*state, core_.arms, finished.record),
                      {.site = core_.site});
    detail::open(*state, block.id_);
    using Result = std::invoke_result_t<B &, Scope<F, R> &>;
    if constexpr (std::is_void_v<Result>) {
      body(block);
      detail::close(*state, block.context_);
      detail::push_token(*state, {.kind = detail::Token::Kind::Close});
      return field;
    } else {
      auto result = body(block);
      detail::close(*state, block.context_);
      detail::push_token(*state, {.kind = detail::Token::Kind::Close});
      return std::pair<Field<Record, F, R>, Result>(field, std::move(result));
    }
  }

  detail::ArmCore core_;
};

/// An arm whose value is not kept, `_: "LABEL" reader`, being written; it
/// defines no field, so its readers return no handle
template <std::size_t D, Presence P, std::size_t E, Presence Q>
class DiscardArm {
public:
  /// `optional`: the section may be missing
  [[nodiscard]] DiscardArm<D, P, E, Presence::Maybe> optional() const {
    return DiscardArm<D, P, E, Presence::Maybe>(arm_.optional());
  }
  /// `many`: any number of these sections, in order
  [[nodiscard]] DiscardArm<D, P, detail::next_depth(E), Q> many() const {
    return DiscardArm<D, P, detail::next_depth(E), Q>(arm_.many());
  }
  /// `required when cond`
  [[nodiscard]] DiscardArm<D, P, E, Presence::Maybe>
  required_when(const Expr<bool> &condition) const {
    return DiscardArm<D, P, E, Presence::Maybe>(arm_.required_when(condition));
  }

  /// `_: "LABEL" reader`
  template <Reads R> void read(const R &reader) const {
    arm_.discard_read(detail::arm_head(arm_.core_, false), reader);
  }

  /// `_: "LABEL" scalar default value`
  template <class V>
  void
  read_or(const Scalar<V> &scalar,
          const Expr<typename detail::InExpression<V>::Type> &fallback) const {
    detail::begin_arm(arm_.core_, Arm<D, P, E, Q>::defaulted(
                                      detail::arm_head(arm_.core_, false),
                                      scalar, fallback.ops()));
  }

  /// `_: "LABEL" { ... }`
  template <class F> auto block(F body) const {
    return arm_.discard_block(detail::arm_head(arm_.core_, false), body);
  }

  /// `_: "LABEL" reader`, with a reader that takes a function or a prefix
  // NOLINTNEXTLINE(readability-identifier-naming): `inline` is a keyword
  template <class F> auto inline_(F body) const {
    return arm_.template reader<Q, detail::TargetKind::Discard>(
        detail::arm_head(arm_.core_, false), body);
  }

  /// `_: after "LABEL" reader`
  template <class F> auto after(F body) const {
    return arm_.template reader<Q, detail::TargetKind::Discard>(
        detail::arm_head(arm_.core_, true), body);
  }

  /// `_: "LABEL" keyed lo..hi of ...`
  [[nodiscard]] KeyedDiscardArm<D, P, detail::next_depth(E)>
  keyed(const Expr<std::int64_t> &low, const Expr<std::int64_t> &high) const {
    return KeyedDiscardArm<D, P, detail::next_depth(E)>(
        Arm<D, P, detail::next_depth(E), Presence::Maybe>(
            arm_.keyed_core(low, high)));
  }

private:
  friend class Arms<D, P>;
  template <std::size_t, Presence, std::size_t, Presence>
  friend class DiscardArm;
  explicit DiscardArm(Arm<D, P, E, Q> arm) : arm_(std::move(arm)) {}
  Arm<D, P, E, Q> arm_;
};

/// A keyed arm whose value is not kept, `_: "LABEL" keyed lo..hi of ...`,
/// being written; its readers return no handle
template <std::size_t D, Presence P, std::size_t E> class KeyedDiscardArm {
public:
  /// `... of reader`, with a reader written without a function
  template <Reads R> void read(const R &reader) const {
    arm_.discard_read(arm_.core_.modifier, reader);
  }

  /// `... of scalar default value`
  template <class V>
  void
  read_or(const Scalar<V> &scalar,
          const Expr<typename detail::InExpression<V>::Type> &fallback) const {
    detail::begin_arm(arm_.core_,
                      Arm<D, P, E, Presence::Maybe>::defaulted(
                          arm_.core_.modifier, scalar, fallback.ops()));
  }

  /// `... of { ... }`
  template <class F> auto block(F body) const {
    return arm_.discard_block(arm_.core_.modifier, body);
  }

  /// `... of reader`, with a reader that takes a function or a prefix
  // NOLINTNEXTLINE(readability-identifier-naming): `inline` is a keyword
  template <class F> auto inline_(F body) const {
    return arm_.template reader<Presence::Maybe, detail::TargetKind::Discard>(
        arm_.core_.modifier, body);
  }

private:
  template <std::size_t, Presence, std::size_t, Presence>
  friend class DiscardArm;
  explicit KeyedDiscardArm(Arm<D, P, E, Presence::Maybe> arm)
      : arm_(std::move(arm)) {}
  Arm<D, P, E, Presence::Maybe> arm_;
};

/// A keyed arm being written: a slot without a section is absent unless the
/// arm has a default
template <std::size_t D, Presence P, std::size_t E> class KeyedArm {
public:
  /// `... of reader`, with a reader written without a function
  template <Reads R>
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard)
  Field<typename R::ReadValue, detail::raise(E, R::arrays), Presence::Maybe>
  read(const R &reader) const {
    detail::Tokens tokens = core_.modifier;
    detail::Tokens more = detail::tokens_of(reader);
    tokens.insert(tokens.end(), more.begin(), more.end());
    detail::begin_arm(core_, std::move(tokens));
    using V = R::ReadValue;
    constexpr std::size_t depth = detail::raise(E, R::arrays);
    return detail::field<V, depth, Presence::Maybe>(detail::arm_field(
        core_, false, detail::typed<V, depth, Presence::Maybe>()));
  }

  /// `... of scalar default value`, as present as the block of the sections
  template <class V>
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard)
  Field<V, E, P>
  read_or(const Scalar<V> &scalar,
          const Expr<typename detail::InExpression<V>::Type> &fallback) const {
    detail::begin_arm(core_, Arm<D, P, E, Presence::Maybe>::defaulted(
                                 core_.modifier, scalar, fallback.ops()));
    return detail::field<V, E, P>(
        detail::arm_field(core_, false, detail::typed<V, E, P>()));
  }

  /// `... of { ... }`
  template <class F> auto block(F body) const {
    detail::Tokens tokens = core_.modifier;
    tokens.push_back({.kind = detail::Token::Kind::Open});
    detail::begin_arm(core_, std::move(tokens));
    const detail::Finished finished = detail::arm_field(
        core_, true, detail::typed<Record, E, Presence::Maybe>());
    return Arm<D, P, E, Presence::Maybe>(core_)
        .template enter<E, Presence::Maybe>(finished, body);
  }

  /// `... of reader`, with a reader that takes a function or a prefix, such
  /// as `[n] int`; `body` finishes the reader it is given
  // A statement, whose handle the caller may not need:
  // NOLINTNEXTLINE(modernize-use-nodiscard,readability-identifier-naming)
  template <class F> auto inline_(F body) const {
    return Arm<D, P, E, Presence::Maybe>(core_)
        .template reader<Presence::Maybe, detail::TargetKind::Inline>(
            core_.modifier, body);
  }

private:
  template <std::size_t, Presence, std::size_t, Presence> friend class Arm;
  explicit KeyedArm(detail::ArmCore core) : core_(std::move(core)) {}
  detail::ArmCore core_;
};

/// The branches of a `choice`
template <std::size_t D, Presence P> class Choice {
public:
  Choice(const Choice &) = delete;
  Choice &operator=(const Choice &) = delete;
  Choice(Choice &&) = delete;
  Choice &operator=(Choice &&) = delete;
  ~Choice() = default;

  /// `"pattern" => tag { ... }`: a branch that matches one token. Give the
  /// pattern with Scope::pattern().
  template <class F>
  auto token(std::string_view tag, F body,
             std::source_location site = std::source_location::current()) {
    return branch(0, tag, body, site);
  }

  /// `line "pattern" => tag { ... }`: a branch that matches a whole line
  template <class F>
  auto line(std::string_view tag, F body,
            std::source_location site = std::source_location::current()) {
    return branch(1, tag, body, site);
  }

  /// `otherwise => tag { ... }`: the branch when no other matches
  template <class F>
  auto otherwise(std::string_view tag, F body,
                 std::source_location site = std::source_location::current()) {
    return branch(2, tag, body, site);
  }

private:
  template <std::size_t, Presence, detail::TargetKind> friend class Read;

  Choice(detail::Shared state, std::size_t scope, std::size_t record)
      : state_(std::move(state)), scope_(scope), record_(record) {}

  void begin() { id_ = detail::begin_choice(*state_, scope_, record_); }
  void end() { detail::end_scope(*state_, true); }

  template <class F>
  auto branch(int kind, std::string_view tag, F &body,
              std::source_location site) {
    const std::optional<std::size_t> pattern =
        detail::begin_branch(*state_, id_, kind, tag, site);
    Scope<D, Presence::Maybe> block(state_,
                                    detail::enter(*state_, id_, record_, tag),
                                    {.pattern = pattern, .site = site});
    detail::open(*state_, block.id_);
    using Result = std::invoke_result_t<F &, Scope<D, Presence::Maybe> &>;
    if constexpr (std::is_void_v<Result>) {
      body(block);
      detail::close(*state_, block.context_);
      detail::push_token(*state_, {.kind = detail::Token::Kind::Close});
    } else {
      auto result = body(block);
      detail::close(*state_, block.context_);
      detail::push_token(*state_, {.kind = detail::Token::Kind::Close});
      return result;
    }
  }

  detail::Shared state_;
  std::size_t scope_;
  std::size_t record_;
  std::size_t id_ = 0;
};

/// The block of `instances`, whose fields belong to each instance
class Instances : public Scope<0, Presence::Required> {
public:
  /// `instances n { ... }`: exactly `n` instances. A count that is a path
  /// whose first name is `key` prints in parentheses, `instances (key)`,
  /// since a bare `key` there begins the key clause.
  void
  count(const Expr<std::int64_t> &count,
        std::source_location site = std::source_location::current()) const {
    detail::fill(*state_, id_, count_,
                 {detail::text_token(" "),
                  detail::expr_token(count.ops(), detail::Level::Count)},
                 site);
  }

  /// `instances key path { ... }`: instances selected by the field that the
  /// path `key` names
  template <detail::IntoExpr X>
  void key(const X &key,
           std::source_location site = std::source_location::current()) const {
    detail::fill(*state_, id_, key_,
                 {detail::text_token(" key "),
                  detail::expr_token(detail::ops_of(key), detail::Level::Atom)},
                 site);
  }

private:
  friend class SpecBuilder;
  Instances(detail::Shared state, std::size_t id, detail::Context context,
            std::size_t count, std::size_t key)
      : Scope(std::move(state), id, context), count_(count), key_(key) {}
  std::size_t count_;
  std::size_t key_;
};

/**
 * A reader spec being built. Its statements go to its root block, whose
 * methods it has; the settings are its own methods.
 */
class SpecBuilder : public Scope<0, Presence::Required> {
public:
  /// An empty reader spec, whose errors name the origin `builder`
  SpecBuilder() : Scope(detail::new_state(), 0, {}) {}

  /// Moves the builder; the moved-from one records nothing more
  SpecBuilder(SpecBuilder &&other) noexcept
      : Scope(std::move(other.state_), 0, {}),
        origin_(std::move(other.origin_)) {}
  SpecBuilder &operator=(SpecBuilder &&) = delete;
  SpecBuilder(const SpecBuilder &) = delete;
  SpecBuilder &operator=(const SpecBuilder &) = delete;
  ~SpecBuilder() = default;

  /// Set the origin that errors of the built spec name
  SpecBuilder &origin(std::string_view origin) {
    origin_ = std::string(origin);
    return *this;
  }

  /// `format "name"`
  SpecBuilder &
  format(std::string_view name,
         std::source_location site = std::source_location::current()) {
    return setting(site, "format " + detail::string_literal(name));
  }

  /// `comment "#" "%"`: lines that start with one of `prefixes` are
  /// comments
  SpecBuilder &
  comment(std::initializer_list<std::string_view> prefixes,
          std::source_location site = std::source_location::current()) {
    std::string text = "comment";
    for (const std::string_view prefix : prefixes)
      text += ' ' + detail::string_literal(prefix);
    return setting(site, std::move(text));
  }

  /// `stop "text"`: reading stops at a line that is `text`
  SpecBuilder &
  stop(std::string_view text,
       std::source_location site = std::source_location::current()) {
    return setting(site, "stop " + detail::string_literal(text));
  }

  /// `ignore blank lines`
  SpecBuilder &ignore_blank_lines(
      std::source_location site = std::source_location::current()) {
    return setting(site, "ignore blank lines");
  }

  /// `separators ",;"`: extra characters that separate tokens
  SpecBuilder &
  separators(std::string_view characters,
             std::source_location site = std::source_location::current()) {
    return setting(site, "separators " + detail::string_literal(characters));
  }

  /// `param name: scalar`: a value the caller sets for each read
  template <class V>
  Param<typename detail::InExpression<V>::Type>
  param(std::string_view name, const Scalar<V> &scalar,
        std::source_location site = std::source_location::current()) {
    return make_param<typename detail::InExpression<V>::Type>(
        name, scalar.tokens(), std::nullopt, site);
  }

  /// `param name: scalar = default`
  template <class V>
  Param<typename detail::InExpression<V>::Type>
  param_or(std::string_view name, const Scalar<V> &scalar,
           const Expr<typename detail::InExpression<V>::Type> &fallback,
           std::source_location site = std::source_location::current()) {
    return make_param<typename detail::InExpression<V>::Type>(
        name, scalar.tokens(), fallback.ops(), site);
  }

  /// `instances { ... }`: the input holds instances, each read by `body`.
  /// Set a count and a key with Instances::count() and Instances::key().
  template <class F>
  auto instances(F body,
                 std::source_location site = std::source_location::current()) {
    std::size_t count = 0;
    std::size_t key = 0;
    const std::size_t id = detail::begin_instances(*state_, site, count, key);
    Instances block(state_, id, {.site = site}, count, key);
    if constexpr (std::is_void_v<std::invoke_result_t<F &, Instances &>>) {
      body(block);
      detail::end_instances(*state_, count, key);
    } else {
      auto result = body(block);
      detail::end_instances(*state_, count, key);
      return result;
    }
  }

  /// The text of the reader spec so far
  [[nodiscard]] std::string source() const { return detail::source(*state_); }

  /// Check the builder, print the reader spec and parse it, with the host
  /// libraries `libraries` for qualified names; throws BuildError
  [[nodiscard]] Spec build(std::span<const Library> libraries = {}) const {
    std::expected<Spec, BuildError> built = try_build(libraries);
    if (!built)
      throw std::move(built.error());
    return std::move(*built);
  }

  /// As build(), returning the BuildError
  [[nodiscard]] std::expected<Spec, BuildError>
  try_build(std::span<const Library> libraries = {}) const {
    return detail::build(*state_, origin_, libraries);
  }

private:
  SpecBuilder &setting(std::source_location site, std::string text) {
    detail::statement(*state_, 0, site, {detail::text_token(std::move(text))});
    return *this;
  }

  template <class T>
  Param<T> make_param(std::string_view name, detail::Tokens scalar,
                      std::optional<detail::Ops> fallback,
                      std::source_location site) {
    detail::Origin origin;
    std::string_view interned;
    detail::param(*state_, name, std::move(scalar), std::move(fallback), site,
                  origin, interned);
    return detail::HandleOrigin::param<T>(origin, interned);
  }

  std::string origin_ = "builder";
};

} // namespace iris::build

namespace iris {

// The operators of builder expressions, which argument-dependent lookup
// finds for iris::Field too
/// @cond
using build::operator+;
using build::operator-;
using build::operator*;
using build::operator/;
using build::operator%;
using build::operator&&;
using build::operator||;
using build::operator<;
using build::operator<=;
using build::operator>;
using build::operator>=;
using build::operator==;
using build::operator!=;
using build::operator!;
/// @endcond

} // namespace iris
