package dev.gecode.iris.driver;

import static java.nio.charset.StandardCharsets.UTF_8;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Params;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import java.io.IOException;
import java.io.OutputStream;
import java.io.PrintStream;
import java.io.Serial;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * Answers one request of the driver protocol in {@code conformance/README.md}, with the additions
 * of its draft 1.0 transport.
 *
 * <p>A request for another language version answers with the caller error {@code E-CALL-VERSION}
 * before any file is read. A request form that a later task of the Java reader implements, {@code
 * dzn}, a library or parameters, is refused as misuse with a diagnostic naming that task, and so is
 * a reader spec that uses a form the reader cannot prepare yet. A catalog in dzn is misuse for
 * good, since catalog data has no dzn form.
 *
 * <p>A driver that answers with a spec of its own, such as one that a builder builds, passes a
 * {@link SpecLoader} in place of the one that parses the request's spec file.
 */
public final class Driver {
  private static final int LANGUAGE_ERROR = 1;
  private static final int MISUSE = 2;
  private static final int HOST_FAILURE = 3;

  /** The task that implements libraries, parameters and dzn export. */
  private static final String LIBRARIES = "v1-043";

  private Driver() {}

  /**
   * Runs the request {@code args}, writing a document to {@code out} and diagnostics to {@code
   * err}.
   *
   * @return the exit status of the protocol
   */
  static int run(String[] args, OutputStream out, PrintStream err) {
    return run(args, out, err, path -> Spec.parse(readFile(path), path));
  }

  /**
   * Runs the request {@code args} with the spec that {@code loader} gives for the request's spec
   * path, writing a document to {@code out} and diagnostics to {@code err}. An {@link
   * IrisException} from the loader answers as a language error, an {@link
   * UnsupportedOperationException} as misuse, and an {@link IOException} as a stop.
   *
   * @param args the driver command and its arguments
   * @param out where the document goes
   * @param err where diagnostics go
   * @param loader gives the spec for the request's spec path
   * @return the exit status of the protocol
   */
  public static int run(String[] args, OutputStream out, PrintStream err, SpecLoader loader) {
    Response response;
    try {
      response = respond(Request.of(args), loader);
    } catch (Misuse e) {
      err.println("iris-driver: " + e.getMessage());
      return MISUSE;
    } catch (UnsupportedOperationException e) {
      err.println("iris-driver: unsupported: " + e.getMessage());
      return MISUSE;
    } catch (IOException e) {
      response = stop("io", e, err);
    } catch (IllegalStateException | OutOfMemoryError e) {
      response = stop("resource", e, err);
    } catch (RuntimeException e) {
      err.println("iris-driver: " + e);
      return HOST_FAILURE;
    }
    try {
      out.write(response.document().getBytes(UTF_8));
      out.flush();
      return response.status();
    } catch (IOException e) {
      err.println("iris-driver: " + e);
      return HOST_FAILURE;
    }
  }

  /** Returns the stop document of a resource stop or of a file that cannot be read. */
  private static Response stop(String kind, Throwable cause, PrintStream err) {
    err.println("iris-driver: " + cause);
    return new Response(Json.stop(kind, cause.toString()), HOST_FAILURE);
  }

  /** A document for standard output, with the exit status of the request. */
  private record Response(String document, int status) {}

  private static Response respond(Request request, SpecLoader loader) throws IOException {
    if (!request.version().equals(Spec.languageVersion())) {
      return new Response(unsupportedVersion(request.version()).toJson(), LANGUAGE_ERROR);
    }
    request.refuseLaterForms();
    try {
      Spec spec = loader.load(request.spec());
      return new Response(answer(request, spec), 0);
    } catch (IrisException e) {
      return new Response(e.error().toJson(), LANGUAGE_ERROR);
    }
  }

  private static String answer(Request request, Spec spec) throws IOException {
    if (request.operation() == Operation.PARSE) {
      return Json.PARSED;
    }
    String origin = request.input();
    byte[] input = readFile(origin);
    return switch (request.operation()) {
      case READ_ALL -> spec.readAll(input, origin).toJson();
      case CATALOG -> spec.catalog(input, origin).toJson();
      default -> {
        Selector selector = request.selector();
        yield (selector == null ? spec.read(input, origin) : spec.read(input, origin, selector))
            .toJson();
      }
    };
  }

  private static IrisError unsupportedVersion(String version) {
    return new IrisError(
        ErrorCode.E_CALL_VERSION,
        "unsupported language version " + version + "; this reader reads " + Spec.languageVersion(),
        null,
        null,
        null,
        null,
        List.of());
  }

