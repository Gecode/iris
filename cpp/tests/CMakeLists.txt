find_package(Threads REQUIRED)
add_executable(iris-spec-test spec_test.cpp)
target_link_libraries(iris-spec-test PRIVATE iris::iris)
set_target_properties(iris-spec-test PROPERTIES CXX_EXTENSIONS OFF)
iris_set_warnings(iris-spec-test)
add_test(NAME spec-api COMMAND iris-spec-test)

# The time and work of reader specs that declare thousands of arms, branches,
# labels and names.
add_executable(iris-scaling-test scaling_test.cpp)
target_link_libraries(iris-scaling-test PRIVATE iris::iris)
set_target_properties(iris-scaling-test PROPERTIES CXX_EXTENSIONS OFF)
iris_set_warnings(iris-scaling-test)
add_test(NAME scaling COMMAND iris-scaling-test)

# Every form of nesting at the documented maximum, on a thread with a small
# stack. The table of forms is one that the Rust tests read too, which a copy
# of cpp/ without the repository around it does not hold.
set(iris_nesting_table "${PROJECT_SOURCE_DIR}/../conformance/nesting.toml")
if(EXISTS "${iris_nesting_table}")
  add_executable(iris-nesting-test nesting_test.cpp)
  target_link_libraries(iris-nesting-test PRIVATE iris::iris Threads::Threads)
  set_target_properties(iris-nesting-test PROPERTIES CXX_EXTENSIONS OFF)
  iris_set_warnings(iris-nesting-test)
  add_test(NAME nesting COMMAND iris-nesting-test "${iris_nesting_table}")
endif()

add_test(NAME driver-version
  COMMAND "${CMAKE_COMMAND}"
    "-DDRIVER=$<TARGET_FILE:iris-driver>"
    "-DWORK=${CMAKE_CURRENT_BINARY_DIR}/driver-version"
    -P "${CMAKE_CURRENT_SOURCE_DIR}/driver-version.cmake")

# With IRIS_MINIZINC naming a MiniZinc 2.11 executable, dzn-minizinc loads
# the driver's dzn of draft cases into small models.
set(IRIS_MINIZINC "$ENV{IRIS_MINIZINC}" CACHE FILEPATH
  "A MiniZinc 2.11 executable that loads exported dzn, or empty")
if(IRIS_MINIZINC)
  add_test(NAME dzn-minizinc
    COMMAND "${CMAKE_COMMAND}"
      "-DDRIVER=$<TARGET_FILE:iris-driver>"
      "-DMINIZINC=${IRIS_MINIZINC}"
      "-DREPOSITORY=${PROJECT_SOURCE_DIR}/.."
      "-DWORK=${CMAKE_CURRENT_BINARY_DIR}/dzn-minizinc"
      -P "${CMAKE_CURRENT_SOURCE_DIR}/dzn-minizinc.cmake")
endif()

# The data test renders on a thread of its own.
add_executable(iris-data-test data_test.cpp)
target_link_libraries(iris-data-test PRIVATE iris::iris Threads::Threads)
target_compile_definitions(iris-data-test PRIVATE
  "IRIS_REPOSITORY=\"${PROJECT_SOURCE_DIR}/..\"")
set_target_properties(iris-data-test PROPERTIES CXX_EXTENSIONS OFF)
iris_set_warnings(iris-data-test)
add_test(NAME data-api COMMAND iris-data-test)

# ErrorCode against the registry of the Specification, which a copy of
# cpp/ without the repository around it does not hold
set(iris_error_registry "${PROJECT_SOURCE_DIR}/../spec/1.0/errors.md")
if(EXISTS "${iris_error_registry}")
  add_executable(iris-error-codes-test error_codes_test.cpp)
  target_link_libraries(iris-error-codes-test PRIVATE iris::iris)
  set_target_properties(iris-error-codes-test PROPERTIES CXX_EXTENSIONS OFF)
  iris_set_warnings(iris-error-codes-test)
  # A switch that misses a code of ErrorCode is an error, also with MSVC,
  # whose warning C4062 is off by default.
  if(MSVC)
    target_compile_options(iris-error-codes-test PRIVATE /we4062)
  elseif(CMAKE_CXX_COMPILER_ID MATCHES "GNU|Clang")
    target_compile_options(iris-error-codes-test PRIVATE -Werror=switch)
  endif()
  add_test(NAME error-codes
    COMMAND iris-error-codes-test "${iris_error_registry}")
