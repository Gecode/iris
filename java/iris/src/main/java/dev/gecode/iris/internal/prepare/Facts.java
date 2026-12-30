package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.internal.syntax.Ast;
import dev.gecode.iris.internal.syntax.Region;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.NavigableMap;
import java.util.Set;
import java.util.TreeMap;
import java.util.stream.IntStream;
import org.jspecify.annotations.Nullable;

/**
 * What a passed check guarantees: that values are present, which arm a variant has, that scalars
 * equal or differ from a literal, and that integers and sizes lie within bounds.
 *
 * <p>A guaranteed value of the record that the check stands in is required in the result, as is the
 * field of a {@code required when} section whose condition the facts decide true, which is a fact
 * too, and a variant there keeps only its known arm. The facts also decide later conditions.
 * Expressions keep the declared types, so {@code flatten} still removes the declared layer and each
 * use of an optional value still demands it, but the fields of a variant with a known arm are those
 * of that arm.
 *
 * <p>A failed check rejects an instance without ending the read of the file, so the reads and
 * computed values after a check of an instance cannot rely on what it establishes. Its later checks
 * can, since a rejected instance skips them, and so can its result.
 */
final class Facts {
  /** A step of a path, or what is known about the value at its end. */
  sealed interface Step {
    /** A field of a record, or of whichever arm of a variant has it. */
    record Member(String name) implements Step {}

    /** The element of an array that a literal index selects. */
    record Index(long index) implements Step {}

    /** Every element of an array. */
    record Each() implements Step {}

    /** The variant has the arm with a tag. */
    record Tag(String tag) implements Step {}

    /** The scalar equals a literal. */
    record Equal(Plan.Const literal) implements Step {}

    /** The scalar differs from a literal. */
    record Unequal(Plan.Const literal) implements Step {}

    /** The size of an array, matrix or string, about which only literals and bounds tell. */
    record Size() implements Step {}

    /** The integer is {@code bound} or greater. */
    record AtLeast(BigInteger bound) implements Step {}

    /** The integer is {@code bound} or less. */
    record AtMost(BigInteger bound) implements Step {}
  }

  /** The last step of the key of facts that tell something about one value. */
  enum Known implements Step {
    /** Which arm it has: the key of every {@link Step.Tag}. */
    TAG,

    /** Which literal it equals: the key of every {@link Step.Equal}. */
    VALUE,

    /** Its lower bound: the key of every {@link Step.AtLeast}. */
    LEAST,

    /** Its upper bound: the key of every {@link Step.AtMost}. */
    GREATEST
  }

  /**
   * A path from a field or slot through fields, elements that a literal index selects and whole
   * arrays. As a fact, its value is present; if it ends in {@link Step.Tag}, that is known about
   * its value as well. If it ends in another step that {@linkplain #tellsValue tells} what a value
   * is, it says nothing of presence, which is a fact of its own.
   *
   * @param place the depth of the record of the field, or the slot
   * @param field the field name, or null for a slot
   * @param steps the steps after it
   */
  record Path(int place, @Nullable String field, List<Step> steps) {
    Path then(Step step) {
      return then(List.of(step));
    }

    private Path then(List<Step> more) {
      List<Step> all = new ArrayList<>(steps);
      all.addAll(more);
      return new Path(place, field, List.copyOf(all));
    }

    /** Returns whether the path tells what a value is, rather than only that it is present. */
    private boolean tellsValue() {
      return !steps.isEmpty()
          && switch (steps.getLast()) {
            case Step.Tag tag -> true;
            case Step.Equal equal -> true;
            case Step.Unequal unequal -> true;
            case Step.AtLeast bound -> true;
            case Step.AtMost bound -> true;
            case Step.Member member -> false;
            case Step.Index index -> false;
            case Step.Each each -> false;
            case Step.Size size -> false;
            case Known known -> false;
          };
    }

    /** Returns whether the path as a fact tells that a value is present. */
    private boolean tellsPresence() {
      return !tellsValue() || steps.getLast() instanceof Step.Tag;
    }

    /** Returns the path of the first {@code kept} steps. */
    private Path prefix(int kept) {
      return new Path(place, field, steps.subList(0, kept));
    }

