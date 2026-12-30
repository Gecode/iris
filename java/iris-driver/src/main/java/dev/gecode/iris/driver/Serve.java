package dev.gecode.iris.driver;

import static java.nio.charset.StandardCharsets.UTF_8;

import java.io.BufferedReader;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.io.PrintStream;

/**
 * Answers many driver requests in one JVM, for {@code iris-conformance differential --server}. The
 * start of a JVM costs far more than most requests.
 *
 * <p>Each line of standard input is a JSON array with the arguments of one request, as {@link Main}
 * takes them. The answer is one line of JSON: the {@code status} that {@code Main} would exit with
 * and the text it would write to {@code stdout} and {@code stderr}. This is no part of the driver
 * protocol, which {@code Main} alone implements.
 */
public final class Serve {
  private Serve() {}

  /**
   * Answers requests until the end of standard input.
   *
   * @param args none
   * @throws IOException if standard input or output fails
   */
  public static void main(String[] args) throws IOException {
    serve(System.in, System.out);
  }

  static void serve(InputStream requests, OutputStream answers) throws IOException {
    var lines = new BufferedReader(new InputStreamReader(requests, UTF_8));
    String line = lines.readLine();
    while (line != null) {
      var out = new ByteArrayOutputStream();
      var err = new ByteArrayOutputStream();
      int status =
          Driver.runExact(
              Json.strings(line).toArray(String[]::new), out, new PrintStream(err, true, UTF_8));
      String answer = Json.answer(status, out.toString(UTF_8), err.toString(UTF_8));
      answers.write(answer.getBytes(UTF_8));
      answers.flush();
      line = lines.readLine();
    }
  }
}
