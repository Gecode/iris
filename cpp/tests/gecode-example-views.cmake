# Check that the views of the ported Gecode examples are what
# `iris gen --lang cpp` prints for their reader specs in formats/.
#
#   cmake -DREPOSITORY=... -DCARGO=... -DVIEWS=... -P gecode-example-views.cmake
#
# VIEWS is the directory of the views, with one header for each format that
# a port reads, named after the format with `_` for `-`. Fails on a
# difference or a view without a format; a port without its view does not
# compile.
cmake_minimum_required(VERSION 3.28)

foreach(variable IN ITEMS REPOSITORY CARGO VIEWS)
  if(NOT DEFINED ${variable})
    message(FATAL_ERROR "gecode-example-views.cmake needs -D${variable}=...")
  endif()
endforeach()

file(GLOB views RELATIVE "${VIEWS}" "${VIEWS}/*.hpp")
if(NOT views)
  message(FATAL_ERROR "${VIEWS} holds no views")
endif()
set(problems "")
foreach(view IN LISTS views)
  cmake_path(GET view STEM name)
  string(REPLACE "_" "-" format "${name}")
  if(NOT EXISTS "${REPOSITORY}/formats/${format}/${format}.iris")
    list(APPEND problems "${view} has no format")
    continue()
  endif()
  # The first run builds the CLI.
  execute_process(
    COMMAND "${CARGO}" run --quiet --locked -p gecode-iris-cli --
      gen --lang cpp "../formats/${format}/${format}.iris"
    WORKING_DIRECTORY "${REPOSITORY}/rust"
    RESULT_VARIABLE exit_status
    OUTPUT_VARIABLE generated
    ERROR_VARIABLE errors)
  if(NOT exit_status EQUAL 0)
    message(FATAL_ERROR "iris gen exited with ${exit_status} for ${format}:\n${errors}")
  endif()
  file(READ "${VIEWS}/${view}" checked_in)
  if(generated STREQUAL checked_in)
    message("${view} is up to date")
  else()
    list(APPEND problems "${view} differs from iris gen; it prints:\n${generated}")
  endif()
endforeach()

if(problems)
  list(JOIN problems "\n" report)
  message(FATAL_ERROR "${report}")
endif()