    /** Returns the facts that the value here is present, and so is each value on the way to it. */
    private List<Path> presence() {
      return IntStream.rangeClosed(0, steps.size()).mapToObj(this::prefix).toList();
    }

    /** Returns the number of steps up to the first literal index, that one included, or 0. */
    private int firstElement() {
      for (int k = 0; k < steps.size(); k++) {
        if (steps.get(k) instanceof Step.Index) {
          return k + 1;
        }
      }
      return 0;
    }

    /** Returns the bound that the path as a fact gives, or null. */
    @Nullable BigInteger bound() {
      return steps.isEmpty()
          ? null
          : switch (steps.getLast()) {
            case Step.AtLeast(BigInteger bound) -> bound;
            case Step.AtMost(BigInteger bound) -> bound;
            default -> null;
          };
    }

    /** Returns whether this bound excludes more than {@code other}, one with the same key. */
    boolean tighter(Path other) {
      BigInteger bound = bound();
      BigInteger known = other.bound();
      if (bound == null || known == null) {
        return false;
      }
      int order = bound.compareTo(known);
      return steps.getLast() instanceof Step.AtLeast ? order > 0 : order < 0;
    }

    /** Returns the tighter of two bounds with one key, of which either can be missing. */
    static @Nullable Path tightest(@Nullable Path one, @Nullable Path other) {
      if (one == null || other == null) {
        return one == null ? other : one;
      }
      return other.tighter(one) ? other : one;
    }

    /**
     * Returns what facts are looked up by. The facts that give one value a tag have one key, and so
     * have those that make it equal to a literal, since the first of them decides every test of the
     * value. The bounds on one side of a value have one key too, since the tightest decides.
     * Another fact is its own key.
     */
    Path key() {
      Step known =
          steps.isEmpty()
              ? null
              : switch (steps.getLast()) {
                case Step.Tag tag -> Known.TAG;
                case Step.Equal equal -> Known.VALUE;
                case Step.AtLeast bound -> Known.LEAST;
                case Step.AtMost bound -> Known.GREATEST;
                default -> null;
              };
      return known == null ? this : value().then(known);
    }

    /** Returns the path of the value that this path tells something about. */
    private Path value() {
      return prefix(steps.size() - 1);
    }
  }

  /** The facts that a bool guarantees when it is true and when it is false. */
  private record Outcomes(List<Path> whenTrue, List<Path> whenFalse) {
    static final Outcomes NONE = new Outcomes(List.of(), List.of());
  }

  /** What a computed field or local value stands for in later facts. */
  private sealed interface Alias {
    record Same(Path path) implements Alias {}

    record Test(Outcomes outcomes, Decision decision) implements Alias {}
  }

  private final Preparer preparer;

  private final Map<Path, Alias> aliases = new HashMap<>();

  /** The optional computed fields and local values that every accepted instance has. */
  private final Set<Path> certain = new HashSet<>();

  /** Whether the statements being prepared belong to an instance. */
  private boolean inInstance;

  /** Whether the expression being prepared belongs to a check. */
  private boolean inCheck;

  Facts(Preparer preparer) {
    this.preparer = preparer;
  }

  /** Notes that the statements prepared from now on belong to an instance. */
  void enterInstance() {
    inInstance = true;
  }

  /** Notes whether the expressions prepared from now on belong to a check. */
  void inCheck(boolean check) {
    inCheck = check;
  }

  /**
   * Notes that the field {@code name} of the record of {@code scope} is {@code value}, if given.
   */
  void field(String name, Plan.@Nullable Expr value, Scope scope) {
    bind(new Path(scope.depth(), name, List.of()), value, scope);
  }

  /** Notes that {@code slot} is new, so that nothing is known about its value. */
  void slot(int slot) {
    Path name = new Path(slot, null, List.of());
    aliases.remove(name);
    certain.remove(name);
  }

  /** Notes that {@code slot} is {@code value}. */
  void slot(int slot, Plan.Expr value, Scope scope) {
    bind(new Path(slot, null, List.of()), value, scope);
  }

