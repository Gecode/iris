# The release client: a program written by hand against the installed
# package alone, with C++23, through views that `iris gen --lang cpp`
# generates fresh into the directory IRIS_RELEASE_VIEWS names. With
# IRIS_CLANG_TIDY naming clang-tidy, the client is checked as it compiles.
cmake_minimum_required(VERSION 3.28)
project(iris-release-client LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
# The client uses no C++ modules, so it needs no dependency scanner.
set(CMAKE_CXX_SCAN_FOR_MODULES OFF)

set(IRIS_RELEASE_VIEWS "" CACHE PATH "The directory of the generated views")
set(IRIS_CLANG_TIDY "" CACHE FILEPATH "clang-tidy to check the client with, or empty")
if(NOT EXISTS "${IRIS_RELEASE_VIEWS}/jobshop.hpp")
  message(FATAL_ERROR "IRIS_RELEASE_VIEWS=`${IRIS_RELEASE_VIEWS}` holds no generated views")
endif()

find_package(iris 0.1 REQUIRED CONFIG)

add_executable(iris-release-client main.cpp)
target_include_directories(iris-release-client PRIVATE "${IRIS_RELEASE_VIEWS}")
target_link_libraries(iris-release-client PRIVATE iris::iris)
# clang-tidy checks the client only at the version of the repository's
# style checks, 22.1.8, since another version's checks and diagnostics
# differ.
if(IRIS_CLANG_TIDY)
  execute_process(COMMAND "${IRIS_CLANG_TIDY}" --version
    OUTPUT_VARIABLE tidy_version ERROR_QUIET RESULT_VARIABLE tidy_status)
  if(tidy_status EQUAL 0 AND tidy_version MATCHES "version 22\\.1\\.8([^0-9]|$)")
    set(tidy "${IRIS_CLANG_TIDY}" "--warnings-as-errors=*")
    # clang-tidy on macOS finds the SDK through SDKROOT, which CMake leaves
    # to the compiler unless CMAKE_OSX_SYSROOT names it.
    if(APPLE AND NOT CMAKE_OSX_SYSROOT AND NOT DEFINED ENV{SDKROOT})
      execute_process(COMMAND xcrun --show-sdk-path
        OUTPUT_VARIABLE sdk OUTPUT_STRIP_TRAILING_WHITESPACE ERROR_QUIET)
      if(sdk)
        list(APPEND tidy "--extra-arg=-isysroot${sdk}")
      endif()
    endif()
    set_target_properties(iris-release-client PROPERTIES CXX_CLANG_TIDY "${tidy}")
  else()
    message(STATUS "clang-tidy 22.1.8 not found, so the release client "
      "skips it (found '${IRIS_CLANG_TIDY}')")
  endif()
endif()

# Windows looks for a DLL beside the executable, so the installed iris.dll
# goes there.
get_target_property(iris_type iris::iris TYPE)
if(WIN32 AND iris_type STREQUAL "SHARED_LIBRARY")
  add_custom_command(TARGET iris-release-client POST_BUILD
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
      $<TARGET_RUNTIME_DLLS:iris-release-client> $<TARGET_FILE_DIR:iris-release-client>
    COMMAND_EXPAND_LISTS)
endif()
