# Check that the views of the ported Gecode examples are what
# `iris gen --lang cpp` prints for the reader specs of formats/.
#
#   cmake -DREPOSITORY=... -DCARGO=... -DVIEWS=... -P gecode-example-views.cmake
#
# VIEWS is the directory of the views, with one header per format, named
# after the format with `_` for `-`. Fails on a difference, a missing view,
# or a view without a format.
cmake_minimum_required(VERSION 3.28)

foreach(variable IN ITEMS REPOSITORY CARGO VIEWS)
  if(NOT DEFINED ${variable})
    message(FATAL_ERROR "gecode-example-views.cmake needs -D${variable}=...")
  endif()
endforeach()

file(GLOB format_dirs LIST_DIRECTORIES true "${REPOSITORY}/formats/*")
set(expected_views "")
set(problems "")
foreach(dir IN LISTS format_dirs)
  cmake_path(GET dir FILENAME format)
  if(NOT EXISTS "${dir}/${format}.iris")
    continue()
  endif()
  string(REPLACE "-" "_" view "${format}")
  list(APPEND expected_views "${view}.hpp")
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
  if(NOT EXISTS "${VIEWS}/${view}.hpp")
    list(APPEND problems "${view}.hpp is missing")
    continue()
  endif()
  file(READ "${VIEWS}/${view}.hpp" checked_in)
  if(generated STREQUAL checked_in)
    message("${view}.hpp is up to date")
  else()
    list(APPEND problems "${view}.hpp differs from iris gen; it prints:\n${generated}")
  endif()
endforeach()

file(GLOB views RELATIVE "${VIEWS}" "${VIEWS}/*.hpp")
foreach(view IN LISTS views)
  if(NOT view IN_LIST expected_views)
    list(APPEND problems "${view} has no format")
  endif()
endforeach()

if(problems)
  list(JOIN problems "\n" report)
  message(FATAL_ERROR "${report}")
endif()