  private void bind(Path name, Plan.@Nullable Expr value, Scope scope) {
    boolean known = value != null && optional(value) && certain(value, scope);
    aliases.remove(name);
    certain.remove(name);
    if (value == null) {
      return;
    }
    if (known) {
      certain.add(name);
    }
    if (Plan.type(value).scalar() == Type.Scalar.BOOL && !optional(value)) {
      aliases.put(name, new Alias.Test(outcomes(value), decision(value)));
      return;
    }
    Path path = path(value);
    if (path != null) {
      aliases.put(name, new Alias.Same(path));
      if (name.field() != null && path.firstElement() > 0) {
        scope.record().copies.add(path, name.field());
      }
    }
  }

  private static boolean optional(Plan.Expr value) {
    return Plan.type(value) instanceof Shape shape && shape.optional();
  }

  /**
   * Applies a passed check of {@code condition} to the record and scope that it stands in. A fact
   * that contradicts those before it adds nothing.
   */
  void check(Plan.Expr condition, Scope scope) {
    List<Path> guaranteed = new ArrayList<>();
    var added = new FactList();
    Decision.Source known = known(scope, true, added);
    for (Path path : outcomes(condition).whenTrue()) {
      if (!contradicts(known, path)) {
        guaranteed.add(path);
        added.add(path);
      }
    }
    for (Path path : guaranteed) {
      if (path.tellsPresence()) {
        if (path.field() != null && path.place() == scope.depth()) {
          scope.record().require(path.field(), path.steps());
        }
        scope.record().copies.require(path, scope.record());
      }
    }
    decide(guaranteed, added, known, scope);
    guaranteed.forEach(path -> establish(path, scope));
  }

  /** Notes that {@code fact} holds in {@code scope} after a check or sections that tell it. */
  private void establish(Path fact, Scope scope) {
    // Outside an instance both lists of the scope hold the same facts.
    scope.add(fact, /* accept= */ true);
    if (!inInstance) {
      scope.add(fact, /* accept= */ false);
    }
  }

  /**
   * Assumes in {@code scope} what {@code condition} tells about values if it is {@code value}. A
   * fact that contradicts those before it adds nothing.
   */
  void suppose(Plan.Expr condition, boolean value, Scope scope) {
    Outcomes outcomes = outcomes(condition);
    var none = new FactList();
    for (Path path : value ? outcomes.whenTrue() : outcomes.whenFalse()) {
      for (boolean accept : new boolean[] {false, true}) {
        if (!contradicts(known(scope, accept, none), path)) {
          scope.add(path, accept);
        }
      }
    }
  }

  /** Returns whether {@code known} decides that what {@code fact} tells of a value is false. */
  private boolean contradicts(Decision.Source known, Path fact) {
    Decision told =
        fact.steps().isEmpty()
            ? null
            : switch (fact.steps().getLast()) {
              case Step.Tag(String tag) -> new Decision.Tag(fact.value(), tag);
              case Step.Equal(Plan.Const literal) ->
                  new Decision.Equal(fact.value(), literal, integer(literal), true);
              case Step.Unequal(Plan.Const literal) ->
                  new Decision.Equal(fact.value(), literal, integer(literal), false);
              case Step.AtLeast(BigInteger bound) ->
                  new Decision.AtLeast(fact.value(), bound, true);
              case Step.AtMost(BigInteger bound) ->
                  new Decision.AtLeast(fact.value(), bound.add(BigInteger.ONE), false);
              default -> null;
            };
    return told != null && Boolean.FALSE.equals(new Decision.Decider(known).decide(told));
  }

  /** Returns the tag that the variant {@code expression} is known to have in {@code scope}. */
  @Nullable String knownTag(Plan.Expr expression, Scope scope) {
    Path path = path(expression);
    return path == null ? null : tag(path, scope, inCheck);
  }

  /**
   * Returns whether {@code expression} has a value in every instance that the checks before it
   * accept, by its type and what they tell of the values on its path.
   */
  boolean certain(Plan.Expr expression, Scope scope) {
    if (!optional(expression)) {
      return true;
    }
    if (!(expression instanceof Plan.Load load)) {
      return false;
    }
    boolean present = certain.contains(name(load.root())) || present(prefix(load, 0), scope);
    for (int k = 0; k < load.selectors().size(); k++) {
      if (!(load.selectors().get(k) instanceof Plan.Member(String name, Shape base, Shape at))) {
        present = present(prefix(load, k + 1), scope);
        continue;
      }
      if (present || !base.optional()) {
        Shape known = Shape.present(base);
        Path path = path(prefix(load, k));
        String tag = path == null ? null : tag(path, scope, true);
        if (tag != null && known.content() instanceof Shape.VariantShape arms) {
          known = Shape.known(known, arms.arm(tag));
        }
        Shape selected = known.select(name);
        present = selected != null && !selected.optional();
      }
      present = present || present(prefix(load, k + 1), scope);
    }
    return present;
  }

