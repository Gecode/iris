# The phase programs that scripts/reader-benchmark.py measures. The build of
# the library adds them, so that every development build compiles and tests
# them; the script configures this directory alone, as a Release build, for
# the live library or, with IRIS_SOURCE_DIR and IRIS_BENCH_LANGUAGE, for the
# saved Iris 0.1 library.
cmake_minimum_required(VERSION 3.28)
project(iris-bench LANGUAGES CXX)

if(NOT TARGET iris::iris)
  set(CMAKE_CXX_SCAN_FOR_MODULES OFF)
  set(IRIS_SOURCE_DIR "${CMAKE_CURRENT_SOURCE_DIR}/.." CACHE PATH
    "The cpp directory of the library to measure")
  add_subdirectory("${IRIS_SOURCE_DIR}" iris)
endif()
set(IRIS_BENCH_LANGUAGE "1.0" CACHE STRING
  "The language of the library to measure, 1.0 or 0.1")

foreach(program IN ITEMS reader allocations)
  set(executable iris-bench-${program})
  add_executable(${executable} ${program}.cpp phases.cpp)
  target_link_libraries(${executable} PRIVATE iris::iris)
  target_compile_features(${executable} PRIVATE cxx_std_23)
  set_target_properties(${executable} PROPERTIES CXX_EXTENSIONS OFF)
  if(IRIS_BENCH_LANGUAGE STREQUAL "0.1")
    target_compile_definitions(${executable} PRIVATE IRIS_BENCH_0_1)
    target_sources(${executable} PRIVATE "${IRIS_SOURCE_DIR}/driver/json.cpp")
    target_include_directories(${executable} PRIVATE "${IRIS_SOURCE_DIR}/driver")
  endif()
  if(COMMAND iris_set_warnings)
    iris_set_warnings(${executable})
  endif()
endforeach()

# The runner reads the memory and time of a child through Unix system calls.
# It reads the format library and lies outside cpp/.
set(iris_bench_test "${CMAKE_CURRENT_SOURCE_DIR}/../../scripts/test-reader-benchmark.py")
if(IRIS_BUILD_TESTS AND NOT WIN32 AND EXISTS "${iris_bench_test}")
  find_package(Python3 3.11 COMPONENTS Interpreter)
  if(Python3_Interpreter_FOUND)
    add_test(NAME reader-benchmark
      COMMAND "${Python3_EXECUTABLE}" -I "${iris_bench_test}"
        "$<TARGET_FILE:iris-bench-reader>" "$<TARGET_FILE:iris-bench-allocations>")
  endif()
endif()
