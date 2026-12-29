// Tests of the nesting maximum: every form of conformance/nesting.toml reads
// at its deepest and stops one deeper, on a small stack. The Rust tests read
// the same table, so that both readers have one maximum.

#include <iris/iris.hpp>

#ifdef _WIN32
#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <process.h>
#include <windows.h>
#elif __has_include(<pthread.h>)
#include <pthread.h>
#endif

#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <fstream>
#include <iostream>
#include <map>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace {

/// A form of nesting: the values of its table by their keys
using Form = std::map<std::string, std::string, std::less<>>;

/// Return the value of `key`, or `otherwise` if the form leaves it out
std::string_view value(const Form &form, std::string_view key,
                       std::string_view otherwise = "") {
  const auto it = form.find(key);
  return (it == form.end()) ? otherwise : std::string_view(it->second);
}

/// Return the TOML value `text`: an integer, or a string without its quotes
/// and escapes
std::string unquoted(std::string_view text) {
  if (!text.starts_with('"'))
    return std::string(text);
  if ((text.size() < 2) || !text.ends_with('"'))
    throw std::runtime_error("a string of the table is not closed");
  text = text.substr(1, text.size() - 2);
  std::string out;
  for (std::size_t at = 0; at < text.size(); at++) {
    if (text[at] != '\\') {
      out += text[at];
      continue;
    }
    at++;
    out += (text.at(at) == 'n') ? '\n' : text[at];
  }
  return out;
}

/// Read the forms of the table at `path`, whose comment describes the part
/// of TOML that it uses
std::vector<Form> read_forms(const char *path) {
  std::ifstream file(path);
  std::vector<Form> forms;
  std::string line;
  while (std::getline(file, line)) {
    if (line.ends_with('\r'))
      line.pop_back();
    if (line.empty() || line.starts_with('#'))
      continue;
    if (line == "[[form]]") {
      forms.emplace_back();
      continue;
    }
    const std::size_t equals = line.find(" = ");
    if ((equals == std::string::npos) || forms.empty())
      throw std::runtime_error("unexpected line in the table: " + line);
    forms.back()[line.substr(0, equals)] =
        unquoted(std::string_view(line).substr(equals + 3));
  }
  if (forms.empty())
    throw std::runtime_error(std::string("no forms in ") + path);
  return forms;
}

/// Append `text` to `out`, with the numbers `i`, `i - 1` and `n` for `$i`,
/// `$p` and `$n`
void append(std::string &out, std::string_view text, std::size_t i,
            std::size_t n) {
  for (std::size_t at = 0; at < text.size(); at++) {
    if (text[at] != '$') {
      out += text[at];
      continue;
    }
    at++;
    out += std::to_string((text.at(at) == 'i')   ? i
                          : (text.at(at) == 'p') ? i - 1
                                                 : n);
  }
}

/// Return the reader spec of `form` nested `n` deep
std::string spec_of(const Form &form, std::size_t n) {
  std::string spec;
  append(spec, value(form, "before"), 0, n);
  for (std::size_t i = 1; i <= n; i++)
    append(spec, value(form, "open"), i, n);
  append(spec, value(form, "inner"), 0, n);
  for (std::size_t i = 1; i <= n; i++)
    append(spec, value(form, "close"), i, n);
  append(spec, value(form, "after"), 0, n);
  for (std::size_t i = 1; i <= n; i++)
    append(spec, value(form, "again"), i, n);
  append(spec, value(form, "end"), 0, n);
  return spec;
}

/// Return the input of `form` nested `n` deep
std::string input_of(const Form &form, std::size_t n) {
  std::string input;
  for (std::size_t i = 0; i < n; i++)
    input += value(form, "header");
  return input + std::string(value(form, "input"));
}

/// Whether preparing `spec` stops for its nesting
bool stops(const std::string &spec) {
  try {
    [[maybe_unused]] const auto prepared = iris::Spec::try_parse(spec);
  } catch (const iris::ResourceStop &stop) {
    return std::string_view(stop.what()).contains("nests too deeply");
  }
  return false;
}

/// Read `form` at its deepest, and use and destroy what it reads. Return
/// what goes wrong, or an empty string.
std::string read_deepest(const Form &form, std::size_t deepest) {
  const std::string_view result = value(form, "result", "reads");
  const auto spec = iris::Spec::try_parse(spec_of(form, deepest));
  if (!spec) {
    const std::string_view code = iris::code_name(spec.error().code());
    return (code == result) ? ""
                            : "is rejected: " + std::string(code) + ' ' +
                                  std::string(spec.error().what());
  }
  if (result.starts_with("E-"))
    return "is not rejected";
  const std::string input = input_of(form, deepest);
  if (result == "reads all") {
    const iris::Instances instances = spec->read_all_text(input);
    return instances.canonical_json().empty() ? "has no JSON" : "";
  }
  const iris::Data data = spec->read_text(input);
  if (data.canonical_json().empty())
    return "has no JSON";
  // Most of the data has no dzn form, which must not take the stack either
  [[maybe_unused]] const auto dzn = data.try_dzn();
  // A read that fails unwinds from the innermost reader
  [[maybe_unused]] const auto longer = spec->try_read_text(input + " 1 z");
  if (!input.empty()) {
    [[maybe_unused]] const auto wrong =
        spec->try_read_text(input.substr(0, input.size() - 1) + "z");
  }
  return "";
}