  /** Returns {@code load} without its selectors after the first {@code kept}. */
  private static Plan.Load prefix(Plan.Load load, int kept) {
    return new Plan.Load(
        load.root(), load.selectors().subList(0, kept), load.type(), load.region());
  }

  /** Returns whether a fact tells that every accepted instance has the value of {@code load}. */
  private boolean present(Plan.Load load, Scope scope) {
    Path path = path(load);
    return path != null && scope.fact(List.of(path), true) != null;
  }

  private static @Nullable String tag(Path variant, Scope scope, boolean accepted) {
    Path fact = scope.fact(List.of(variant.then(Known.TAG)), accepted);
    return fact != null && fact.steps().getLast() instanceof Step.Tag(String tag) ? tag : null;
  }

  /**
   * Notes that the field {@code name} of the record of {@code scope}, a {@code required when}
   * section, is present in every accepted instance where {@code condition} holds.
   */
  void require(String name, Plan.Expr condition, Scope scope) {
    scope.record().requirements.add(name, decision(condition));
  }

  /**
   * Requires each field that {@link #require} noted for the record of {@code scope} after the first
   * {@code earlier} ones, if its condition holds wherever the facts of {@code scope} do. That the
   * field is present is a fact for those after it.
   */
  void decideFrom(int earlier, Scope scope) {
    Requirements requirements = scope.record().requirements;
    if (requirements.size() > earlier) {
      var decider = new Decision.Decider(known(scope, true, new FactList()));
      for (Requirement requirement : requirements.from(earlier)) {
        if (requirement.decide(decider, scope)) {
          establish(requirement.fact(scope), scope);
        }
      }
    }
  }

  /**
   * Returns the facts that hold in {@code scope}, followed by {@code added}.
   *
   * @param accept whether to include the facts that hold unless a check has rejected the instance
   */
  private static Decision.Source known(Scope scope, boolean accept, FactList added) {
    return new Decision.Source() {
      @Override
      public @Nullable Path first(List<Path> keys) {
        Path fact = scope.fact(keys, accept);
        return fact == null ? added.first(keys) : fact;
      }

      @Override
      public @Nullable Path bound(Path key) {
        return Path.tightest(scope.bound(key, accept), added.bound(key));
      }
    };
  }

  /**
   * Requires each field that {@link #require} noted for the record of {@code scope} whose condition
   * holds wherever {@code known} does, the facts of {@code scope} and {@code guaranteed}. A
   * condition was decided by the facts of the scope when they were established, so only those are
   * tried that a fact with a new key or a tighter bound can decide. That a field is present is one
   * more guaranteed fact, which can decide others.
   *
   * @param added the same facts as {@code guaranteed}, where {@code known} finds them
   */
  private static void decide(
      List<Path> guaranteed, FactList added, Decision.Source known, Scope scope) {
    Requirements requirements = scope.record().requirements;
    if (requirements.size() == 0) {
      return;
    }
    var decider = new Decision.Decider(known);
    for (int k = 0; k < guaranteed.size(); k++) {
      Path fact = guaranteed.get(k);
      Path key = fact.key();
      Collection<Requirement> decided;
      if (fact.bound() != null) {
        decided = requirements.comparedBy(fact, scope.bound(key, true));
      } else {
        decided = requirements.decidedBy(key);
        if (decided.isEmpty() || scope.fact(List.of(key), true) != null) {
          continue;
        }
      }
      for (Requirement requirement : decided) {
        if (requirement.decide(decider, scope)) {
          guaranteed.add(requirement.fact(scope));
          added.add(requirement.fact(scope));
        }
      }
    }
  }

  /**
   * The computed fields of a record that copy one element of an array, or a part of it. The array
   * has one shape for all of its elements, so what a fact tells of one shows in these fields alone.
   */
  static final class Copies {
    /** The names of the fields by the path that they copy. */
    private final Map<Path, List<String>> byPath = new HashMap<>();

