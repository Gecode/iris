// The depth test over the forms of conformance/nesting.toml, which the smoke
// tests of every runtime make: each form reads at the documented maximum, on
// the runtime's own stack, and stops one level above it. Each fixture passes
// the module it loaded.
export function checkNesting(iris, table) {
  const forms = parseTable(table);
  const failures = [];
  for (const form of forms) {
    const check = (what, depth, expected) => {
      let result;
      try {
        result = resultOf(iris, form, depth);
      } catch (error) {
        result = String(error);
      }
      if (result !== expected) {
        failures.push(`${form.name}, ${what}: ${result} in place of ${expected}`);
      }
    };
    check("deepest", form.deepest, form.result ?? "reads");
    check("one level more", form.deepest + 1, "nesting");
    check("far above", 2_000, "nesting");
  }
  return { forms: forms.length, failures };
}

// What comes of `form` nested `depth` deep, in the terms of the table, or the
// reason of a resource stop.
function resultOf(iris, form, depth) {
  const { spec: text, input } = nested(form, depth);
  let spec;
  try {
    spec = iris.Spec.parse(text, "deep.iris");
    if (form.result === "reads all") {
      spec.readAll(input).toCanonicalJSON();
      return "reads all";
    }
    spec.read(input).toCanonicalJSON();
    return "reads";
  } catch (error) {
    if (error instanceof iris.ResourceStop) {
      return error.reason;
    }
    if (error instanceof iris.IrisError) {
      return error.code;
    }
    throw error;
  } finally {
    spec?.[Symbol.dispose]();
  }
}

// The reader spec and the input of `form` nested `depth` deep.
function nested(form, depth) {
  const part = (key, at) =>
    (form[key] ?? "")
      .replaceAll("$i", String(at))
      .replaceAll("$p", String(at - 1))
      .replaceAll("$n", String(depth));
  const repeated = (key) => Array.from({ length: depth }, (_, at) => part(key, at + 1)).join("");
  const spec =
    part("before", 0) +
    repeated("open") +
    part("inner", 0) +
    repeated("close") +
    part("after", 0) +
    repeated("again") +
    part("end", 0);
  return { spec, input: (form.header ?? "").repeat(depth) + (form.input ?? "") };
}

// The forms of the table, whose values are strings and integers that JSON
// writes in the same way.
function parseTable(table) {
  const forms = [];
  for (const line of table.split("\n")) {
    if (line === "[[form]]") {
      forms.push({});
    } else if (line !== "" && !line.startsWith("#")) {
      const equals = line.indexOf(" = ");
      forms.at(-1)[line.slice(0, equals)] = JSON.parse(line.slice(equals + 3));
    }
  }
  return forms;
}
