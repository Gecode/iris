cmake_minimum_required(VERSION 3.28)
project(iris VERSION 0.1.0 LANGUAGES CXX)

# The library uses no C++ modules, so skip the dependency scan for them.
set(CMAKE_CXX_SCAN_FOR_MODULES OFF)

# A release archive holds the library alone, without tests/, driver/ and
# fuzz/, so it builds no tests by default.
if(PROJECT_IS_TOP_LEVEL AND EXISTS "${PROJECT_SOURCE_DIR}/tests/CMakeLists.txt")
  set(iris_has_tests ON)
else()
  set(iris_has_tests OFF)
endif()
option(IRIS_BUILD_TESTS "Build the conformance driver and the tests" ${iris_has_tests})
option(IRIS_INSTALL "Generate the rules that install the library and its package"
  ${PROJECT_IS_TOP_LEVEL})
if(EXISTS "${PROJECT_SOURCE_DIR}/../conformance/cases")
  set(iris_has_conformance ON)
else()
  set(iris_has_conformance OFF)
endif()
option(IRIS_FUZZ "Build the fuzz targets with libFuzzer (Clang only)" OFF)
option(IRIS_CONFORMANCE_TESTS
  "Run the conformance suite through the driver (needs cargo or IRIS_CONFORMANCE_RUNNER)"
  ${iris_has_conformance})
set(IRIS_CONFORMANCE_RUNNER "" CACHE FILEPATH
  "A built conformance runner, iris-conformance or the iris CLI, in place of cargo")

# Warnings for targets of this project only. CMAKE_COMPILE_WARNING_AS_ERROR
# makes them errors; the dev preset sets it.
function(iris_set_warnings target)
  if(CMAKE_CXX_COMPILER_ID MATCHES "GNU|Clang")
    target_compile_options(${target} PRIVATE
      -Wall -Wextra -Wpedantic -Wconversion -Wsign-conversion
      # GCC's -Wshadow also reports a scoped enumerator named like a type.
      $<IF:$<CXX_COMPILER_ID:GNU>,-Wshadow=local,-Wshadow>
      -Wold-style-cast -Wnon-virtual-dtor -Woverloaded-virtual
      -Wimplicit-fallthrough)
  elseif(MSVC)
    target_compile_options(${target} PRIVATE /W4 /permissive- /utf-8 /Zc:__cplusplus)
  endif()
endfunction()

add_library(iris)
add_library(iris::iris ALIAS iris)
target_sources(iris
  PRIVATE
    src/bigint.cpp
    src/builder/builder.cpp
    src/builder/print.cpp
    src/builder/state.cpp
    src/choice.cpp
    src/columns.cpp
    src/copy.cpp
    src/cursor.cpp
    src/data.cpp
    src/diagnostics.cpp
    src/dzn.cpp
    src/error.cpp
    src/evaluate.cpp
    src/excerpt.cpp
    src/execute.cpp
    src/facts.cpp
    src/handle.cpp
    src/instances.cpp
    src/json.cpp
    src/keyed.cpp
    src/library.cpp
    src/lexer.cpp
    src/matrix.cpp
    src/narrow.cpp
    src/numbers.cpp
    src/params.cpp
    src/parser.cpp
    src/pattern.cpp
    src/prepare.cpp
    src/prepare_choice.cpp
    src/prepare_conditional.cpp
    src/prepare_expressions.cpp
    src/prepare_sections.cpp
    src/prepare_settle.cpp
    src/repeat.cpp
    src/sections.cpp
    src/spec.cpp
    src/text.cpp
  PUBLIC
    FILE_SET HEADERS
    BASE_DIRS include
    FILES
      include/iris/build.hpp
      include/iris/data.hpp
      include/iris/error.hpp
      include/iris/export.hpp
      include/iris/handle.hpp
      include/iris/instances.hpp
      include/iris/iris.hpp
      include/iris/library.hpp
      include/iris/narrow.hpp
      include/iris/params.hpp
      include/iris/spec.hpp)
target_compile_features(iris PUBLIC cxx_std_23)
set_target_properties(iris PROPERTIES
  CXX_EXTENSIONS OFF
  EXPORT_NAME iris
  VERSION ${PROJECT_VERSION}
  SOVERSION ${PROJECT_VERSION_MAJOR}.${PROJECT_VERSION_MINOR})
iris_set_warnings(iris)

# The library exports only what IRIS_API marks in iris/export.hpp, in both
# kinds, so a shared library that embeds the static one does not export its
# internals either. CMake defines IRIS_BUILDING only while it compiles a
# shared library, and users of a shared library get IRIS_SHARED, which on
# Windows makes IRIS_API import. BUILD_SHARED_LIBS chooses the kind, and
# CMAKE_POSITION_INDEPENDENT_CODE makes a static library position
# independent.
set_target_properties(iris PROPERTIES
  CXX_VISIBILITY_PRESET hidden
  VISIBILITY_INLINES_HIDDEN ON
  DEFINE_SYMBOL IRIS_BUILDING)
get_target_property(iris_type iris TYPE)
if(iris_type STREQUAL "SHARED_LIBRARY")
  set(iris_shared ON)
  target_compile_definitions(iris INTERFACE IRIS_SHARED)
else()
  set(iris_shared OFF)
endif()

