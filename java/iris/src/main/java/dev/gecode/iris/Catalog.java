package dev.gecode.iris;

import java.util.Iterator;
import java.util.List;

/**
 * The index, key and first failed check of every instance of a file, in the order of the file, as
 * {@link Spec#catalog(byte[])} lists them. It holds no other data of the instances.
 */
public final class Catalog implements Iterable<CatalogEntry> {
  private final List<CatalogEntry> entries;

  Catalog(List<CatalogEntry> entries) {
    this.entries = List.copyOf(entries);
  }

  /** {@return the number of instances} */
  public int size() {
    return entries.size();
  }

  /**
   * Returns the entry of an instance.
   *
   * @param index its zero-based index
   * @return the entry
   * @throws IndexOutOfBoundsException if there is none at that index
   */
  public CatalogEntry get(int index) {
    return entries.get(index);
  }

  /** {@return the entries as an unmodifiable list} */
  public List<CatalogEntry> asList() {
    return entries;
  }

  @Override
  public Iterator<CatalogEntry> iterator() {
    return entries.iterator();
  }

  /** {@return the canonical catalog document, on one line with its final newline} */
  public String toJson() {
    StringBuilder out = new StringBuilder("{\"iris\":\"1.0\",\"catalog\":[");
    String separator = "";
    for (CatalogEntry entry : entries) {
      out.append(separator).append("{\"index\":").append(entry.index());
      separator = ",";
      switch (entry.key()) {
        case null -> {
          // An absent key has no member.
        }
        case InstanceKey.IntKey(long value) ->
            out.append(",\"key\":{\"type\":\"int\",\"value\":").append(value).append('}');
        case InstanceKey.StringKey(String value) -> {
          out.append(",\"key\":{\"type\":\"string\",\"value\":");
          Json.string(out, value);
          out.append('}');
        }
      }
      out.append(",\"rejection\":");
      IrisError rejection = entry.rejection();
      if (rejection == null) {
        out.append("null");
      } else {
        rejection.writeJson(out);
      }
      out.append('}');
    }
    return out.append("]}\n").toString();
  }
}
