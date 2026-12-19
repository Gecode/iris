add_executable(iris-spec-test spec_test.cpp)
target_link_libraries(iris-spec-test PRIVATE iris::iris)
set_target_properties(iris-spec-test PROPERTIES CXX_EXTENSIONS OFF)
iris_set_warnings(iris-spec-test)
add_test(NAME spec-api COMMAND iris-spec-test)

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

# The data test also checks the driver's JSON of data, so it builds that
# too, and it renders on a thread of its own.
find_package(Threads REQUIRED)
add_executable(iris-data-test data_test.cpp ../driver/json.cpp)
target_include_directories(iris-data-test PRIVATE "${PROJECT_SOURCE_DIR}/driver")
target_link_libraries(iris-data-test PRIVATE iris::iris Threads::Threads)
target_compile_definitions(iris-data-test PRIVATE
  "IRIS_REPOSITORY=\"${PROJECT_SOURCE_DIR}/..\"")
set_target_properties(iris-data-test PROPERTIES CXX_EXTENSIONS OFF)
iris_set_warnings(iris-data-test)
add_test(NAME data-api COMMAND iris-data-test)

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
endif()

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
endif()