endif()

add_executable(iris-narrow-test narrow_test.cpp)
target_link_libraries(iris-narrow-test PRIVATE iris::iris)
set_target_properties(iris-narrow-test PROPERTIES CXX_EXTENSIONS OFF)
iris_set_warnings(iris-narrow-test)
add_test(NAME narrow COMMAND iris-narrow-test)

# The front end at inputs that no read reaches through the public API: the
# lexer's tokens and the parser's nesting limit. A shared library hides its
# functions, so there the test turns into the proof that the library hides
# its internals: linking the test must fail on the missing function, as GNU
# ld, lld, ld64 and link.exe report it.
add_executable(iris-front-end-test front_end_test.cpp)
target_include_directories(iris-front-end-test PRIVATE "${PROJECT_SOURCE_DIR}/src")
target_link_libraries(iris-front-end-test PRIVATE iris::iris)
set_target_properties(iris-front-end-test PROPERTIES CXX_EXTENSIONS OFF)
iris_set_warnings(iris-front-end-test)
if(iris_shared)
  set_target_properties(iris-front-end-test PROPERTIES EXCLUDE_FROM_ALL ON)
  set(hidden_function_errors
    "undefined reference to[^\n]*tokenize"
    "undefined symbol: [^\n]*tokenize"
    "tokenize[^\n]*\", referenced from"
    "unresolved external symbol[^\n]*tokenize")
  add_test(NAME internal-symbols-hidden
    COMMAND "${CMAKE_COMMAND}" --build "${PROJECT_BINARY_DIR}"
      --target iris-front-end-test --config $<CONFIG>)
  set_tests_properties(internal-symbols-hidden PROPERTIES
    PASS_REGULAR_EXPRESSION "${hidden_function_errors}"
    RESOURCE_LOCK iris-build-tree)
else()
  add_test(NAME front-end COMMAND iris-front-end-test)
endif()

# The excerpt and quoting policy, at offsets that no read reports, through
# the library's internal header, which a shared library hides.
if(NOT iris_shared)
  add_executable(iris-excerpt-test excerpt_test.cpp)
  target_include_directories(iris-excerpt-test PRIVATE "${PROJECT_SOURCE_DIR}/src")
  target_link_libraries(iris-excerpt-test PRIVATE iris::iris)
  set_target_properties(iris-excerpt-test PROPERTIES CXX_EXTENSIONS OFF)
  iris_set_warnings(iris-excerpt-test)
  add_test(NAME excerpt COMMAND iris-excerpt-test)
endif()

# The type information of the exceptions the library throws must be
# exported, or catch would not match them outside a shared library on some
# platforms. Only ELF lists it reliably: Apple's arm64 ABI hides it by
# design and compares names, and Windows matches names as well.
if(iris_shared AND CMAKE_SYSTEM_NAME STREQUAL "Linux" AND CMAKE_NM)
  add_test(NAME exception-types-exported
    COMMAND "${CMAKE_COMMAND}" "-DNM=${CMAKE_NM}" "-DLIBRARY=$<TARGET_FILE:iris>"
      -P "${CMAKE_CURRENT_SOURCE_DIR}/exported-types.cmake")
endif()

# The allocation test replaces the global operator new, so it links the
# library alone. A Windows DLL takes operator new from its own copy of the
# runtime's static part, so the replacement would not see the library's
# allocations there, and the test would prove nothing.
if(NOT (WIN32 AND iris_shared))
  add_executable(iris-memory-test memory_test.cpp)
  target_link_libraries(iris-memory-test PRIVATE iris::iris Threads::Threads)
  set_target_properties(iris-memory-test PROPERTIES CXX_EXTENSIONS OFF)
  iris_set_warnings(iris-memory-test)
  add_test(NAME memory COMMAND iris-memory-test)
  set_tests_properties(memory PROPERTIES TIMEOUT 120)
endif()

# Each public header compiles alone, and no public header names Gecode.
get_target_property(iris_headers iris HEADER_SET)
set(iris_header_sources)
foreach(header IN LISTS iris_headers)
  cmake_path(GET header FILENAME name)
  set(source "${CMAKE_CURRENT_BINARY_DIR}/headers/${name}.cpp")
  file(CONFIGURE OUTPUT "${source}" CONTENT "#include <iris/${name}>\n")
  list(APPEND iris_header_sources "${source}")