# The package that find_package(iris) finds: the target iris::iris, and the
# version file of cmake/iris-version-file.cmake.
if(IRIS_INSTALL)
  include(GNUInstallDirs)
  include(CMakePackageConfigHelpers)
  include(cmake/iris-version-file.cmake)
  set(iris_package_dir "${CMAKE_INSTALL_LIBDIR}/cmake/iris")
  install(TARGETS iris EXPORT iris-targets
    ARCHIVE DESTINATION "${CMAKE_INSTALL_LIBDIR}"
    LIBRARY DESTINATION "${CMAKE_INSTALL_LIBDIR}"
    RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}"
    FILE_SET HEADERS DESTINATION "${CMAKE_INSTALL_INCLUDEDIR}")
  install(EXPORT iris-targets
    NAMESPACE iris::
    DESTINATION "${iris_package_dir}")
  configure_package_config_file(cmake/iris-config.cmake.in
    "${PROJECT_BINARY_DIR}/iris-config.cmake"
    INSTALL_DESTINATION "${iris_package_dir}")
  iris_write_version_file("${PROJECT_BINARY_DIR}/iris-config-version.cmake"
    "${PROJECT_VERSION}")
  install(FILES
    "${PROJECT_BINARY_DIR}/iris-config.cmake"
    "${PROJECT_BINARY_DIR}/iris-config-version.cmake"
    DESTINATION "${iris_package_dir}")

  # The pkg-config file. With the usual relative directories it finds the
  # prefix from its own place, ${pcfiledir}, so the installed tree can move
  # and `cmake --install --prefix` may name another prefix than the one
  # configured. Absolute directories go in as they are.
  if(IS_ABSOLUTE "${CMAKE_INSTALL_LIBDIR}" OR IS_ABSOLUTE "${CMAKE_INSTALL_INCLUDEDIR}")
    set(iris_pc_prefix "${CMAKE_INSTALL_PREFIX}")
    set(iris_pc_libdir "${CMAKE_INSTALL_FULL_LIBDIR}")
    set(iris_pc_includedir "${CMAKE_INSTALL_FULL_INCLUDEDIR}")
  else()
    set(iris_pc_up "/prefix")
    cmake_path(RELATIVE_PATH iris_pc_up
      BASE_DIRECTORY "/prefix/${CMAKE_INSTALL_LIBDIR}/pkgconfig")
    set(iris_pc_prefix "\${pcfiledir}/${iris_pc_up}")
    set(iris_pc_libdir "\${exec_prefix}/${CMAKE_INSTALL_LIBDIR}")
    set(iris_pc_includedir "\${prefix}/${CMAKE_INSTALL_INCLUDEDIR}")
  endif()
  # Users of the shared library need IRIS_SHARED, as iris::iris gives them.
  if(iris_shared)
    set(iris_pc_cflags " -DIRIS_SHARED")
  else()
    set(iris_pc_cflags "")
  endif()
  configure_file(cmake/iris.pc.in "${PROJECT_BINARY_DIR}/iris.pc" @ONLY)
  install(FILES "${PROJECT_BINARY_DIR}/iris.pc"
    DESTINATION "${CMAKE_INSTALL_LIBDIR}/pkgconfig")

  # The license, in the documentation directory of GNUInstallDirs,
  # share/doc/iris by default, where a packager can move it with
  # CMAKE_INSTALL_DOCDIR. A release archive holds it at the top, and a
  # checkout at the repository root.
  if(EXISTS "${PROJECT_SOURCE_DIR}/LICENSE")
    set(iris_license "${PROJECT_SOURCE_DIR}/LICENSE")
  elseif(EXISTS "${PROJECT_SOURCE_DIR}/../LICENSE")
    set(iris_license "${PROJECT_SOURCE_DIR}/../LICENSE")
  else()
    set(iris_license "")
    message(WARNING "iris: no LICENSE beside or above ${PROJECT_SOURCE_DIR}, "
      "so the install leaves out the license that copies must carry")
  endif()
  if(iris_license)
    install(FILES "${iris_license}" DESTINATION "${CMAKE_INSTALL_DOCDIR}")
  endif()
endif()

# The API reference of the public headers, in docs/html of the build directory.
# Doxyfile treats every warning as an error.
if(PROJECT_IS_TOP_LEVEL)
  find_program(IRIS_DOXYGEN doxygen)
  if(IRIS_DOXYGEN)
    add_custom_target(iris-docs
      COMMAND "${CMAKE_COMMAND}" -E env "IRIS_DOXYGEN_OUTPUT=${PROJECT_BINARY_DIR}/docs"
        "${IRIS_DOXYGEN}" Doxyfile
      WORKING_DIRECTORY "${PROJECT_SOURCE_DIR}"
      VERBATIM)
  else()
    add_custom_target(iris-docs
      COMMAND "${CMAKE_COMMAND}" -E echo "iris-docs needs doxygen"
      COMMAND "${CMAKE_COMMAND}" -E false
      VERBATIM)
  endif()
endif()

# Windows looks for a DLL beside the executable, so every executable below,
# the tests, examples and fuzz targets, goes beside a shared iris.dll.
if(WIN32 AND iris_shared)
  set(CMAKE_RUNTIME_OUTPUT_DIRECTORY "${PROJECT_BINARY_DIR}")
endif()

if(IRIS_BUILD_TESTS)
  add_executable(iris-driver driver/main.cpp driver/driver.cpp driver/json.cpp)
  target_link_libraries(iris-driver PRIVATE iris::iris)
  set_target_properties(iris-driver PROPERTIES CXX_EXTENSIONS OFF)
  iris_set_warnings(iris-driver)
  enable_testing()
  add_subdirectory(tests)
  add_subdirectory(bench)
endif()

if(IRIS_FUZZ OR IRIS_BUILD_TESTS)
  add_subdirectory(fuzz)
endif()
