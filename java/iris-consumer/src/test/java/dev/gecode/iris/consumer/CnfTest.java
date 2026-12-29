package dev.gecode.iris.consumer;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;

import dev.gecode.iris.Data;
import dev.gecode.iris.Schema;
import java.util.List;
import org.junit.jupiter.api.Test;

/** Reads the Specification's DIMACS CNF example through the public module. */
class CnfTest {
  private static final Example CNF = Example.load("formats--format-cnf");

  @Test
  void readsWrappedAndEmptyClauses() {
    Data data = CNF.spec().read(CNF.input(), "example.cnf");
    assertEquals(new Cnf(3, List.of(List.of(1L, -3L, 2L), List.of(), List.of(3L))), Cnf.of(data));
  }

  @Test
  void theSchemaNamesTheHeaderAndTheClauses() {
    Schema.RecordSchema schema = CNF.spec().read(CNF.input()).schema();
    assertEquals(
        List.of("vars", "n", "clauses"),
        schema.fields().stream().map(Schema.FieldSchema::name).toList());
    assertEquals(
        new Schema.ArraySchema(new Schema.ArraySchema(Schema.IntSchema.INSTANCE)),
        schema.field("clauses").orElseThrow());
  }

  @Test
  void skipsCommentsAndStopsAtTheStopLine() {
    String input = "c a comment\np cnf 2 2\nc between\n1\n-2 0 2\n0\n% the end\nnot a clause\n";
    assertEquals(
        new Cnf(2, List.of(List.of(1L, -2L), List.of(2L))),
        Cnf.of(CNF.spec().read(input.getBytes(UTF_8))));
  }
}