endforeach()
add_library(iris-headers OBJECT EXCLUDE_FROM_ALL ${iris_header_sources})
target_link_libraries(iris-headers PRIVATE iris::iris)
set_target_properties(iris-headers PROPERTIES CXX_EXTENSIONS OFF)
iris_set_warnings(iris-headers)
add_test(NAME headers-compile-alone
  COMMAND "${CMAKE_COMMAND}" --build "${PROJECT_BINARY_DIR}" --target iris-headers
    --config $<CONFIG>)
set_tests_properties(headers-compile-alone PROPERTIES RESOURCE_LOCK iris-build-tree)
add_test(NAME headers-name-no-gecode
  COMMAND "${CMAKE_COMMAND}" "-DHEADERS=${iris_headers}"
    -P "${CMAKE_CURRENT_SOURCE_DIR}/no-gecode.cmake")

# The spec builder: the text of its productions, its checks and their call
# sites, typed reads through its handles, and the types it gives, which the
# types test checks at compile time.
add_executable(iris-build-test build_test.cpp)
target_link_libraries(iris-build-test PRIVATE iris::iris)
set_target_properties(iris-build-test PROPERTIES CXX_EXTENSIONS OFF)
iris_set_warnings(iris-build-test)
add_test(NAME build-api COMMAND iris-build-test)
add_executable(iris-build-call-sites-test build_call_sites_test.cpp)
target_link_libraries(iris-build-call-sites-test PRIVATE iris::iris)
set_target_properties(iris-build-call-sites-test PROPERTIES CXX_EXTENSIONS OFF)
iris_set_warnings(iris-build-call-sites-test)
add_test(NAME build-call-sites COMMAND iris-build-call-sites-test)
add_executable(iris-build-types-test build_types_test.cpp)
target_link_libraries(iris-build-types-test PRIVATE iris::iris)
set_target_properties(iris-build-types-test PROPERTIES CXX_EXTENSIONS OFF)
iris_set_warnings(iris-build-types-test)
add_test(NAME build-types COMMAND iris-build-types-test)
# What building retains, which replaces the global operator new like the
# allocation test above and is left out for the same reason.
if(NOT (WIN32 AND iris_shared))
  add_executable(iris-build-memory-test build_memory_test.cpp)
  target_link_libraries(iris-build-memory-test PRIVATE iris::iris)
  set_target_properties(iris-build-memory-test PROPERTIES CXX_EXTENSIONS OFF)
  iris_set_warnings(iris-build-memory-test)
  add_test(NAME build-memory COMMAND iris-build-memory-test)
  set_tests_properties(build-memory PROPERTIES TIMEOUT 120)
endif()

# Programs the builder and the handles reject at compile time. Each file
# compiles as it is, and fails with IRIS_EXPECT_FAILURE defined, with a
# diagnostic that matches its pattern: either test builds one object target
# in this build tree. In a UTF-8 locale GCC quotes names with multibyte
# quotes, so a pattern matches a quote with `.*`, never with a single `.`.
set(iris_compile_failures
  "operator_wrong_type|invalid operands|no match for .*operator|C267[0-9]"
  "no_numeric_promotion|invalid operands|no match for .*operator|C267[0-9]"
  "check_not_bool|no matching|no viable|cannot convert|could not convert|C2664|C2672"
  "range_mixed_types|no matching|narrow|invalid initialization|C2397|C2440|C2664"
  "get_wrong_type|conversion|cannot convert|C2440"
  "get_wrong_depth|conversion|cannot convert|C2440"
  "maybe_where_required|conversion|cannot convert|C2440"
  "local_as_handle|no matching|C2672|C2039"
  "param_wrong_type|no matching.*set|C2672|C2664"
  "pattern_too_few|pattern_placeholders_do_not_match_its_arguments"
  "pattern_too_many|pattern_placeholders_do_not_match_its_arguments"
  "pattern_literal_placeholder|pattern_placeholders_do_not_match_its_arguments"
  "pattern_unpaired_brace|pattern_has_an_unpaired_brace"
  "narrow_to_float|no matching|C2672"
  "narrow_to_bool|no matching|C2672"
  "narrow_from_float|no matching|C2672"
  "narrow_maybe_column|no matching|C2672"
  "error_details_positional|no viable conversion|could not convert|cannot convert|no matching|C2440|C2664")
