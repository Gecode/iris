// Handles: fields, locals, parameters and indices.
import type { Handle, HandleDepth, HandleValue, Presence } from "../handle.js";
import { exprOf, Operable, type ExprOf, type ExprType, type Origin } from "./expr.js";

/**
 * A field of the result, with the host type that `data.get` reads it as:
 * value type `V`, depth `D` (the arrays its path crosses) and presence `P`.
 * It is also an expression of the field's values where it is in reach.
 */
export class Field<V extends HandleValue, D extends HandleDepth, P extends Presence>
  extends Operable<ExprOf<V>>
  implements Handle<V, D, P>
{
  /** The field names from the root record to the field. */
  readonly path: readonly string[];
  readonly valueType: V;
  readonly depth: D;
  readonly presence: P;
  /** @internal */
  readonly origin: Origin;

  /** @internal */
  constructor(path: readonly string[], origin: Origin, valueType: V, depth: D, presence: P) {
    super(exprOf(valueType), [{ op: "ref", origin }]);
    this.path = Object.freeze([...path]);
    this.origin = origin;
    this.valueType = valueType;
    this.depth = depth;
    this.presence = presence;
  }

  /**
   * The field that a handle written out names, such as one a generated view
   * exports. `data.get` reads it like a builder's own, and `required`
   * checks it against the schema; an expression cannot name it, which
   * `build()` reports as a provenance error.
   */
  static declared<V extends HandleValue, D extends HandleDepth, P extends Presence>(
    handle: Handle<V, D, P>,
  ): Field<V, D, P> {
    const path = [...handle.path];
    return new Field(
      path,
      { kind: "declared", path },
      handle.valueType,
      handle.depth,
      handle.presence,
    );
  }

  /** The same field, as possibly absent. */
  maybe(): Field<V, D, "maybe"> {
    return new Field(this.path, this.origin, this.valueType, this.depth, "maybe");
  }

  /**
   * The same field, with its value type left to the data. It reads a field
   * whose choice arms give it different value types.
   */
  override dynamic(): Field<"dyn", D, P> {
    return new Field(this.path, this.origin, "dyn", this.depth, this.presence);
  }

  /**
   * The same field, with its depth left to the data. It reads a field whose
   * choice arms give it different depths.
   */
  anyDepth(): Field<V, null, P> {
    return new Field(this.path, this.origin, this.valueType, null, this.presence);
  }
}

/** A `let` binding: a value used in expressions and absent from the result. */
export class Local<T extends ExprType> extends Operable<T> {}

/** A parameter declared with `param`. */
export class Param<T extends ExprType> extends Operable<T> {}

/** The index of a counted array, as `i` in `[n as i]`. */
export class Index extends Operable<"int"> {}