  private static byte[] readFile(String path) throws IOException {
    return Files.readAllBytes(Path.of(path));
  }

  /** The operations of the protocol. */
  private enum Operation {
    PARSE,
    READ,
    READ_ALL,
    CATALOG,
    DZN
  }

  /** Thrown for arguments that are not a request of the protocol. */
  private static final class Misuse extends RuntimeException {
    @Serial private static final long serialVersionUID = 1L;

    Misuse(String message) {
      super(message);
    }
  }

  /**
   * A well-formed request.
   *
   * @param operation the operation
   * @param spec the path of the reader spec
   * @param input the path of the input, which is empty for a parse
   * @param version the requested language version
   * @param params the parameters
   * @param selector the selector, or null
   * @param libraries whether the request supplies libraries
   */
  private record Request(
      Operation operation,
      String spec,
      String input,
      String version,
      Params params,
      @Nullable Selector selector,
      boolean libraries) {
    private static final String USAGE =
        "usage: iris-driver parse|read|read_all|catalog|dzn SPEC [INPUT] [--params JSON]"
            + " [--version V] [--selector JSON] [--library FILE]... [--format json|dzn]";

    static Request of(String[] args) {
      if (args.length < 2) {
        throw new Misuse(USAGE);
      }
      Operation operation = operation(args[0]);
      int positionals = operation == Operation.PARSE ? 2 : 3;
      if (args.length < positionals) {
        throw new Misuse("missing input path");
      }
      for (String path : List.of(args).subList(1, positionals)) {
        if (path.startsWith("--")) {
          throw new Misuse("missing path before " + path);
        }
      }
      String version = Spec.languageVersion();
      Params params = Params.of();
      Selector selector = null;
      boolean libraries = false;
      Set<String> seen = new HashSet<>();
      for (int k = positionals; k < args.length; k += 2) {
        String option = args[k];
        if (k + 1 == args.length) {
          throw new Misuse("missing value for option: " + option);
        }
        if (!option.equals("--library") && !seen.add(option)) {
          throw new Misuse("repeated option: " + option);
        }
        String value = args[k + 1];
        switch (option) {
          case "--version" -> version = value;
          case "--params" -> params = params(operation, CommandLine.utf8(args, k + 1));
          case "--format" -> {
            if (operation != Operation.CATALOG || !(value.equals("json") || value.equals("dzn"))) {
              throw new Misuse("--format json|dzn is only valid for catalog");
            }
            if (value.equals("dzn")) {
              throw new Misuse("catalog data has no dzn form in Iris 1.0 (spec/1.0/data.md)");
            }
          }
          case "--selector" -> {
            if (operation != Operation.READ && operation != Operation.DZN) {
              throw new Misuse("--selector is only valid for read and dzn");
            }
            selector = selector(CommandLine.utf8(args, k + 1));
          }
          case "--library" -> libraries = true;
          default -> throw new Misuse("unknown option or extra argument: " + option);
        }
      }
      String input = operation == Operation.PARSE ? "" : args[2];
      return new Request(operation, args[1], input, version, params, selector, libraries);
    }

    private static Params params(Operation operation, String json) {
      try {
        Params params = Params.of(Json.params(json));
        if (operation == Operation.PARSE && !params.values().isEmpty()) {
          throw new Misuse("parse requires empty params");
        }
        return params;
      } catch (IllegalArgumentException e) {
        throw new Misuse(String.valueOf(e.getMessage()));
      }
    }

    private static Selector selector(String json) {
      try {
        return Json.selector(json);
      } catch (IllegalArgumentException e) {
        throw new Misuse(String.valueOf(e.getMessage()));
      }
    }

    private static Operation operation(String command) {
      return switch (command) {
        case "parse" -> Operation.PARSE;
        case "read" -> Operation.READ;
        case "read_all" -> Operation.READ_ALL;
        case "catalog" -> Operation.CATALOG;
        case "dzn" -> Operation.DZN;
        default -> throw new Misuse("unknown command: " + command);
      };
    }

    /** Refuses a request form that a later task of the Java reader implements. */
    void refuseLaterForms() {
      if (operation == Operation.DZN) {
        throw later("dzn export");
      }
      if (libraries) {
        throw later("libraries");
      }
      if (!params.values().isEmpty()) {
        throw later("parameters");
      }
    }

    private static UnsupportedOperationException later(String feature) {
      return new UnsupportedOperationException(
          "the Java reader does not implement " + feature + " yet (task " + LIBRARIES + ")");
    }
  }
}