foreach(entry IN LISTS iris_compile_failures)
  string(FIND "${entry}" "|" bar)
  string(SUBSTRING "${entry}" 0 ${bar} case)
  math(EXPR start "${bar} + 1")
  string(SUBSTRING "${entry}" ${start} -1 diagnostic)
  set(source "${CMAKE_CURRENT_SOURCE_DIR}/compile_fail/${case}.cpp")
  add_library(iris-compiles-${case} OBJECT EXCLUDE_FROM_ALL "${source}")
  add_library(iris-compile-fails-${case} OBJECT EXCLUDE_FROM_ALL "${source}")
  target_compile_definitions(iris-compile-fails-${case} PRIVATE IRIS_EXPECT_FAILURE)
  # clang-tidy reads the file as it compiles, without the failure.
  set_target_properties(iris-compile-fails-${case} PROPERTIES
    EXPORT_COMPILE_COMMANDS OFF)
  foreach(target IN ITEMS iris-compiles-${case} iris-compile-fails-${case})
    target_link_libraries(${target} PRIVATE iris::iris)
    set_target_properties(${target} PROPERTIES CXX_EXTENSIONS OFF)
    iris_set_warnings(${target})
  endforeach()
  add_test(NAME compiles-${case}
    COMMAND "${CMAKE_COMMAND}" --build "${PROJECT_BINARY_DIR}"
      --target iris-compiles-${case} --config $<CONFIG>)
  add_test(NAME compile-fails-${case}
    COMMAND "${CMAKE_COMMAND}" --build "${PROJECT_BINARY_DIR}"
      --target iris-compile-fails-${case} --config $<CONFIG>)
  set_tests_properties(compile-fails-${case} PROPERTIES
    PASS_REGULAR_EXPRESSION "${diagnostic}")
  set_tests_properties(compiles-${case} compile-fails-${case} PROPERTIES
    RESOURCE_LOCK iris-build-tree)
endforeach()

# The versions that find_package(iris) accepts, before and after 1.0.
add_test(NAME package-version
  COMMAND "${CMAKE_COMMAND}" "-DWORK=${CMAKE_CURRENT_BINARY_DIR}/package-version"
    -P "${CMAKE_CURRENT_SOURCE_DIR}/version-file.cmake")

