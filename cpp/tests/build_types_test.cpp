// The types that iris::Data::get() gives for handles of every value type,
// depth and presence, as the table of <iris/handle.hpp> documents them, and
// the handles that builder statements return. The test passes when it
// compiles.

#include <iris/build.hpp>
#include <iris/iris.hpp>

#include <concepts>
#include <cstdint>
#include <cstdlib>
#include <optional>
#include <string>
#include <string_view>
#include <utility>

namespace {

using iris::Presence;

template <class V, std::size_t D = 0, Presence P = Presence::Required>
using Get = decltype(std::declval<const iris::Data &>().get(
    std::declval<const iris::Field<V, D, P> &>()));

// One value of each value type.
static_assert(std::same_as<Get<std::int64_t>, std::int64_t>);
static_assert(std::same_as<Get<iris::BigInt>, std::string_view>);
static_assert(std::same_as<Get<double>, double>);
static_assert(std::same_as<Get<bool>, bool>);
static_assert(std::same_as<Get<std::string>, std::string_view>);
static_assert(std::same_as<Get<iris::Record>, iris::Value>);
static_assert(std::same_as<Get<iris::Dynamic>, iris::Value>);
static_assert(std::same_as<Get<iris::Matrix<std::int64_t>>, iris::IntMatrix>);
static_assert(std::same_as<Get<iris::Matrix<double>>, iris::FloatMatrix>);
static_assert(
    std::same_as<Get<iris::Matrix<iris::BigInt>>, iris::BigIntMatrix>);

// Depths 1 to 3, and a depth left to the data.
static_assert(std::same_as<Get<std::int64_t, 1>,
                           iris::Column<std::int64_t, Presence::Required>>);
static_assert(std::same_as<Get<std::string, 2>,
                           iris::Rows<std::string, 2, Presence::Required>>);
static_assert(
    std::same_as<Get<double, 3>, iris::Rows<double, 3, Presence::Required>>);
static_assert(std::same_as<iris::Rows<double, 3, Presence::Required>::Row,
                           iris::Rows<double, 2, Presence::Required>>);
static_assert(std::same_as<iris::Rows<double, 2, Presence::Required>::Row,
                           iris::Column<double, Presence::Required>>);
static_assert(
    std::same_as<iris::Column<double, Presence::Required>::Element, double>);
static_assert(std::same_as<Get<std::int64_t, iris::dynamic_depth>,
                           iris::Values<std::int64_t>>);
static_assert(std::same_as<Get<std::int64_t, 9>,
                           iris::Rows<std::int64_t, 9, Presence::Required>>);

// Maybe wraps every position that can be absent, the whole value included.
static_assert(std::same_as<Get<std::int64_t, 0, Presence::Maybe>,
                           std::optional<std::int64_t>>);
static_assert(std::same_as<Get<std::string, 0, Presence::Maybe>,
                           std::optional<std::string_view>>);
static_assert(
    std::same_as<Get<std::int64_t, 1, Presence::Maybe>,
                 std::optional<iris::Column<std::int64_t, Presence::Maybe>>>);
static_assert(std::same_as<iris::Column<std::int64_t, Presence::Maybe>::Element,
                           std::optional<std::int64_t>>);
static_assert(
    std::same_as<iris::Rows<std::int64_t, 2, Presence::Maybe>::Row,
                 std::optional<iris::Column<std::int64_t, Presence::Maybe>>>);
static_assert(
    std::same_as<Get<std::int64_t, iris::dynamic_depth, Presence::Maybe>,
                 iris::Values<std::int64_t>>);

// maybe(), dynamic() and any_depth() keep the path and change the type.
constexpr iris::Field<std::int64_t, 2> machine{"jobs.steps.machine"};
static_assert(std::same_as<decltype(machine.maybe()),
                           iris::Field<std::int64_t, 2, Presence::Maybe>>);
static_assert(
    std::same_as<decltype(machine.dynamic()), iris::Field<iris::Dynamic, 2>>);
static_assert(std::same_as<decltype(machine.any_depth()),
                           iris::Field<std::int64_t, iris::dynamic_depth>>);
static_assert(machine.any_depth().path() == "jobs.steps.machine");
static_assert(machine.maybe().path() == "jobs.steps.machine");
static_assert(machine.name() == "machine");

// The handles that builder statements return.
using namespace iris::build;
using Builder = SpecBuilder;
using IntField = decltype(std::declval<Builder &>().field("n").read(int_()));
static_assert(std::same_as<IntField, Field<std::int64_t>>);
using FloatColumn = decltype(std::declval<Builder &>()
                                 .field("xs")
                                 .each(std::int64_t{2})
                                 .read(float_()));
static_assert(std::same_as<FloatColumn, Field<double, 1>>);
using Words =
    decltype(std::declval<Builder &>().field("ws").open().line().read(word()));
static_assert(std::same_as<Words, Field<std::string, 1>>);
using Big = decltype(std::declval<Builder &>().field("b").read(bigint()));
static_assert(std::same_as<Big, Field<BigInt>>);
using Cells = decltype(std::declval<Builder &>().field("m").read(
    matrix(std::int64_t{1}, std::int64_t{1}, float_())));
static_assert(std::same_as<Cells, Field<Matrix<double>>>);
using Decimals =
    decltype(std::declval<Builder &>().field("d").read(decimal(2)));
static_assert(std::same_as<Decimals, Field<std::int64_t>>);
using Local = decltype(std::declval<Builder &>().let(
    "l", std::declval<const Field<std::int64_t> &>() + 1));
static_assert(!std::same_as<Local, Field<std::int64_t>>);
using Computed = decltype(std::declval<Builder &>().compute(
    "c", std::declval<const Field<std::int64_t> &>() > 1));
static_assert(std::same_as<Computed, Field<bool>>);

} // namespace

int main() { return EXIT_SUCCESS; }
