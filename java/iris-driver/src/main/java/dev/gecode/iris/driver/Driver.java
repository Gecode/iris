package dev.gecode.iris.driver;

import static java.nio.charset.StandardCharsets.UTF_8;

import dev.gecode.iris.Data;
import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Library;
import dev.gecode.iris.Params;
import dev.gecode.iris.ReadOptions;
import dev.gecode.iris.ResourceStopException;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import java.io.IOException;
import java.io.OutputStream;
import java.io.PrintStream;
import java.io.Serial;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.function.Consumer;
import org.jspecify.annotations.Nullable;

/**
 * Answers one request of the driver protocol in {@code conformance/README.md}, with the additions
 * of its draft 1.0 transport.
 *
 * <p>A request for another language version answers with the caller error {@code E-CALL-VERSION}
 * before any file is read. The library files are read and parsed in the order of the command line,
 * before the reader spec is parsed. A catalog in dzn is misuse, since catalog data has no dzn form.
 *
 * <p>A driver that answers with a spec of its own, such as one that a builder builds, passes a
 * {@link SpecLoader} in place of the one that parses the request's spec file.
 */
public final class Driver {
  private static final int LANGUAGE_ERROR = 1;
  private static final int MISUSE = 2;
  private static final int HOST_FAILURE = 3;

  /** The most work of an operation, which no case of the conformance suite comes near. */
  private static final long MAX_WORK = 10_000_000;

  private Driver() {}

  /**
   * Runs the request {@code args}, writing a document to {@code out} and diagnostics to {@code
   * err}.
   *
   * @return the exit status of the protocol
   */
  static int run(String[] args, OutputStream out, PrintStream err) {
    return run(args, out, err, Driver::load);
  }

  /**
   * Runs the request {@code args} like {@link #run(String[], OutputStream, PrintStream)}, where the
   * arguments do not come from the command line, so that no locale has changed them.
   */
  static int runExact(String[] args, OutputStream out, PrintStream err) {
    return run(args, out, err, Driver::load, _ -> {}, (exact, index) -> exact[index]);
  }

  private static Spec load(String path, List<Library> libraries) throws IOException {
    return Spec.parse(readFile(path), path, libraries);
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
    return run(args, out, err, loader, _ -> {});
  }

  /**
   * Runs the request {@code args} as {@link #run(String[], OutputStream, PrintStream, SpecLoader)}
   * does, and gives {@code errors} the exception behind a language error before its document is
   * written. The document leaves out the call site of a built spec, which the exception has.
   *
   * @param args the driver command and its arguments
   * @param out where the document goes
   * @param err where diagnostics go
   * @param loader gives the spec for the request's spec path
   * @param errors receives the exception that the request answers with
   * @return the exit status of the protocol
   */
  public static int run(
      String[] args,
      OutputStream out,
      PrintStream err,
      SpecLoader loader,
      Consumer<IrisException> errors) {
    return run(args, out, err, loader, errors, CommandLine::utf8);
  }

  private static int run(
      String[] args,
      OutputStream out,
      PrintStream err,
      SpecLoader loader,
      Consumer<IrisException> errors,
      Text text) {
    Response response;
    try {
      response = respond(Request.of(args, text), loader, errors);
    } catch (Misuse e) {
      err.println("iris-driver: " + e.getMessage());
      return MISUSE;
    } catch (UnsupportedOperationException e) {
      err.println("iris-driver: unsupported: " + e.getMessage());
      return MISUSE;
    } catch (IOException e) {
      response = stop("io", e.toString(), err);
    } catch (ResourceStopException e) {
      response = stop("resource", String.valueOf(e.getMessage()), err);
    } catch (OutOfMemoryError e) {
      response = stop("resource", e.toString(), err);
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

  /** Gives the argument at an index as the caller spelled it. */
  @FunctionalInterface
  private interface Text {
    String of(String[] args, int index);
  }

  /** Returns the stop document of a resource stop or of a file that cannot be read. */
  private static Response stop(String kind, String message, PrintStream err) {
    err.println("iris-driver: " + message);
    return new Response(Json.stop(kind, message), HOST_FAILURE);
  }

  /** A document for standard output, with the exit status of the request. */
  private record Response(String document, int status) {}

  private static Response respond(
      Request request, SpecLoader loader, Consumer<IrisException> errors) throws IOException {
    if (!request.version().equals(Spec.languageVersion())) {
      return new Response(unsupportedVersion(request.version()).toJson(), LANGUAGE_ERROR);
    }
    try {
      List<Library> libraries = new ArrayList<>();
      for (String path : request.libraries()) {
        libraries.add(Library.parse(readFile(path), path));
      }
      Spec spec = loader.load(request.spec(), List.copyOf(libraries));
      return new Response(answer(request, spec), 0);
    } catch (IrisException e) {
      errors.accept(e);
      return new Response(e.error().toJson(), LANGUAGE_ERROR);
    }
  }

  private static String answer(Request request, Spec spec) throws IOException {
    if (request.operation() == Operation.PARSE) {
      return Json.PARSED;
    }
    String origin = request.input();
    byte[] input = readFile(origin);
    ReadOptions options = ReadOptions.of().withParams(request.params()).withMaxWork(MAX_WORK);
    return switch (request.operation()) {
      case READ_ALL -> spec.readAll(input, origin, options).toJson();
      case CATALOG -> spec.catalog(input, origin, options).toJson();
      case DZN -> read(spec, input, origin, request.selector(), options).toDzn();
      default -> read(spec, input, origin, request.selector(), options).toJson();
    };
  }

  private static Data read(
      Spec spec, byte[] input, String origin, @Nullable Selector selector, ReadOptions options) {
    return selector == null
        ? spec.read(input, origin, options)
        : spec.read(input, origin, selector, options);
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
   * @param libraries the paths of the library declarations, in order
   */
  private record Request(
      Operation operation,
      String spec,
      String input,
      String version,
      Params params,
      @Nullable Selector selector,
      List<String> libraries) {
    private static final String USAGE =
        "usage: iris-driver parse|read|read_all|catalog|dzn SPEC [INPUT] [--params JSON]"
            + " [--version V] [--selector JSON] [--library FILE]... [--format json|dzn]";

    static Request of(String[] args, Text text) {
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
      List<String> libraries = new ArrayList<>();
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
          case "--params" -> params = params(operation, text.of(args, k + 1));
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
            selector = selector(text.of(args, k + 1));
          }
          case "--library" -> libraries.add(value);
          default -> throw new Misuse("unknown option or extra argument: " + option);
        }
      }
      String input = operation == Operation.PARSE ? "" : args[2];
      return new Request(
          operation, args[1], input, version, params, selector, List.copyOf(libraries));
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
  }
}