# The consumer project builds and runs against an installed copy, through
# find_package(iris), and through FetchContent of this source tree. Both
# build with this build's compiler and flags, and FetchContent builds the
# library of this build's kind.
if(IRIS_INSTALL)
  set(consumer_dir "${CMAKE_CURRENT_BINARY_DIR}/consumer")
  set(consumer_options
    "-DCMAKE_CXX_COMPILER=${CMAKE_CXX_COMPILER}"
    "-DCMAKE_BUILD_TYPE=$<CONFIG>"
    "-DCMAKE_CXX_FLAGS=${CMAKE_CXX_FLAGS}"
    "-DCMAKE_EXE_LINKER_FLAGS=${CMAKE_EXE_LINKER_FLAGS}"
    -DCMAKE_COMPILE_WARNING_AS_ERROR=ON
    "-DBUILD_SHARED_LIBS=${iris_shared}")
  if(CMAKE_OSX_SYSROOT)
    list(APPEND consumer_options "-DCMAKE_OSX_SYSROOT=${CMAKE_OSX_SYSROOT}")
  endif()
  # consumer-install also checks the license and iris.pc in the prefix, and
  # builds and runs the consumer through pkg-config when it is found.
  if(MSVC OR CMAKE_CXX_SIMULATE_ID STREQUAL "MSVC")
    set(msvc_flags ON)
  else()
    set(msvc_flags OFF)
  endif()
  add_test(NAME consumer-install
    COMMAND "${CMAKE_COMMAND}"
      "-DBUILD_DIR=${PROJECT_BINARY_DIR}"
      "-DPREFIX=${consumer_dir}/prefix"
      -DCONFIG=$<CONFIG>
      "-DWORK=${consumer_dir}"
      "-DSOURCE=${CMAKE_CURRENT_SOURCE_DIR}/consumer/main.cpp"
      "-DLIBDIR=${CMAKE_INSTALL_LIBDIR}"
      "-DDOCDIR=${CMAKE_INSTALL_DOCDIR}"
      "-DCXX=${CMAKE_CXX_COMPILER}"
      -DMSVC_FLAGS=${msvc_flags}
      "-DCXX_FLAGS=${CMAKE_CXX_FLAGS}"
      "-DLINKER_FLAGS=${CMAKE_EXE_LINKER_FLAGS}"
      "-DSYSROOT=${CMAKE_OSX_SYSROOT}"
      -DSHARED=${iris_shared}
      -P "${CMAKE_CURRENT_SOURCE_DIR}/consumer-install.cmake")
  set_tests_properties(consumer-install PROPERTIES FIXTURES_SETUP iris-installed)
  add_test(NAME consumer-find-package
    COMMAND "${CMAKE_CTEST_COMMAND}"
      --build-and-test "${CMAKE_CURRENT_SOURCE_DIR}/consumer" "${consumer_dir}/find-package"
      --build-generator "${CMAKE_GENERATOR}"
      --build-makeprogram "${CMAKE_MAKE_PROGRAM}"
      --build-options ${consumer_options} "-DCMAKE_PREFIX_PATH=${consumer_dir}/prefix"
      --test-command consumer)
  set_tests_properties(consumer-find-package PROPERTIES FIXTURES_REQUIRED iris-installed)
  add_test(NAME consumer-fetch-content
    COMMAND "${CMAKE_CTEST_COMMAND}"
      --build-and-test "${CMAKE_CURRENT_SOURCE_DIR}/consumer" "${consumer_dir}/fetch-content"
      --build-generator "${CMAKE_GENERATOR}"
      --build-makeprogram "${CMAKE_MAKE_PROGRAM}"
      --build-options ${consumer_options} "-DIRIS_SOURCE_DIR=${PROJECT_SOURCE_DIR}"
      --test-command consumer)

  # The job shop consumer builds against the installed copy alone and
  # checks that the package is of this build's kind.
  if(iris_shared)
    set(linkage SHARED)
  else()
    set(linkage STATIC)
  endif()
  add_test(NAME jobshop-consumer
    COMMAND "${CMAKE_CTEST_COMMAND}"
      --build-and-test "${CMAKE_CURRENT_SOURCE_DIR}/jobshop-consumer"
        "${CMAKE_CURRENT_BINARY_DIR}/jobshop-consumer"
      --build-generator "${CMAKE_GENERATOR}"
      --build-makeprogram "${CMAKE_MAKE_PROGRAM}"
      --build-options ${consumer_options} "-DCMAKE_PREFIX_PATH=${consumer_dir}/prefix"
        -DIRIS_EXPECTED_LINKAGE=${linkage}
      --test-command jobshop-consumer)
  set_tests_properties(jobshop-consumer PROPERTIES FIXTURES_REQUIRED iris-installed)

  # The ports of Gecode's examples build against the installed copy alone
  # and read the cases of formats/ from the repository root.
  if(iris_has_conformance)
    add_test(NAME gecode-examples
      COMMAND "${CMAKE_CTEST_COMMAND}"
        --build-and-test "${CMAKE_CURRENT_SOURCE_DIR}/gecode_examples"
          "${CMAKE_CURRENT_BINARY_DIR}/gecode_examples"
        --build-generator "${CMAKE_GENERATOR}"
        --build-makeprogram "${CMAKE_MAKE_PROGRAM}"
        --build-options ${consumer_options} "-DCMAKE_PREFIX_PATH=${consumer_dir}/prefix"
          "-DIRIS_REPOSITORY=${PROJECT_SOURCE_DIR}/.."
        --test-command "${CMAKE_CTEST_COMMAND}" --output-on-failure)
    set_tests_properties(gecode-examples PROPERTIES FIXTURES_REQUIRED iris-installed)
  endif()
endif()

# The examples of the C++ guide and the format builders, which read files
# under formats/ and conformance/ from the repository root. Each must print
# its recorded output.
if(iris_has_conformance)
  file(GLOB example_sources CONFIGURE_DEPENDS "${PROJECT_SOURCE_DIR}/examples/*.cpp")
  foreach(source IN LISTS example_sources)
    cmake_path(GET source STEM example)
    add_executable(iris-example-${example} "${source}")
    target_link_libraries(iris-example-${example} PRIVATE iris::iris)
    set_target_properties(iris-example-${example} PROPERTIES CXX_EXTENSIONS OFF)
    iris_set_warnings(iris-example-${example})
    add_test(NAME example-${example}
      COMMAND "${CMAKE_COMMAND}"
        "-DEXAMPLE=$<TARGET_FILE:iris-example-${example}>"
        "-DRECORDING=${PROJECT_SOURCE_DIR}/examples/${example}.out"
        "-DREPOSITORY=${PROJECT_SOURCE_DIR}/.."
        -P "${CMAKE_CURRENT_SOURCE_DIR}/example.cmake")
  endforeach()
