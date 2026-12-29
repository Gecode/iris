package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.internal.syntax.Ast;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * What a passed check guarantees: that values are present, which arm a variant has, and that
 * scalars equal or differ from a literal.
 *
 * <p>A guaranteed value of the record that the check stands in is required in the result, as is the
 * field of a {@code required when} section whose condition the facts decide true, and a variant
 * there keeps only its known arm. Expressions keep the declared types, so {@code flatten} still
 * removes the declared layer and each use of an optional value still demands it, but the fields of
 * a variant with a known arm are those of that arm.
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

    /** Every element of an array. */
    record Each() implements Step {}

    /** The variant has the arm with a tag. */
    record Tag(String tag) implements Step {}

    /** The scalar equals a literal. */
    record Equal(Plan.Const literal) implements Step {}

    /** The scalar differs from a literal. */
    record Unequal(Plan.Const literal) implements Step {}
  }

  /** The last step of the key of facts that tell something about one value. */
  enum Known implements Step {
    /** Which arm it has: the key of every {@link Step.Tag}. */
    TAG,

    /** Which literal it equals: the key of every {@link Step.Equal}. */
    VALUE
  }

  /**
   * A path from a field or slot through fields and whole arrays. As a fact, its value is present;
   * if it ends in {@link Step.Tag}, {@link Step.Equal} or {@link Step.Unequal}, that is known about
   * its value as well.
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
            case Step.Member member -> false;
            case Step.Each each -> false;
            case Known known -> false;
          };
    }

    /**
     * Returns what facts are looked up by. The facts that give one value a tag have one key, and so
     * have those that make it equal to a literal, since the first of them decides every test of the
     * value. Another fact is its own key.
     */
    Path key() {
      Step known =
          steps.isEmpty()
              ? null
              : switch (steps.getLast()) {
                case Step.Tag tag -> Known.TAG;
                case Step.Equal equal -> Known.VALUE;
                default -> null;
              };
      if (known == null) {
        return this;
      }
      return new Path(place, field, steps.subList(0, steps.size() - 1)).then(known);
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

  private final Map<Path, Alias> aliases = new HashMap<>();

  /** The optional computed fields and local values that every accepted instance has. */
  private final Set<Path> certain = new HashSet<>();

  /** Whether the statements being prepared belong to an instance. */
  private boolean inInstance;

  /** Whether the expression being prepared belongs to a check. */
  private boolean inCheck;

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
    }
  }

  private static boolean optional(Plan.Expr value) {
    return Plan.type(value) instanceof Shape shape && shape.optional();
  }

  /** Applies a passed check of {@code condition} to the record and scope that it stands in. */
  void check(Plan.Expr condition, Scope scope) {
    List<Path> guaranteed = outcomes(condition).whenTrue();
    for (Path path : guaranteed) {
      if (path.field() != null && path.place() == scope.depth()) {
        scope.record().require(path.field(), path.steps());
      }
    }
    decide(guaranteed, scope);
    List<Path> values = guaranteed.stream().filter(Path::tellsValue).toList();
    if (inInstance) {
      scope.accept(values);
    } else {
      scope.assume(values);
    }
  }

  /** Assumes in {@code scope} what {@code condition} tells about values if it is {@code value}. */
  void suppose(Plan.Expr condition, boolean value, Scope scope) {
    Outcomes outcomes = outcomes(condition);
    List<Path> known = value ? outcomes.whenTrue() : outcomes.whenFalse();
    scope.assume(known.stream().filter(Path::tellsValue).toList());
  }

  /** Returns the tag that the variant {@code expression} is known to have in {@code scope}. */
  @Nullable String knownTag(Plan.Expr expression, Scope scope) {
    Path path = path(expression);
    return path == null ? null : tag(path, scope, inCheck);
  }

  /**
   * Returns whether {@code expression} has a value in every instance that the checks before it
   * accept, by its type and the arms that they leave.
   */
  boolean certain(Plan.Expr expression, Scope scope) {
    if (!optional(expression)) {
      return true;
    }
    if (!(expression instanceof Plan.Load load)) {
      return false;
    }
    boolean present = certain.contains(name(load.root()));
    for (int k = 0; k < load.selectors().size(); k++) {
      if (!(load.selectors().get(k) instanceof Plan.Member(String name, Shape base, Shape at))) {
        present = false;
        continue;
      }
      if (present || !base.optional()) {
        var variant =
            new Plan.Load(load.root(), load.selectors().subList(0, k), base, load.region());
        Shape known = Shape.present(base);
        Path path = path(variant);
        String tag = path == null ? null : tag(path, scope, true);
        if (tag != null && known.content() instanceof Shape.VariantShape arms) {
          known = Shape.known(known, arms.arm(tag));
        }
        Shape selected = known.select(name);
        present = selected != null && !selected.optional();
      }
    }
    return present;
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
   * {@code earlier} ones, if its condition holds wherever the facts of {@code scope} do.
   */
  void decideFrom(int earlier, Scope scope) {
    Requirements requirements = scope.record().requirements;
    if (requirements.size() > earlier) {
      var decider = new Decision.Decider(keys -> scope.fact(keys, true));
      requirements.from(earlier).forEach(requirement -> requirement.decide(decider, scope));
    }
  }

  /**
   * Requires each field that {@link #require} noted for the record of {@code scope} whose condition
   * holds wherever the facts of {@code scope} and {@code guaranteed} do. A condition was decided by
   * the facts of the scope when they were established, so only those with a new key are tried.
   */
  private static void decide(List<Path> guaranteed, Scope scope) {
    Requirements requirements = scope.record().requirements;
    if (requirements.size() == 0) {
      return;
    }
    var added = new FactList();
    guaranteed.forEach(added::add);
    var decider =
        new Decision.Decider(keys -> {
          Path fact = scope.fact(keys, true);
          return fact == null ? added.first(keys) : fact;
        });
    for (Path fact : guaranteed) {
      Path key = fact.key();
      List<Requirement> decided = requirements.decidedBy(key);
      if (!decided.isEmpty() && scope.fact(List.of(key), true) == null) {
        decided.forEach(requirement -> requirement.decide(decider, scope));
      }
    }
  }

  /** The {@code required when} sections of a record. */
  static final class Requirements {
    private final List<Requirement> all = new ArrayList<>();

    /** Those that a fact with a key can decide, in the order of their sections. */
    private final Map<Path, List<Requirement>> byKey = new HashMap<>();

    private void add(String field, Decision condition) {
      var requirement = new Requirement(field, condition);
      all.add(requirement);
      for (Path key : Decision.keys(condition)) {
        byKey.computeIfAbsent(key, fact -> new ArrayList<>()).add(requirement);
      }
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

    void decide(Decision.Decider decider, Scope scope) {
      if (!met && Boolean.TRUE.equals(decider.decide(condition))) {
        met = true;
        scope.record().require(field, List.of());
      }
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
                equality.path(), equality.literal(), compare.operator() == Ast.Operator.EQUAL);
      }
      default -> Decision.UNKNOWN;
    };
  }

  /** A scalar at a path compared with a literal for equality. */
  private record Equality(Path path, Plan.Const literal) {}

  /** Returns the equality that {@code compare} tests, or null. A float keeps no known value. */
  private @Nullable Equality equality(Plan.Compare compare) {
    Plan.Expr left = compare.left();
    Plan.Expr right = compare.right();
    if (compare.type() == Type.Scalar.FLOAT
        || left instanceof Plan.Const == right instanceof Plan.Const) {
      return null;
    }
    Path path = path(left instanceof Plan.Const ? right : left);
    Plan.Expr literal = left instanceof Plan.Const ? left : right;
    return path == null ? null : new Equality(path, (Plan.Const) literal);
  }

  private static Path name(Plan.Root root) {
    return switch (root) {
      case Plan.FieldRoot field -> new Path(field.depth(), field.name(), List.of());
      case Plan.SlotRoot slot -> new Path(slot.slot(), null, List.of());
    };
  }

  /**
   * Returns the path that {@code expression} names, following local values and computed fields, or
   * null if it names none: an element or a field projected through an array has no such path.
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
      if (!(selector instanceof Plan.Member(String name, Shape base, Shape selected))
          || !(type instanceof Shape shape)
          || !(shape.content() instanceof Shape.RecordShape
              || shape.content() instanceof Shape.VariantShape)) {
        return null;
      }
      path = path.then(new Step.Member(name));
      type = selected;
    }
    return path;
  }

  private Outcomes outcomes(Plan.Expr expression) {
    return switch (expression) {
      case Plan.Present present -> {
        Path path = path(present.target());
        yield path == null ? Outcomes.NONE : new Outcomes(List.of(path), List.of());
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
        yield path == null
            ? Outcomes.NONE
            : new Outcomes(List.of(path, path.then(new Step.Tag(test.tag()))), List.of(path));
      }
      case Plan.Fold fold when fold.kind() == Plan.FoldKind.ALL && fold.filter() == null -> {
        Path source = path(fold.collection());
        if (source == null) {
          yield Outcomes.NONE;
        }
        List<Path> lifted = new ArrayList<>();
        for (Path path : outcomes(fold.body()).whenTrue()) {
          if (path.field() == null && path.place() == fold.slot()) {
            lifted.add(source.then(new Step.Each()).then(path.steps()));
          }
        }
        yield new Outcomes(List.copyOf(lifted), List.of());
      }
      default -> Outcomes.NONE;
    };
  }

  /** A comparison that has a value demanded both operands, whatever the value. */
  private Outcomes comparison(Plan.Compare compare) {
    List<Path> whenTrue = new ArrayList<>();
    for (Plan.Expr operand : List.of(compare.left(), compare.right())) {
      Path path = path(operand);
      if (path != null) {
        whenTrue.add(path);
      }
    }
    List<Path> whenFalse = new ArrayList<>(whenTrue);
    Equality equality = compare.operator().ordered() ? null : equality(compare);
    if (equality != null) {
      boolean equal = compare.operator() == Ast.Operator.EQUAL;
      Path same = equality.path().then(new Step.Equal(equality.literal()));
      Path other = equality.path().then(new Step.Unequal(equality.literal()));
      whenTrue.add(equal ? same : other);
      whenFalse.add(equal ? other : same);
    }
    return new Outcomes(List.copyOf(whenTrue), List.copyOf(whenFalse));
  }

  /** Returns the paths of {@code left} and those of {@code right} that it lacks. */
  private static List<Path> union(List<Path> left, List<Path> right) {
    Collection<Path> known = forLookup(left);
    List<Path> added = right.stream().filter(path -> !known.contains(path)).toList();
    if (added.isEmpty()) {
      return left;
    }
    List<Path> all = new ArrayList<>(left.size() + added.size());
    all.addAll(left);
    all.addAll(added);
    return List.copyOf(all);
  }

  /** Returns the paths of {@code left} that {@code right} has too. */
  private static List<Path> common(List<Path> left, List<Path> right) {
    Collection<Path> known = forLookup(right);
    return left.stream().filter(known::contains).toList();
  }

  /** Returns {@code paths} as a collection that finds one of many paths without a scan. */
  private static Collection<Path> forLookup(List<Path> paths) {
    return paths.size() > 8 ? new HashSet<>(paths) : paths;
  }
}
