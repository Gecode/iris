package dev.gecode.iris.build;

import dev.gecode.iris.build.BuildException.Kind;
import dev.gecode.iris.build.State.Definition;
import dev.gecode.iris.build.State.Meaning;
import dev.gecode.iris.build.Token.Level;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** An open block: where its statements go, and the names that its expressions can use. */
final class Block {
  /** What a block takes. */
  enum Takes {
    /** The top level: settings and statements. */
    SPEC,
    STATEMENTS,
    /** The arms of {@code sections}. */
    ARMS,
    /** The branches of {@code choice}. */
    BRANCHES
  }

  /**
   * The record that the fields of a block belong to.
   *
   * @param path the path of the record from the root that its paths start at
   * @param result whether that root is the result, and not a record that {@code _} or a type reads
   */
  record Place(List<String> path, boolean result) {
    static final Place ROOT = new Place(List.of(), true);

    /** A record of a type or of a discarded reader, whose paths start at the record. */
    static final Place DETACHED = new Place(List.of(), false);

    /** The record that the field of {@code handle} opens here. */
    Place field(Handle handle) {
      return new Place(handle.path(), result);
    }
  }

  private final State state;
  private final @Nullable Block parent;
  private final Takes takes;
  private final Place place;

  /** The tag of the choice arm that this block is, if it is one. */
  private final @Nullable String tag;

  /** Whether the fields of this block are also names of its parent, as those of an arm are. */
  private final boolean transparent;

  private final Map<String, Definition> names = new HashMap<>();

  private Block(
      State state,
      @Nullable Block parent,
      Takes takes,
      Place place,
      @Nullable String tag,
      boolean transparent) {
    this.state = state;
    this.parent = parent;
    this.takes = takes;
    this.place = place;
    this.tag = tag;
    this.transparent = transparent;
  }

  static Block root(State state) {
    return new Block(state, null, Takes.SPEC, Place.ROOT, null, false);
  }

  /** The block of a record at {@code opened}. */
  Block record(Place opened) {
    return new Block(state, this, Takes.STATEMENTS, opened, null, false);
  }

  /** The branches of a choice that reads into {@code opened}. */
  Block branches(Place opened) {
    return new Block(state, this, Takes.BRANCHES, opened, null, false);
  }

  /** The arm {@code tag} of this choice. */
  Block arm(String armTag) {
    return new Block(state, this, Takes.STATEMENTS, place, armTag, false);
  }

  /** A block of more fields of this record, visible after it. */
  Block more(Takes what) {
    return new Block(state, this, what, place, null, true);
  }

  /** A block of this record whose names end with it: an instance, or the element of an array. */
  Block inner() {
    return new Block(state, this, Takes.STATEMENTS, place, null, false);
  }

  State state() {
    return state;
  }

  Takes takes() {
    return takes;
  }

  Place place() {
    return place;
  }

  // Tokens

  void statement(StackTraceElement site) {
    state.tokens.add(new Token.Statement(site));
  }

  void text(String text) {
    state.tokens.add(new Token.Text(text));
  }

  void open() {
    state.tokens.add(new Token.Open());
  }

  void close() {
    state.tokens.add(new Token.Close());
  }

  void inString(boolean inside) {
    state.tokens.add(new Token.InString(inside));
  }

  /** Writes an expression, naming its handles from here. */
  void expression(List<Op> ops, Level level, StackTraceElement site) {
    state.tokens.add(new Token.Expression(resolve(ops, site), level));
  }

  /** The place in the text that is written now, for {@link #insert insert}. */
  int mark() {
    return state.tokens.size();
  }

  /** Writes {@code text} and an expression at {@code mark}, naming its handles from here. */
  void insert(int mark, String text, List<Op> ops, Level level, StackTraceElement site) {
    state.tokens.addAll(
        mark,
        List.of(
            new Token.Text(text),
            new Token.Expression(resolve(ops, site), level),
            new Token.Text(" ")));
  }

  // Definitions

  /** Defines {@code name} here, visible from now on. */
  @CanIgnoreReturnValue
  Definition define(
      @Nullable String name,
      Meaning meaning,
      StackTraceElement site,
      @Nullable List<String> field) {
    Definition definition = new Definition(name, meaning, this, site, field);
    if (name == null) {
      return definition;
    }
    state.names.add(name);
    names.put(name, definition);
    if (meaning == Meaning.FIELD) {
      for (Block at = this; at.transparent && at.parent != null; at = at.parent) {
        at.parent.names.put(name, definition);
      }
    }
    return definition;
  }

  /** The name that a statement of this block gives the field of {@code handle}. */
  String fieldName(Handle handle, StackTraceElement site) {
    List<String> path = handle.path();
    String name = path.getLast();
    if (!path.subList(0, path.size() - 1).equals(place.path())) {
      String here = place.path().isEmpty() ? name : String.join(".", place.path()) + "." + name;
      throw state.fail(
          Kind.REFERENCE,
          "'"
              + handle.text()
              + "' is no field of the open block, where '"
              + name
              + "' is '"
              + here
              + "'",
          site);
    }
    return name;
  }