endif()

# A driver that answers with the spec of the format's builder in examples/
# in place of the case's own, for the format-builders test below, and the
# translation of its spec spans. They build without that test too, so that
# clang-tidy finds them in the compile database.
add_executable(iris-format-builder-driver format_builder_driver.cpp
  format_builder_spans.cpp ../driver/driver.cpp ../driver/json.cpp)
target_include_directories(iris-format-builder-driver PRIVATE
  "${PROJECT_SOURCE_DIR}/driver" "${PROJECT_SOURCE_DIR}/examples")
add_executable(iris-format-builder-spans-test format_builder_spans_test.cpp
  format_builder_spans.cpp)
foreach(target IN ITEMS iris-format-builder-driver iris-format-builder-spans-test)
  target_link_libraries(${target} PRIVATE iris::iris)
  set_target_properties(${target} PROPERTIES CXX_EXTENSIONS OFF)
  iris_set_warnings(${target})
endforeach()
add_test(NAME format-builder-spans COMMAND iris-format-builder-spans-test)

if(IRIS_CONFORMANCE_TESTS)
  # The conformance tests run the cases with the iris-conformance that
  # IRIS_CONFORMANCE_RUNNER names, or else with the one in rust/ through
  # cargo. The development accounting of Iris 1.0 is a subcommand option of
  # iris-conformance alone, so the iris CLI cannot run them.
  find_program(IRIS_CARGO cargo)
  if(IRIS_CONFORMANCE_RUNNER)
    set(runner "${IRIS_CONFORMANCE_RUNNER}")
    execute_process(COMMAND "${runner}" run --help
      RESULT_VARIABLE run_status OUTPUT_VARIABLE run_help ERROR_QUIET)
    if(run_status EQUAL 0 AND run_help MATCHES "--gaps <MANIFEST>")
      set(runner_kind iris-conformance)
    else()
      message(FATAL_ERROR
        "IRIS_CONFORMANCE_RUNNER=${runner} is not an iris-conformance whose "
        "`run` subcommand has `--gaps`; the Iris 1.0 accounting needs that "
        "runner or cargo, and the iris CLI's `conformance` subcommand cannot "
        "run it")
    endif()
    message(STATUS "Conformance runner: ${runner} (${runner_kind})")
  elseif(IRIS_CARGO)
    set(runner "${IRIS_CARGO}")
    set(runner_kind cargo)
  else()
    message(FATAL_ERROR
      "IRIS_CONFORMANCE_TESTS needs cargo or -DIRIS_CONFORMANCE_RUNNER=PATH "
      "to run the conformance runner; install Rust, name a runner, or "
      "configure with -DIRIS_CONFORMANCE_TESTS=OFF")
  endif()
  # The runner's limit for one case. Sanitized drivers run slower, so
  # their presets raise it.
  set(IRIS_CONFORMANCE_CASE_TIMEOUT 30 CACHE STRING
    "Seconds the conformance runner allows the driver for one case")
  # conformance-required runs the cases of the finished steps, which must
  # all pass; conformance-gaps runs every 1.0 case and accounts for each
  # failure with conformance/gaps/cpp.json.
  foreach(mode IN ITEMS required gaps)
    add_test(NAME conformance-${mode}
      COMMAND "${CMAKE_COMMAND}"
        "-DDRIVER=$<TARGET_FILE:iris-driver>"
        "-DREPOSITORY=${PROJECT_SOURCE_DIR}/.."
        "-DRUNNER=${runner}"
        -DRUNNER_KIND=${runner_kind}
        -DMODE=${mode}
        "-DCASE_TIMEOUT=${IRIS_CONFORMANCE_CASE_TIMEOUT}"
        -P "${CMAKE_CURRENT_SOURCE_DIR}/conformance.cmake")
    # Whichever test runs first builds the runner with cargo. The whole
    # test may take as long as 60 cases at the limit, 30 minutes by default.
    math(EXPR timeout "60 * ${IRIS_CONFORMANCE_CASE_TIMEOUT}")
    set_tests_properties(conformance-${mode} PROPERTIES TIMEOUT ${timeout})
  endforeach()

  # Every case of every format through the format's builder in examples/.
  add_test(NAME format-builders
    COMMAND "${CMAKE_COMMAND}"
      "-DDRIVER=$<TARGET_FILE:iris-format-builder-driver>"
      "-DREPOSITORY=${PROJECT_SOURCE_DIR}/.."
      "-DRUNNER=${runner}"
      -DRUNNER_KIND=${runner_kind}
      "-DCASE_TIMEOUT=${IRIS_CONFORMANCE_CASE_TIMEOUT}"
      -P "${CMAKE_CURRENT_SOURCE_DIR}/format-builders.cmake")
  # Each built text has the syntax tree of its format's reader spec. The
  # runner compares the trees with the grammar of spec/1.0 through uv.
  find_program(IRIS_UV uv)
  if(IRIS_UV)
    add_test(NAME format-builder-sources
      COMMAND "${CMAKE_COMMAND}"
        "-DDRIVER=$<TARGET_FILE:iris-format-builder-driver>"
        "-DREPOSITORY=${PROJECT_SOURCE_DIR}/.."
        "-DRUNNER=${runner}"
        -DRUNNER_KIND=${runner_kind}
        "-DCASE_TIMEOUT=${IRIS_CONFORMANCE_CASE_TIMEOUT}"
        "-DWORK=${CMAKE_CURRENT_BINARY_DIR}/format-builder-sources"
        -P "${CMAKE_CURRENT_SOURCE_DIR}/format-builder-sources.cmake")
    set_tests_properties(format-builder-sources PROPERTIES TIMEOUT ${timeout})
  else()
    message(STATUS "No uv: leaving out format-builder-sources")
  endif()
  set_tests_properties(format-builders PROPERTIES TIMEOUT ${timeout})