    /**
     * How many of the copies of its first steps a fact has reached, by the fact and their number.
     */
    private final Map<Path, Map<Integer, Integer>> reached = new HashMap<>();

    private void add(Path path, String field) {
      byPath.computeIfAbsent(path, copied -> new ArrayList<>()).add(field);
    }

    /** Requires in {@code record} what {@code fact}, of presence or a tag, tells of the copies. */
    private void require(Path fact, Scope.Fields record) {
      int first = fact.firstElement();
      if (first == 0 || byPath.isEmpty()) {
        return;
      }
      for (int kept = first; kept <= fact.steps().size(); kept++) {
        List<String> fields = byPath.get(fact.prefix(kept));
        if (fields == null) {
          continue;
        }
        List<Step> rest = fact.steps().subList(kept, fact.steps().size());
        Integer before =
            reached.computeIfAbsent(fact, known -> new HashMap<>()).put(kept, fields.size());
        fields
            .subList(before == null ? 0 : before, fields.size())
            .forEach(field -> record.require(field, rest));
      }
    }
  }

  /** The {@code required when} sections of a record. */
  static final class Requirements {
    private final List<Requirement> all = new ArrayList<>();

    /** Those that a fact with a key can decide, in the order of their sections. */
    private final Map<Path, List<Requirement>> byKey = new HashMap<>();

    /** Those that compare the value at a path with integers, by those integers. */
    private final Map<Path, NavigableMap<BigInteger, Set<Requirement>>> byInteger = new HashMap<>();

    private void add(String field, Decision condition) {
      var requirement = new Requirement(field, condition);
      all.add(requirement);
      Set<Path> keys = new LinkedHashSet<>();
      Decision.forEach(
          condition,
          part -> {
            keys.addAll(Decision.own(part));
            switch (part) {
              case Decision.AtLeast order -> addCompared(order.path(), order.least(), requirement);
              case Decision.Equal equal when equal.integer() != null ->
                  addCompared(equal.path(), equal.integer(), requirement);
              default -> {}
            }
          });
      for (Path key : keys) {
        byKey.computeIfAbsent(key, fact -> new ArrayList<>()).add(requirement);
      }
    }

    private void addCompared(Path value, BigInteger integer, Requirement requirement) {
      byInteger
          .computeIfAbsent(value, path -> new TreeMap<>())
          .computeIfAbsent(integer, compared -> new LinkedHashSet<>())
          .add(requirement);
    }

    int size() {
      return all.size();
    }

    private List<Requirement> from(int earlier) {
      return all.subList(earlier, all.size());
    }

    private List<Requirement> decidedBy(Path key) {
      return byKey.getOrDefault(key, List.of());
    }

    /**
     * Returns those that {@code fact}, a bound, can help to decide where {@code known} or no bound
     * was known before: those that compare its value with an integer from the one bound to the
     * other. The earlier bound decides a comparison with any integer that it excludes. A section
     * thus counts once for each bound that passes it, however many checks tighten the bounds.
     */
    private Set<Requirement> comparedBy(Path fact, @Nullable Path known) {
      NavigableMap<BigInteger, Set<Requirement>> compared = byInteger.get(fact.value());
      BigInteger bound = fact.bound();
      if (compared == null || bound == null || (known != null && !fact.tighter(known))) {
        return Set.of();
      }
      boolean lower = fact.steps().getLast() instanceof Step.AtLeast;
      BigInteger before = known == null ? null : known.bound();
      if (before != null) {
        compared = lower ? compared.tailMap(before, true) : compared.headMap(before, true);
      }
      compared = lower ? compared.headMap(bound, true) : compared.tailMap(bound, true);
      Set<Requirement> found = new LinkedHashSet<>();
      compared.values().forEach(found::addAll);
      return found;
    }
  }

  /** The field of a {@code required when} section and its condition. */
  private static final class Requirement {
    private final String field;
    private final Decision condition;

    /** Whether the facts have decided the condition true. */
    private boolean met;

    Requirement(String field, Decision condition) {
      this.field = field;
      this.condition = condition;
    }