  /** Defines the field of {@code handle}, which a statement at {@code site} reads or computes. */
  void field(Handle handle, StackTraceElement site) {
    define(handle.path().getLast(), Meaning.FIELD, site, null);
    if (place.result()) {
      List<String> arms = new ArrayList<>();
      for (Block at = this; at != null; at = at.parent) {
        if (at.tag != null) {
          arms.addFirst(at.tag);
        }
      }
      state.defined.add(new State.Defined(handle, List.copyOf(arms), site));
    }
  }

  // References

  private @Nullable Definition lookup(String name) {
    for (Block at = this; at != null; at = at.parent) {
      Definition found = at.names.get(name);
      if (found != null) {
        return found;
      }
    }
    return null;
  }

  private boolean within(Block outer) {
    for (Block at = this; at != null; at = at.parent) {
      if (at == outer) {
        return true;
      }
    }
    return false;
  }

  /** {@code ops} with the names that they have here. */
  private List<Op> resolve(List<Op> ops, StackTraceElement site) {
    List<Op> resolved = new ArrayList<>(ops.size());
    for (int k = 0; k < ops.size(); k++) {
      resolved.add(
          switch (ops.get(k)) {
            case Op.Ref(List<String> path) -> new Op.Name(reference(path, site));
            case Op.Local(Definition definition) -> local(definition, site);
            case Op.Parameter(String name) -> parameter(name, site);
            case Op.Select(List<String> path) ->
                new Op.Member(selection(Terms.field(ops.subList(0, k)), path, site));
            case Op other -> other;
          });
    }
    return List.copyOf(resolved);
  }

  /**
   * The text of the field at {@code path}: its path from the nearest enclosing record that has it.
   * A field that no block has yet is written from the nearest record above it, and the language
   * decides whether it can stand there, as an arm can in the condition of an earlier arm.
   */
  private String reference(List<String> path, StackTraceElement site) {
    List<String> nearest = null;
    for (Block at = this; at != null; at = at.parent) {
      List<String> record = at.place.path();
      if (path.size() <= record.size() || !path.subList(0, record.size()).equals(record)) {
        continue;
      }
      List<String> rest = path.subList(record.size(), path.size());
      if (nearest == null) {
        nearest = rest;
      }
      Definition definition = at.names.get(rest.getFirst());
      if (definition != null
          && definition.meaning == Meaning.FIELD
          && definition.block.place.equals(at.place)) {
        return visible(rest, definition, site);
      }
    }
    if (nearest == null) {
      throw state.fail(
          Kind.REFERENCE, "'" + String.join(".", path) + "' is a record around this block", site);
    }
    return visible(nearest, null, site);
  }

  /** The text of {@code path}, whose first name must mean {@code expected} here. */
  private String visible(List<String> path, @Nullable Definition expected, StackTraceElement site) {
    String first = path.getFirst();
    Definition found = lookup(first);
    boolean same =
        found == expected
            || (found != null
                && expected != null
                && found.meaning == Meaning.FIELD
                && found.block.place.equals(expected.block.place));
    if (found != null && !same) {
      throw shadowed(first, found, site);
    }
    return String.join(".", path);
  }

  private BuildException shadowed(String name, Definition found, StackTraceElement site) {
    return state.fail(
        Kind.REFERENCE,
        "'" + name + "' here names the definition at the other call site",
        site,
        found.site);
  }

  private Op parameter(String name, StackTraceElement site) {
    Definition found = lookup(name);
    if (found != null && found.meaning != Meaning.PARAMETER) {
      throw shadowed(name, found, site);
    }
    return new Op.Name(name);
  }

  private Op local(Definition definition, StackTraceElement site) {
    String name = named(definition, site);
    return name == null ? new Op.Local(definition) : new Op.Name(name);
  }

  /** The name of a local, an index or a type, if it has one, which must be in reach here. */
  @CanIgnoreReturnValue
  @Nullable String named(Definition definition, StackTraceElement site) {
    if (definition.block.state != state) {
      throw state.fail(
          Kind.PROVENANCE,
          "'" + shown(definition) + "' belongs to another builder",
          site,
          definition.site);
    }
    if (!within(definition.block)) {
      throw state.fail(
          Kind.REFERENCE,
          "'" + shown(definition) + "' is out of reach here; it is defined at the other call site",
          site,
          definition.site);
    }
    String name = definition.name;
    Definition found = name == null ? null : lookup(name);
    if (name != null && found != null && found != definition) {
      throw shadowed(name, found, site);
    }
    return name;
  }

  private static String shown(Definition definition) {
    return definition.name == null ? "the index" : definition.name;
  }

  /** The path to the field at {@code path} from the record that is the field at {@code base}. */
  private String selection(@Nullable List<String> base, List<String> path, StackTraceElement site) {
    if (base == null) {
      return String.join(".", path);
    }
    if (path.size() <= base.size() || !path.subList(0, base.size()).equals(base)) {
      throw state.fail(
          Kind.REFERENCE,
          "'" + String.join(".", path) + "' is not below '" + String.join(".", base) + "'",
          site);
    }
    return String.join(".", path.subList(base.size(), path.size()));
  }
}
