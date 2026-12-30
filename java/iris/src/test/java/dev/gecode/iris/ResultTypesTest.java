package dev.gecode.iris;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import org.junit.jupiter.api.Test;

/** The types that checks leave in a result, where the conformance cases do not show them. */
class ResultTypesTest {
  private static final String ROWS =
      """
      rows: [2] {
        sections until "." {
          optional x: "X" int
          optional y: "Y" int
        }
      }
      """;

  /** Checks the JSON of the type that the field {@code name} of a result has. */
  private static void assertType(String expected, String name, String spec) {
    Schema.FieldSchema found =
        Spec.parse(spec).schema().fields().stream()
            .filter(field -> field.name().equals(name))
            .findFirst()
            .orElseThrow();
    assertEquals(expected, found.schema().toJson(), spec);
  }

  @Test
  void aFieldThatTheKnownArmLacksKeepsItsType() {
    String spec =
        """
        v: choice {
          "a" => a {}
          otherwise => b { f: { z: int } }
        }
        x = v.f
        y = v.f.z
        check v is a "no"
        """;
    assertType("{\"optional\":{\"record\":[[\"z\",\"int\"]]}}", "x", spec);
    assertType("{\"optional\":\"int\"}", "y", spec);
  }

  @Test
  void aCopyOfAParameterKeepsItsType() {
    String spec = "param k: int = 3\nx = k\nlet l = k\ny = l\ncheck k > 2 \"m\"\n";
    assertType("\"int\"", "x", spec);
    assertType("\"int\"", "y", spec);
  }

  @Test
  void anElementOfAnOptionalArrayIsPresentOnceItIsSelected() {
    String spec = "sections until eof { optional xs: \"X\" [] int }\nx = xs[0]\n";
    assertType("{\"optional\":{\"array\":\"int\"}}", "xs", spec);
    assertType("\"int\"", "x", spec);
    IrisException absent = assertThrows(IrisException.class, () -> Spec.parse(spec).read(""));
    assertEquals(ErrorCode.E_EVAL_ABSENT, absent.code());
  }

  @Test
  void aCopyOfAnElementHasTheFactsOfThatElement() {
    String spec =
        ROWS
            + """
            first = rows[0]
            xs = rows.x
            x = xs[0]
            check present(first.x) "need x"
            again = first
            """;
    String element = "{\"record\":[[\"x\",%s],[\"y\",{\"optional\":\"int\"}]]}";
    String any = element.formatted("{\"optional\":\"int\"}");
    assertType("{\"array\":" + any + "}", "rows", spec);
    assertType(element.formatted("\"int\""), "first", spec);
    assertType(element.formatted("\"int\""), "again", spec);
    assertType("{\"array\":{\"optional\":\"int\"}}", "xs", spec);
    // An element of the copy xs is no name for the element of rows.
    assertType("{\"optional\":\"int\"}", "x", spec);
  }

  @Test
  void aFactAboutEveryElementReachesProjections() {
    String spec = ROWS + "xs = rows.x\nlast = rows.x[1]\ncheck all(r in rows: r.x > 0) \"m\"\n";
    assertType("{\"array\":\"int\"}", "xs", spec);
    assertType("\"int\"", "last", spec);
  }

  @Test
  void theFactsOfAnInnerRecordNarrowWhatItDelivers() {
    String spec =
        """
        v: {
          w: {
            sections until "." { optional x: "X" int, optional y: "Y" int }
            check present(x) "need x"
            copy = y
          }
          check present(w.y) "need y"
        }
        x = v.w.x
        y = v.w.y
        copy = v.w.copy
        """;
    assertType("\"int\"", "x", spec);
    assertType("\"int\"", "y", spec);
    // The facts of w end with it, and those of v say nothing about the field copy.
    assertType("{\"optional\":\"int\"}", "copy", spec);
  }
}