endif()

if(IRIS_CONFORMANCE_TESTS AND IRIS_CARGO)
  # The guide's view, examples/view.sh, prints examples/view.out through
  # the CLI in rust/.
  add_test(NAME example-view
    COMMAND "${CMAKE_COMMAND}"
      "-DCARGO=${IRIS_CARGO}"
      "-DREPOSITORY=${PROJECT_SOURCE_DIR}/.."
      -P "${CMAKE_CURRENT_SOURCE_DIR}/example-view.cmake")
  set_tests_properties(example-view PROPERTIES TIMEOUT 1800)

  # The views of the ported Gecode examples are what the CLI in rust/
  # prints for their reader specs.
  add_test(NAME gecode-example-views
    COMMAND "${CMAKE_COMMAND}"
      "-DREPOSITORY=${PROJECT_SOURCE_DIR}/.."
      "-DCARGO=${IRIS_CARGO}"
      "-DVIEWS=${CMAKE_CURRENT_SOURCE_DIR}/gecode_examples/views"
      -P "${CMAKE_CURRENT_SOURCE_DIR}/gecode-example-views.cmake")
  set_tests_properties(gecode-example-views PROPERTIES TIMEOUT 1800)

  # The driver accepts what the formatter in rust/ writes at each width from
  # 20 to 100, for every reader spec of the repository that Rust accepts.
  add_test(NAME formatted-specs
    COMMAND "${CMAKE_COMMAND}" -E env
      "IRIS_CPP_DRIVER=$<TARGET_FILE:iris-driver>"
      "${IRIS_CARGO}" test --locked
        --manifest-path "${PROJECT_SOURCE_DIR}/../rust/Cargo.toml"
        -p iris-driver --test formatted_specs_cpp -- --ignored --nocapture)
  set_tests_properties(formatted-specs PROPERTIES TIMEOUT 1800)

  # Tests of rust/ that generate C++ and build it with this build's
  # compiler: the builder round trip, every accepted 1.0 case spec through a
  # generated builder program, and the generated views of those specs. Both
  # check the generated code with clang-format 22.1.8 and clang-tidy 22.1.8
  # when found; the round trip needs that clang-format and is skipped
  # without it.
  find_program(IRIS_CLANG_FORMAT clang-format)
  find_program(IRIS_CLANG_TIDY clang-tidy)
  # The programs build with this build's compile and link flags, those of
  # its configuration included, so that a sanitizer preset builds them
  # sanitized.
  set(program_cxx_flags "${CMAKE_CXX_FLAGS}")
  set(program_linker_flags "${CMAKE_EXE_LINKER_FLAGS}")
  get_property(multi_config GLOBAL PROPERTY GENERATOR_IS_MULTI_CONFIG)
  if(multi_config)
    foreach(config IN LISTS CMAKE_CONFIGURATION_TYPES)
      string(TOUPPER "${config}" upper)
      string(APPEND program_cxx_flags
        "$<$<CONFIG:${config}>: ${CMAKE_CXX_FLAGS_${upper}}>")
      string(APPEND program_linker_flags
        "$<$<CONFIG:${config}>: ${CMAKE_EXE_LINKER_FLAGS_${upper}}>")
    endforeach()
  elseif(CMAKE_BUILD_TYPE)
    string(TOUPPER "${CMAKE_BUILD_TYPE}" upper)
    string(APPEND program_cxx_flags " ${CMAKE_CXX_FLAGS_${upper}}")
    string(APPEND program_linker_flags
      " ${CMAKE_EXE_LINKER_FLAGS_${upper}}")
  endif()
  string(STRIP "${program_cxx_flags}" program_cxx_flags)
  string(STRIP "${program_linker_flags}" program_linker_flags)
  foreach(test IN ITEMS builder-round-trip generated-views)
    if(test STREQUAL "builder-round-trip")
      set(rust_test builder_round_trip_cpp)
      set(needs_clang_format ON)
    else()
      set(rust_test cpp_views)
      set(needs_clang_format OFF)
    endif()
    add_test(NAME ${test}
      COMMAND "${CMAKE_COMMAND}"
        -DTEST=${rust_test}
        -DNEEDS_CLANG_FORMAT=${needs_clang_format}
        "-DREPOSITORY=${PROJECT_SOURCE_DIR}/.."
        "-DCARGO=${IRIS_CARGO}"
        "-DCXX=${CMAKE_CXX_COMPILER}"
        "-DCXX_FLAGS=${program_cxx_flags}"
        "-DLINKER_FLAGS=${program_linker_flags}"
        "-DCMAKE=${CMAKE_COMMAND}"
        "-DGENERATOR=${CMAKE_GENERATOR}"
        "-DCLANG_FORMAT=${IRIS_CLANG_FORMAT}"
        "-DCLANG_TIDY=${IRIS_CLANG_TIDY}"
        "-DSDKROOT=${CMAKE_OSX_SYSROOT}"
        -P "${CMAKE_CURRENT_SOURCE_DIR}/cpp-programs.cmake")
  endforeach()
  # The round trip builds about 800 programs in rust/target, which one run
  # at a time may use; the views build one program in a directory of their
  # own.
  set_tests_properties(builder-round-trip PROPERTIES
    TIMEOUT 3600
    SKIP_REGULAR_EXPRESSION "Skipped: builder_round_trip_cpp needs clang-format"
    RESOURCE_LOCK iris-cpp-round-trip)
  set_tests_properties(generated-views PROPERTIES
    TIMEOUT 1800
    RESOURCE_LOCK iris-cpp-views)

  # The release client, a program written by hand against the installed
  # package, builds with views generated fresh from its reader specs and
  # runs. It is the release check of the C++ API (RELEASING.md).
  if(IRIS_INSTALL)
    set(release_dir "${CMAKE_CURRENT_BINARY_DIR}/release-client")
    add_test(NAME release-client-views
      COMMAND "${CMAKE_COMMAND}"
        "-DCARGO=${IRIS_CARGO}"
        "-DREPOSITORY=${PROJECT_SOURCE_DIR}/.."
        "-DWORK=${release_dir}"
        -P "${CMAKE_CURRENT_SOURCE_DIR}/release-client-views.cmake")
    set_tests_properties(release-client-views PROPERTIES
      TIMEOUT 1800
      FIXTURES_SETUP iris-release-views)
    add_test(NAME release-client
      COMMAND "${CMAKE_CTEST_COMMAND}"
        --build-and-test "${CMAKE_CURRENT_SOURCE_DIR}/release-client"
          "${release_dir}/build"
        --build-generator "${CMAKE_GENERATOR}"
        --build-makeprogram "${CMAKE_MAKE_PROGRAM}"
        --build-options ${consumer_options}
          "-DCMAKE_PREFIX_PATH=${consumer_dir}/prefix"
          "-DIRIS_RELEASE_VIEWS=${release_dir}/views"
          "-DIRIS_CLANG_TIDY=${IRIS_CLANG_TIDY}"
        --test-command iris-release-client "${release_dir}/specs")
    set_tests_properties(release-client PROPERTIES
      FIXTURES_REQUIRED "iris-installed;iris-release-views")
  endif()
endif()