    /**
     * Requires the field if {@code decider} decides the condition true now, and returns whether.
     */
    boolean decide(Decision.Decider decider, Scope scope) {
      if (met || !Boolean.TRUE.equals(decider.decide(condition))) {
        return false;
      }
      met = true;
      scope.record().require(field, List.of());
      decider.reopen();
      return true;
    }

    /** Returns the fact that the field, one of the record of {@code scope}, is present. */
    Path fact(Scope scope) {
      return new Path(scope.depth(), field, List.of());
    }
  }

  /** Returns how facts decide {@code condition}, a bool. */
  private Decision decision(Plan.Expr condition) {
    return switch (condition) {
      case Plan.Const constant -> new Decision.Constant(constant.value() != 0);
      case Plan.Load load ->
          (load.selectors().isEmpty()
                  && aliases.get(name(load.root())) instanceof Alias.Test(var outcomes, var test))
              ? test
              : Decision.UNKNOWN;
      case Plan.Not not -> new Decision.Not(decision(not.operand()));
      case Plan.Logic logic ->
          new Decision.Logic(logic.and(), decision(logic.left()), decision(logic.right()));
      case Plan.Present present -> {
        Path path = path(present.target());
        yield path == null ? Decision.UNKNOWN : new Decision.Present(path);
      }
      case Plan.TagTest test -> {
        Path path = path(test.target());
        yield path == null ? Decision.UNKNOWN : new Decision.Tag(path, test.tag());
      }
      case Plan.Compare compare when !compare.operator().ordered() -> {
        Equality equality = equality(compare);
        yield equality == null
            ? Decision.UNKNOWN
            : new Decision.Equal(
                equality.path(),
                equality.literal(),
                integer(equality.literal()),
                compare.operator() == Ast.Operator.EQUAL);
      }
      case Plan.Compare compare -> {
        Order order = order(compare);
        yield order == null
            ? Decision.UNKNOWN
            : new Decision.AtLeast(order.path(), order.least(), order.holds());
      }
      default -> Decision.UNKNOWN;
    };
  }

  /** A scalar at a path, or the size of the value there, compared with a literal. */
  private record Equality(Path path, Plan.Const literal) {}

  /** Returns the path and literal that {@code compare} compares, or null. A float has none. */
  private @Nullable Equality equality(Plan.Compare compare) {
    if (compare.type() == Type.Scalar.FLOAT) {
      return null;
    }
    Plan.Const left = literal(compare.left());
    Plan.Const right = literal(compare.right());
    if ((left == null) == (right == null)) {
      return null;
    }
    Path path = measured(left == null ? compare.left() : compare.right());
    return path == null ? null : new Equality(path, left == null ? right : left);
  }

  /** Returns the literal that {@code expression} is, also after minus signs, or null. */
  private Plan.@Nullable Const literal(Plan.Expr expression) {
    int signs = 0;
    Plan.Expr operand = expression;
    while (operand instanceof Plan.Negate negate) {
      operand = negate.operand();
      signs++;
    }
    if (!(operand instanceof Plan.Const literal)) {
      return null;
    }
    if (signs == 0) {
      return literal;
    }
    if (literal.type() == Type.Scalar.INT) {
      // Negating the least int fails.
      long value = literal.value();
      return value == Long.MIN_VALUE
          ? null
          : new Plan.Const(signs % 2 == 0 ? value : -value, Type.Scalar.INT);
    }
    BigInteger value = preparer.integer(literal);
    return new Plan.Const(
        preparer.literal(signs % 2 == 0 ? value : value.negate()), Type.Scalar.BIGINT);
  }

  /** Returns the value of {@code literal} if it is an int or a big integer, or null. */
  private @Nullable BigInteger integer(Plan.Const literal) {
    return literal.type() == Type.Scalar.INT || literal.type() == Type.Scalar.BIGINT
        ? preparer.integer(literal)
        : null;
  }

  /** Returns the path that {@code expression} names, or that of the size it is, or null. */
  private @Nullable Path measured(Plan.Expr expression) {
    if (expression instanceof Plan.Size(Plan.Expr target)) {
      Path path = path(target);
      return path == null ? null : path.then(new Step.Size());
    }
    return path(expression);
  }