/// Read a spec whose 20,000 named tests each use the one before, which nests
/// no expression, and return whether it reads
bool reads_a_chain_of_named_tests() {
  std::string spec = "k: int\nlet b0 = k == 1\n";
  for (std::size_t i = 1; i <= 20000; i++)
    spec += "let b" + std::to_string(i) + " = b" + std::to_string(i - 1) +
            " && b0\n";
  spec += "sections until eof {\n  required when b20000 a: \"a\" int\n}\n";
  return iris::Spec::parse(spec).try_read_text("2\n").has_value();
}

/// Check every one of `forms`, and return the number of failures
int check_forms(const std::vector<Form> &forms) {
  int failures = 0;
  for (const Form &form : forms) {
    const auto fail = [&](std::string_view what) {
      failures++;
      std::cerr << value(form, "name") << ": " << what << '\n';
    };
    try {
      const std::size_t deepest =
          std::stoul(std::string(value(form, "deepest")));
      if (const std::string wrong = read_deepest(form, deepest); !wrong.empty())
        fail(wrong);
      if (!stops(spec_of(form, deepest + 1)))
        fail("does not stop above the maximum");
      if (!stops(spec_of(form, 2000)))
        fail("does not stop far above the maximum");
    } catch (const std::exception &error) {
      fail(error.what());
    }
  }
  if (!reads_a_chain_of_named_tests()) {
    failures++;
    std::cerr << "a chain of named tests: is rejected\n";
  }
  return failures;
}

/// The forms to check on a thread, and the failures there
struct Work {
  const std::vector<Form> *forms = nullptr;
  int failures = 0;
};

#if defined(__has_feature)
#if __has_feature(address_sanitizer) || __has_feature(thread_sanitizer)
#define IRIS_TEST_SANITIZED
#endif
#endif
#if defined(__SANITIZE_ADDRESS__) || defined(__SANITIZE_THREAD__)
#define IRIS_TEST_SANITIZED
#endif

#if defined(_WIN32)
/// The stack that Windows gives every thread, the main thread included, or a
/// larger one for the frames of an unoptimized build
#ifdef NDEBUG
constexpr unsigned stack_bytes = 1U << 20U;
#else
constexpr unsigned stack_bytes = 8U << 20U;
#endif

/// Check `work` on a thread with a stack of `stack_bytes`, and return whether
/// it ran
bool run_on_a_small_stack(Work &work) {
  const std::uintptr_t thread = _beginthreadex(
      nullptr, stack_bytes,
      [](void *argument) -> unsigned {
        Work &given = *static_cast<Work *>(argument);
        given.failures = check_forms(*given.forms);
        return 0;
      },
      &work, STACK_SIZE_PARAM_IS_A_RESERVATION, nullptr);
  if (thread == 0)
    return false;
  const auto handle = reinterpret_cast<HANDLE>(thread);
  const bool finished = WaitForSingleObject(handle, INFINITE) == WAIT_OBJECT_0;
  CloseHandle(handle);
  return finished;
}
#elif !defined(IRIS_TEST_SANITIZED) && __has_include(<pthread.h>)
/// Check `work` on a thread with the 512 KiB stack of a secondary thread on
/// macOS, and return whether it ran
bool run_on_a_small_stack(Work &work) {
  pthread_attr_t attributes;
  pthread_attr_init(&attributes);
  pthread_attr_setstacksize(&attributes, std::size_t{512} * 1024);
  pthread_t thread{};
  const bool started = pthread_create(
                           &thread, &attributes,
                           [](void *argument) -> void * {
                             Work &given = *static_cast<Work *>(argument);
                             given.failures = check_forms(*given.forms);
                             return nullptr;
                           },
                           &work) == 0;
  pthread_attr_destroy(&attributes);
  return started && (pthread_join(thread, nullptr) == 0);
}
#else
/// Check `work` on this thread, since sanitizers make the frames larger
bool run_on_a_small_stack(Work &work) {
  work.failures = check_forms(*work.forms);
  return true;
}
#endif

} // namespace

int main(int argc, char **argv) {
  if (argc != 2) {
    std::cerr << "usage: iris-nesting-test TABLE\n";
    return EXIT_FAILURE;
  }
  try {
    const std::vector<Form> forms = read_forms(argv[1]);
    Work work{.forms = &forms};
    if (!run_on_a_small_stack(work)) {
      std::cerr << "no thread with a small stack\n";
      return EXIT_FAILURE;
    }
    if (work.failures > 0) {
      std::cerr << work.failures << " checks failed\n";
      return EXIT_FAILURE;
    }
    std::cout << forms.size() << " forms of nesting passed\n";
  } catch (const std::exception &error) {
    std::cerr << "unexpected exception: " << error.what() << '\n';
    return EXIT_FAILURE;
  }
  return EXIT_SUCCESS;
}
