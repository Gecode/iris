# A project of its own that reads the opening job shop as a Gecode-style
# application would: with C++23, through the installed package alone, and
# with the kind of library that IRIS_EXPECTED_LINKAGE names, STATIC or
# SHARED. Configuring fails when the installed library is of the other kind
# or when the package brings dependencies.
cmake_minimum_required(VERSION 3.28)
project(iris-jobshop-consumer LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
# The consumer uses no C++ modules, so it needs no dependency scanner.
set(CMAKE_CXX_SCAN_FOR_MODULES OFF)

set(IRIS_EXPECTED_LINKAGE "" CACHE STRING "The kind of the installed library: STATIC or SHARED")
set_property(CACHE IRIS_EXPECTED_LINKAGE PROPERTY STRINGS STATIC SHARED)
if(NOT IRIS_EXPECTED_LINKAGE MATCHES "^(STATIC|SHARED)$")
  message(FATAL_ERROR "IRIS_EXPECTED_LINKAGE is `${IRIS_EXPECTED_LINKAGE}`, not STATIC or SHARED")
endif()

find_package(iris 0.1 REQUIRED CONFIG)

get_target_property(iris_type iris::iris TYPE)
if(NOT iris_type STREQUAL "${IRIS_EXPECTED_LINKAGE}_LIBRARY")
  message(FATAL_ERROR "the installed iris is a ${iris_type}, not a ${IRIS_EXPECTED_LINKAGE} library")
endif()
# The library needs nothing but the C++ standard library, so its users link
# nothing else for it.
get_target_property(iris_dependencies iris::iris INTERFACE_LINK_LIBRARIES)
if(iris_dependencies)
  message(FATAL_ERROR "the installed iris::iris links ${iris_dependencies}")
endif()

add_executable(jobshop-consumer main.cpp)
target_link_libraries(jobshop-consumer PRIVATE iris::iris)

# Windows looks for a DLL beside the executable, so the installed iris.dll
# goes there.
if(WIN32 AND iris_type STREQUAL "SHARED_LIBRARY")
  add_custom_command(TARGET jobshop-consumer POST_BUILD
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
      $<TARGET_RUNTIME_DLLS:jobshop-consumer> $<TARGET_FILE_DIR:jobshop-consumer>
    COMMAND_EXPAND_LISTS)
endif()