  /**
   * An order comparison of an integer or size at a path with a literal, which says that the value
   * is {@code least} or greater, or that it is less.
   */
  private record Order(Path path, BigInteger least, boolean holds) {}

  /** Returns what the order comparison {@code compare} says, or null. */
  private @Nullable Order order(Plan.Compare compare) {
    if (compare.type() != Type.Scalar.INT && compare.type() != Type.Scalar.BIGINT) {
      return null;
    }
    Equality compared = equality(compare);
    if (compared == null) {
      return null;
    }
    Ast.Operator operator = compare.operator();
    boolean greater = operator == Ast.Operator.GREATER || operator == Ast.Operator.GREATER_EQUAL;
    boolean strict = operator == Ast.Operator.GREATER || operator == Ast.Operator.LESS;
    // `n > 3` and `n <= 3` speak of 4, and `3 > n` and `3 <= n` of 3.
    boolean holds = greater == (literal(compare.left()) == null);
    BigInteger value = preparer.integer(compared.literal());
    return new Order(compared.path(), strict == holds ? value.add(BigInteger.ONE) : value, holds);
  }

  private static Path name(Plan.Root root) {
    return switch (root) {
      case Plan.FieldRoot field -> new Path(field.depth(), field.name(), List.of());
      case Plan.SlotRoot slot -> new Path(slot.slot(), null, List.of());
    };
  }

  /**
   * Returns the path that {@code expression} names, following local values and computed fields, or
   * null if it names none: a field projected through an array has no such path, nor has an element
   * unless a literal selects it.
   */
  private @Nullable Path path(Plan.Expr expression) {
    if (!(expression instanceof Plan.Load load)) {
      return null;
    }
    Path path = name(load.root());
    if (aliases.get(path) instanceof Alias.Same(Path same)) {
      path = same;
    }
    Type type =
        switch (load.root()) {
          case Plan.FieldRoot field -> field.shape();
          case Plan.SlotRoot slot -> slot.type();
        };
    for (Plan.Selector selector : load.selectors()) {
      if (!(type instanceof Shape shape)) {
        return null;
      }
      switch (selector) {
        case Plan.Member(String name, Shape base, Shape selected) -> {
          if (!(shape.content() instanceof Shape.RecordShape
              || shape.content() instanceof Shape.VariantShape)) {
            return null;
          }
          path = path.then(new Step.Member(name));
          type = selected;
        }
        case Plan.Subscript(Plan.Expr index, Region before, Region region) -> {
          Plan.Const literal = literal(index);
          if (literal == null || !(shape.content() instanceof Shape.Rows)) {
            return null;
          }
          path = path.then(new Step.Index(literal.value()));
          type = Shape.element(shape);
        }
      }
    }
    return path;
  }

  private Outcomes outcomes(Plan.Expr expression) {
    return switch (expression) {
      case Plan.Present present -> {
        Path path = path(present.target());
        yield path == null ? Outcomes.NONE : new Outcomes(path.presence(), List.of());
      }
      case Plan.Load load ->
          (load.selectors().isEmpty()
                  && aliases.get(name(load.root())) instanceof Alias.Test(var outcomes, var test))
              ? outcomes
              : Outcomes.NONE;
      case Plan.Not not -> {
        Outcomes operand = outcomes(not.operand());
        yield new Outcomes(
            /* whenTrue= */ operand.whenFalse(), /* whenFalse= */ operand.whenTrue());
      }
      case Plan.Logic logic -> {
        Outcomes left = outcomes(logic.left());
        Outcomes right = outcomes(logic.right());
        // The right operand is evaluated only if the left one does not decide the result.
        yield logic.and()
            ? new Outcomes(
                union(left.whenTrue(), right.whenTrue()),
                common(left.whenFalse(), union(left.whenTrue(), right.whenFalse())))
            : new Outcomes(
                common(left.whenTrue(), union(left.whenFalse(), right.whenTrue())),
                union(left.whenFalse(), right.whenFalse()));
      }
      case Plan.Compare compare -> comparison(compare);
      case Plan.TagTest test -> {
        // Either value demanded the variant.
        Path path = path(test.target());
        if (path == null) {
          yield Outcomes.NONE;
        }
        List<Path> presence = path.presence();
        List<Path> tagged = new ArrayList<>(presence);
        tagged.add(path.then(new Step.Tag(test.tag())));
        yield new Outcomes(List.copyOf(tagged), presence);
      }
      case Plan.Fold fold when fold.kind() == Plan.FoldKind.ALL && fold.filter() == null -> {
        Path source = path(fold.collection());
        if (source == null) {
          yield Outcomes.NONE;
        }
        List<Path> lifted = new ArrayList<>();
        for (Path path : outcomes(fold.body()).whenTrue()) {
          if (path.field() == null && path.place() == fold.slot()) {
            if (lifted.isEmpty()) {
              lifted.addAll(source.presence());
            }
            lifted.add(source.then(new Step.Each()).then(path.steps()));
          }
        }
        yield new Outcomes(List.copyOf(lifted), List.of());
      }
      default -> Outcomes.NONE;
    };
  }

