package examples;

import static java.nio.charset.StandardCharsets.UTF_8;

import dev.gecode.iris.CatalogEntry;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.Builder;
import dev.gecode.iris.build.Iris;
import dev.gecode.iris.driver.Driver;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import java.util.Optional;
import java.util.regex.MatchResult;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;

/**
 * A conformance driver that answers each request with the spec of a format's builder, in place of
 * the format's {@code .iris} file. Its arguments are the builder's language, the format's directory
 * name, and then the driver protocol's arguments.
 *
 * <p>The builder prints a layout of its own, so a spec span of its answer selects other bytes than
 * in the format's file, which the case records. The driver therefore also answers with the case's
 * own spec, and takes the spans of that answer when the two agree everywhere else and each pair of
 * spans selects the same text. Otherwise it keeps the builder's answer, says why, and leaves the
 * runner to report the difference.
 *
 * <p>Every error that the reader spec locates must have a call site in the builder's file, and
 * every other error none.
 */
final class FormatBuilderDriver {
  private static final int MISUSE = 2;
  private static final int HOST_FAILURE = 3;

  /** A spec span of an answer. A brace or a quote in its origin is inside a string. */
  private static final Pattern SPEC_SPAN =
      Pattern.compile("\"spec_span\":(\\{(?:[^{}\"]|\"(?:[^\"\\\\]|\\\\.)*\")*\\})");

  private static final Pattern START = Pattern.compile("\"start\":([0-9]+)");
  private static final Pattern END = Pattern.compile("\"end\":([0-9]+)");

  private FormatBuilderDriver() {}

  public static void main(String[] args) throws IOException {
    if (args.length < 4) {
      System.err.println("usage: FormatBuilderDriver LANGUAGE FORMAT OPERATION SPEC ARGUMENTS...");
      System.exit(MISUSE);
    }
    FormatBuilder builder = FormatBuilder.of(args[0], args[1]);
    System.exit(run(builder, Arrays.copyOfRange(args, 2, args.length), System.out, System.err));
  }

  /** Answers {@code request} with the spec that {@code format} builds, and returns the status. */
  static int run(FormatBuilder format, String[] request, OutputStream out, PrintStream err)
      throws IOException {
    Path caseSpec = Path.of(request[1]);
    // A case's spec.iris links to its format's spec, and a case of another format would read with
    // the wrong builder.
    Path file = caseSpec.toRealPath().getFileName();
    if (file == null || !file.toString().equals(format.format() + ".iris")) {
      err.println("the " + format.format() + " builder does not answer for " + request[1]);
      return MISUSE;
    }

    Builder builder = Iris.builder(format.body());
    List<IrisException> errors = new ArrayList<>();
    List<Spec> specs = new ArrayList<>();
    var built = new ByteArrayOutputStream();
    int status =
        Driver.run(
            request,
            built,
            err,
            (_, libraries) -> {
              Spec spec = builder.build(libraries);
              specs.add(spec);
              return spec;
            },
            errors::add);
    if (status == 0 && request[0].equals("catalog")) {
      errors.addAll(rejections(specs.getFirst(), Path.of(request[2])));
    }
    for (IrisException error : errors) {
      Optional<String> stray = strayCallSite(error, format.file());
      if (stray.isPresent()) {
        err.println(stray.get());
        return HOST_FAILURE;
      }
    }

    String answer = built.toString(UTF_8);
    if (SPEC_SPAN.matcher(answer).find()) {
      var reference = new ByteArrayOutputStream();
      Driver.run(
          request,
          reference,
          err,
          (path, libraries) -> Spec.parse(Files.readAllBytes(caseSpec), path, libraries));
      Translation translation =
          translate(
              answer,
              builder.source().getBytes(UTF_8),
              reference.toString(UTF_8),
              Files.readAllBytes(caseSpec));
      if (translation.mismatch() != null) {
        err.println(translation.mismatch());
      }
      answer = translation.answer();
    }
    out.write(answer.getBytes(UTF_8));
    out.flush();
    return status;
  }

