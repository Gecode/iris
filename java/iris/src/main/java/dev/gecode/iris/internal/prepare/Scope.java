package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.internal.syntax.Ast;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.BiFunction;
import org.jspecify.annotations.Nullable;

/**
 * The names visible at a point of a reader spec: those of one scope, which extend those of the
 * enclosing scopes.
 *
 * <p>A block's scope owns its record, whose fields it declares. A bare line block's scope, an
 * iteration index's scope and an expression binder's scope keep the depth of the scope around them
 * and declare fields, if any, in that scope's record. A named reader's body sees the names of its
 * definition's scope that were bound before the definition, through a view with a limit.
 */
final class Scope {
  /** What a name is bound to. */
  sealed interface Binding permits Field, Slot, TypeName {}

  /**
   * A field of the record at a depth.
   *
   * @param depth the depth of the record
   * @param shape the field's shape
   * @param arm the section arm that binds it, or null
   */
  record Field(int depth, Shape shape, Preparer.@Nullable BoundArm arm) implements Binding {}

  /**
   * A local value, iteration index or expression binder.
   *
   * @param slot its slot
   * @param type its type
   */
  record Slot(int slot, Type type) implements Binding {}

  /**
   * A named reader.
   *
   * @param reader its definition
   * @param view the names its definition sees
   */
  record TypeName(Ast.Reader reader, Scope view) implements Binding {}

  /** A binding with the order in which its scope bound it. */
  private record Entry(Binding binding, int order) {}

  /** The fields of a record, in order. */
  static final class Fields {
    private final List<String> names = new ArrayList<>();
    private final List<Shape> shapes = new ArrayList<>();

    /** The shapes that the readers of the fields deliver, before the facts narrow them. */
    private final List<Shape> delivered = new ArrayList<>();

    /** The fields of {@code required when} sections, each with its condition. */
    final Facts.Requirements requirements = new Facts.Requirements();

    final int starts;

    Fields(int starts) {
      this.starts = starts;
    }

    /** Returns the shape of the record in expressions, which keeps every value as declared. */
    Shape.RecordShape shape() {
      return new Shape.RecordShape(names, shapes, starts);
    }

    /**
     * Returns the shape of the record in a result, once all of its statements are prepared.
     *
     * @param settle returns the shape in a result of the field with a name, given the one that its
     *     reader delivers
     */
    Shape.RecordShape delivered(BiFunction<String, Shape, Shape> settle) {
      List<Shape> settled = new ArrayList<>(delivered.size());
      for (int k = 0; k < delivered.size(); k++) {
        settled.add(settle.apply(names.get(k), delivered.get(k)));
      }
      return new Shape.RecordShape(names, settled, starts);
    }
  }

  private final @Nullable Scope parent;
  private final int depth;
  private final Fields record;

  /** The scope whose names hold the fields of {@link #record}: this scope, or an enclosing one. */
  private final Scope owner;

  private final Map<String, Entry> names;

  /** The number of this scope's bindings that a view sees, or -1 for all of them. */
  private final int limit;

  /** The fields of the prefix, which the scope of an instance cannot declare again. */
  private final Set<String> inherited;

  /** What is known so far about values wherever reading continues. */
  private final FactList always;

  /**
   * The same with what the checks of an instance establish, in one order. The rest of a rejected
   * instance is still read and computed, so only its other checks and its result can rely on it.
   */
  private final FactList accepted;

  /** The numbers of facts of a scope: those that always hold and the accepted ones. */
  record Assumed(int always, int accepted) {}

  private Scope(
      @Nullable Scope parent,
      int depth,
      Fields record,
      @Nullable Scope owner,
      Map<String, Entry> names,
      int limit,
      Set<String> inherited,
      @Nullable Scope known) {
    this.parent = parent;
    this.depth = depth;
    this.record = record;
    this.owner = owner == null ? this : owner;
    this.names = names;
    this.limit = limit;
    this.inherited = inherited;
    this.always = known == null ? new FactList() : new FactList(known.always);
    this.accepted = known == null ? new FactList() : new FactList(known.accepted);
  }

  /** Returns the scope of a block at {@code depth} inside {@code parent}, owning {@code record}. */
  static Scope block(@Nullable Scope parent, int depth, Fields record) {
    return new Scope(parent, depth, record, null, new HashMap<>(), -1, Set.of(), null);
  }

