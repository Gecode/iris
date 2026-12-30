package examples;

import dev.gecode.iris.CatalogEntry;
import dev.gecode.iris.Data;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

public final class Instances {
  public static void main(String[] args) throws IOException {
    String specPath = "formats/binpack/binpack.iris";
    Spec spec = Spec.parse(Files.readAllBytes(Path.of(specPath)), specPath);
    Path input = Path.of("formats/binpack/cases/catalog/input.txt");

    for (CatalogEntry entry : spec.catalog(input)) {
      IrisError rejection = entry.rejection();
      System.out.println(
          entry.index()
              + " "
              + entry.key()
              + " "
              + (rejection == null ? "ok" : rejection.message()));
    }

    Path uniform = Path.of("formats/binpack/cases/uniform-by-name/input.txt");
    Data byKey = spec.read(uniform, Selector.key("u8_01"));
    Data byIndex = spec.read(uniform, Selector.index(0));
    for (Data data : List.of(byKey, byIndex)) {
      System.out.println(data.root().getString("name") + " " + data.root().getLong("n"));
    }
    for (Data data : spec.readAll(uniform)) {
      System.out.println(data.root().get("sizes"));
    }
  }
}