  /**
   * A comparison that has a value demanded both operands, whatever the value, and one with a
   * literal tells the value or its bounds on each outcome.
   */
  private Outcomes comparison(Plan.Compare compare) {
    List<Path> whenTrue = new ArrayList<>();
    for (Plan.Expr operand : List.of(compare.left(), compare.right())) {
      Path path = path(operand);
      if (path != null) {
        whenTrue.addAll(path.presence());
      }
    }
    List<Path> whenFalse = new ArrayList<>(whenTrue);
    if (compare.operator().ordered()) {
      Order order = order(compare);
      if (order != null) {
        (order.holds() ? whenTrue : whenFalse)
            .add(order.path().then(new Step.AtLeast(order.least())));
        (order.holds() ? whenFalse : whenTrue)
            .add(order.path().then(new Step.AtMost(order.least().subtract(BigInteger.ONE))));
      }
      return new Outcomes(List.copyOf(whenTrue), List.copyOf(whenFalse));
    }
    Equality equality = equality(compare);
    if (equality != null) {
      Path path = equality.path();
      Plan.Const literal = equality.literal();
      boolean equal = compare.operator() == Ast.Operator.EQUAL;
      List<Path> same = equal ? whenTrue : whenFalse;
      same.add(path.then(new Step.Equal(literal)));
      BigInteger value = integer(literal);
      if (value != null) {
        same.add(path.then(new Step.AtLeast(value)));
        same.add(path.then(new Step.AtMost(value)));
      }
      (equal ? whenFalse : whenTrue).add(path.then(new Step.Unequal(literal)));
    }
    return new Outcomes(List.copyOf(whenTrue), List.copyOf(whenFalse));
  }

  /**
   * Returns the facts of {@code left}, then those of {@code right} that add something to them,
   * which hold together. A bound stays beside a tighter one after it, since that one can contradict
   * a fact recorded earlier.
   */
  private static List<Path> union(List<Path> left, List<Path> right) {
    List<Path> all = new ArrayList<>(left);
    Map<Path, Path> known = bySubject(left);
    for (Path path : right) {
      Path same = known.get(subject(path));
      if (same == null || path.tighter(same)) {
        all.add(path);
        known.put(subject(path), path);
      }
    }
    return List.copyOf(all);
  }

  /**
   * Returns the facts that either list gives: of the tightest bounds with one key the weaker one.
   */
  private static List<Path> common(List<Path> left, List<Path> right) {
    if (left.isEmpty() || right.isEmpty()) {
      return List.of();
    }
    Map<Path, Path> own = bySubject(left);
    Map<Path, Path> others = bySubject(right);
    List<Path> all = new ArrayList<>();
    for (Path path : left) {
      Path fact = own.remove(subject(path));
      Path other = others.get(subject(path));
      if (fact != null && other != null) {
        all.add(fact.tighter(other) ? other : fact);
      }
    }
    return List.copyOf(all);
  }

  /**
   * Returns the facts of a list by their subject: of the bounds with one key the last, tightest.
   */
  private static Map<Path, Path> bySubject(List<Path> facts) {
    Map<Path, Path> found = new HashMap<>();
    facts.forEach(fact -> found.put(subject(fact), fact));
    return found;
  }

  /** Returns what two facts share that say the same but for a bound: a key or the fact itself. */
  private static Path subject(Path fact) {
    return fact.bound() == null ? fact : fact.key();
  }
}