  /**
   * Returns the scope of an instance inside this one, the scope of the prefix: it adds fields to
   * the same record, but their names are its own.
   */
  Scope instance() {
    Set<String> fields = Set.copyOf(record.names);
    return new Scope(this, depth, record, null, new HashMap<>(), -1, fields, null);
  }

  /**
   * Returns a scope inside this one with the same depth, which declares fields in this scope's
   * record: for a bare line block, an iteration index or an expression binder.
   */
  Scope inner() {
    return new Scope(this, depth, record, owner, new HashMap<>(), -1, Set.of(), null);
  }

  /** Returns a view of the names bound in this scope so far: a named reader's definition's. */
  Scope view() {
    return new Scope(parent, depth, record, owner, names, names.size(), Set.of(), this);
  }

  /** Returns this view with its blocks nested in {@code use}'s depth and record. */
  Scope at(Scope use) {
    return new Scope(parent, use.depth, use.record, use.owner, names, limit, Set.of(), this);
  }

  int depth() {
    return depth;
  }

  Fields record() {
    return record;
  }

  /** Returns the binding of {@code name}, or null. */
  @Nullable Binding lookup(String name) {
    for (Scope scope = this; scope != null; scope = scope.parent) {
      Entry entry = scope.names.get(name);
      if (entry != null && (scope.limit < 0 || entry.order() < scope.limit)) {
        return entry.binding();
      }
    }
    return null;
  }

  /** Returns whether {@code name} is bound in this scope or in the scope of its record. */
  boolean declares(String name) {
    return names.containsKey(name)
        || owner.names.containsKey(name)
        || owner.inherited.contains(name);
  }

  /**
   * Binds field {@code name} in the record's scope and adds it to the record.
   *
   * @param shape its shape in expressions
   * @param delivered the shape that its reader delivers
   * @param arm the section arm that binds it, or null
   */
  void addField(String name, Shape shape, Shape delivered, Preparer.@Nullable BoundArm arm) {
    owner.names.put(name, new Entry(new Field(depth, shape, arm), owner.names.size()));
    record.names.add(name);
    record.shapes.add(shape);
    record.delivered.add(delivered);
  }

  /**
   * Adds {@code fact} to the facts of this scope that {@link #fact} and {@link #bound} find with
   * {@code accept}.
   */
  void add(Facts.Path fact, boolean accept) {
    facts(accept).add(fact);
  }

  /**
   * Adds the facts of {@code inner}, a scope inside this one whose statements have all been
   * prepared and belong to this one's record.
   */
  void keepFacts(Scope inner) {
    always.addAll(inner.always);
    accepted.addAll(inner.accepted);
  }

  private FactList facts(boolean accept) {
    return accept ? accepted : always;
  }

  /** {@return the numbers of facts that this scope has} */
  Assumed assumed() {
    return new Assumed(always.size(), accepted.size());
  }

  /** Forgets every fact of this scope but the first {@code kept}. */
  void forget(Assumed kept) {
    always.truncate(kept.always());
    accepted.truncate(kept.accepted());
  }

  /**
   * Returns the first fact with one of {@code keys} that holds here, or null. Those of an enclosing
   * scope come first.
   *
   * @param accept whether to include the facts that hold unless a check has rejected the instance
   */
  Facts.@Nullable Path fact(List<Facts.Path> keys, boolean accept) {
    Facts.Path found = null;
    for (Scope scope = this; scope != null; scope = scope.parent) {
      Facts.Path here = scope.facts(accept).first(keys);
      found = here == null ? found : here;
    }
    return found;
  }

  /**
   * Returns the tightest bound with {@code key} that holds here, or null.
   *
   * @param accept whether to include the facts that hold unless a check has rejected the instance
   */
  Facts.@Nullable Path bound(Facts.Path key, boolean accept) {
    Facts.Path tightest = null;
    for (Scope scope = this; scope != null; scope = scope.parent) {
      tightest = Facts.Path.tightest(tightest, scope.facts(accept).bound(key));
    }
    return tightest;
  }

  /**
   * Returns the names of the fields of the value at {@code path} that a fact here can speak of, as
   * {@link FactList#fields} does.
   *
   * @param accept whether to include the facts that hold unless a check has rejected the instance
   */
  Set<String> fields(Facts.Path path, boolean accept) {
    Set<String> found = new LinkedHashSet<>();
    for (Scope scope = this; scope != null; scope = scope.parent) {
      found.addAll(scope.facts(accept).fields(path));
    }
    return found;
  }

  /** Binds {@code name} in this scope only. */
  void bind(String name, Binding binding) {
    names.put(name, new Entry(binding, names.size()));
  }
}