  /**
   * Returns the exception of each instance that the catalog of {@code input} rejects. The error in
   * a catalog has no call site, but reading its instance throws an exception that has one.
   */
  private static List<IrisException> rejections(Spec spec, Path input) {
    List<IrisException> rejections = new ArrayList<>();
    for (CatalogEntry entry : spec.catalog(input)) {
      IrisError rejection = entry.rejection();
      if (rejection == null) {
        continue;
      }
      try {
        var _ = spec.read(input, Selector.index(entry.index()));
        throw new IllegalStateException("instance " + entry.index() + " is rejected but reads");
      } catch (IrisException e) {
        if (!e.error().equals(rejection)) {
          throw new IllegalStateException("instance " + entry.index() + " fails otherwise", e);
        }
        rejections.add(e);
      }
    }
    return rejections;
  }

  /**
   * Returns what is wrong with the call site of {@code e}, if anything: an error that the reader
   * spec locates needs one in {@code file}, and any other error must not have one.
   */
  static Optional<String> strayCallSite(IrisException e, String file) {
    String site = e.callSite().map(StackTraceElement::getFileName).orElse(null);
    String expected = e.error().specSpan() == null ? null : file;
    return Objects.equals(site, expected)
        ? Optional.empty()
        : Optional.of(
            e.code().text() + " has the call site " + e.callSite() + ", not in " + expected);
  }

  /**
   * An answer whose spec spans are those of another.
   *
   * @param answer the answer, unchanged when the spans do not correspond
   * @param mismatch why they do not correspond, or null
   */
  record Translation(String answer, @Nullable String mismatch) {}

  /**
   * Replaces each spec span of {@code answer}, which selects bytes of {@code source}, by the span
   * at the same place in {@code reference}, which selects bytes of {@code referenceSource}.
   */
  static Translation translate(
      String answer, byte[] source, String reference, byte[] referenceSource) {
    if (!SPEC_SPAN
        .matcher(answer)
        .replaceAll("")
        .equals(SPEC_SPAN.matcher(reference).replaceAll(""))) {
      return new Translation(answer, "the answers differ outside their spec spans");
    }
    List<String> spans = spans(answer);
    List<String> referenceSpans = spans(reference);
    if (spans.size() != referenceSpans.size()) {
      return new Translation(answer, "the answers have different numbers of spec spans");
    }
    for (int k = 0; k < spans.size(); k++) {
      String text = selected(source, spans.get(k));
      String referenceText = selected(referenceSource, referenceSpans.get(k));
      if (!text.equals(referenceText)) {
        return new Translation(
            answer,
            "spec span %d selects '%s' in the built spec but '%s' in the reader spec"
                .formatted(k, text, referenceText));
      }
    }
    var next = referenceSpans.iterator();
    String translated =
        SPEC_SPAN
            .matcher(answer)
            .replaceAll(_ -> Matcher.quoteReplacement("\"spec_span\":" + next.next()));
    return new Translation(translated, null);
  }

  private static List<String> spans(String answer) {
    return SPEC_SPAN.matcher(answer).results().map(match -> match.group(1)).toList();
  }

  /** Returns the text of {@code source} that {@code span} selects. */
  private static String selected(byte[] source, String span) {
    int start = offset(START, span);
    int end = offset(END, span);
    if (end > source.length) {
      throw new IllegalArgumentException("the span " + span + " ends after its reader spec");
    }
    return new String(source, start, end - start, UTF_8);
  }

  private static int offset(Pattern member, String span) {
    MatchResult match =
        member
            .matcher(span)
            .results()
            .findFirst()
            .orElseThrow(() -> new IllegalArgumentException("no offsets in the span " + span));
    return Integer.parseInt(match.group(1));
  }
}
