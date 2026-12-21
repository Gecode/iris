# A project of its own that builds the ports of Gecode's examples against
# the installed package alone, as Gecode would, and runs one test for each
# from the repository root, where they find the cases of formats/.
cmake_minimum_required(VERSION 3.28)
project(iris-gecode-examples LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
# The ports use no C++ modules, so they need no dependency scanner.
set(CMAKE_CXX_SCAN_FOR_MODULES OFF)

set(IRIS_REPOSITORY "" CACHE PATH "The root of the iris repository, which holds formats/")
if(NOT EXISTS "${IRIS_REPOSITORY}/formats")
  message(FATAL_ERROR "IRIS_REPOSITORY is `${IRIS_REPOSITORY}`, which holds no formats/")
endif()

find_package(iris 0.1 REQUIRED CONFIG)
get_target_property(iris_type iris::iris TYPE)

enable_testing()

# The support for the tests, with the replacement of the global operator
# new that counts allocations
add_library(gecode-example-cases STATIC cases.cpp allocations.cpp)
target_link_libraries(gecode-example-cases PUBLIC iris::iris)
target_include_directories(gecode-example-cases PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}")
# A Windows DLL takes operator new from its own copy of the runtime's static
# part, so the replacement does not see the library's allocations there.
# In a debug MSVC build, where every container allocates a proxy, the counts
# are not exact, and allocations.cpp skips the counts of each port.
if(WIN32 AND iris_type STREQUAL "SHARED_LIBRARY")
  target_compile_definitions(gecode-example-cases PRIVATE GECODE_EXAMPLES_LIBRARY_HEAP_UNSEEN)
endif()

function(gecode_example_warnings target)
  if(CMAKE_CXX_COMPILER_ID MATCHES "GNU|Clang")
    target_compile_options(${target} PRIVATE
      -Wall -Wextra -Wpedantic -Wconversion -Wsign-conversion -Wshadow
      -Wold-style-cast -Wnon-virtual-dtor -Woverloaded-virtual
      -Wimplicit-fallthrough)
  elseif(MSVC)
    target_compile_options(${target} PRIVATE /W4 /permissive- /utf-8 /Zc:__cplusplus)
  endif()
endfunction()
gecode_example_warnings(gecode-example-cases)

foreach(example IN ITEMS job_shop tsptw sudoku nonogram sat tsp)
  string(REPLACE "_" "-" name "${example}")
  add_executable(gecode-example-${name} ${example}_test.cpp)
  target_link_libraries(gecode-example-${name} PRIVATE gecode-example-cases)
  gecode_example_warnings(gecode-example-${name})
  add_test(NAME gecode-example-${name} COMMAND gecode-example-${name}
    WORKING_DIRECTORY "${IRIS_REPOSITORY}")
  # Windows looks for a DLL beside the executable, so the installed
  # iris.dll goes there.
  if(WIN32 AND iris_type STREQUAL "SHARED_LIBRARY")
    add_custom_command(TARGET gecode-example-${name} POST_BUILD
      COMMAND "${CMAKE_COMMAND}" -E copy_if_different
        $<TARGET_RUNTIME_DLLS:gecode-example-${name}> $<TARGET_FILE_DIR:gecode-example-${name}>
      COMMAND_EXPAND_LISTS)
  endif()
endforeach()
