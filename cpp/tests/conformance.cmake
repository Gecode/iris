# Run Iris 1.0 conformance cases through a driver.
#
#   cmake -DDRIVER=... -DREPOSITORY=... -DRUNNER=... -DRUNNER_KIND=...
#         -DMODE=required|gaps [-DCASE_TIMEOUT=seconds] -P conformance.cmake
#
# MODE required runs the cases of the finished steps of
# docs/1.0-reader-cases.md, the opening job shop, DIMACS CNF and PSPLIB,
# QAPLIB and time windows, Nonogram and DIMACS colouring, TSPLIB and
# CVRPLIB, WCNF and ordered choices, whole files and instances, and
# libraries, parameters and dzn, with the hand-written cases in
# conformance/cases/1.0/read, and fails unless every one passes.
# MODE gaps runs every case in conformance/cases/1.0 and the format library
# in formats/ and accounts for each failure with conformance/gaps/cpp.json,
# which is development accounting,
# not a conformance pass. RUNNER and RUNNER_KIND name the runner (see
# runner.cmake).
cmake_minimum_required(VERSION 3.28)

foreach(variable IN ITEMS DRIVER REPOSITORY RUNNER RUNNER_KIND MODE)
  if(NOT DEFINED ${variable})
    message(FATAL_ERROR "conformance.cmake needs -D${variable}=...")
  endif()
endforeach()
# The runner's limit for one case, its default unless given
if(NOT DEFINED CASE_TIMEOUT)
  set(CASE_TIMEOUT 30)
endif()

# The runner shows canonical paths, so the cases are found below the
# canonical repository path too.
file(REAL_PATH "${REPOSITORY}" REPOSITORY)
include("${CMAKE_CURRENT_LIST_DIR}/runner.cmake")
iris_runner_command(runner_command runner_directory "\"${DRIVER}\"")
set(root "${REPOSITORY}/conformance/cases/1.0")

if(MODE STREQUAL "gaps")
  execute_process(
    COMMAND ${runner_command} --gaps "${REPOSITORY}/conformance/gaps/cpp.json" "${root}"
            "${REPOSITORY}/formats"
    WORKING_DIRECTORY "${runner_directory}"
    RESULT_VARIABLE exit_status
    OUTPUT_VARIABLE output
    ERROR_VARIABLE errors)
  message("${output}${errors}")
  if(NOT exit_status EQUAL 0)
    message(FATAL_ERROR "the run disagrees with conformance/gaps/cpp.json "
      "(status ${exit_status})")
  endif()
  return()
elseif(NOT MODE STREQUAL "required")
  message(FATAL_ERROR "unknown MODE ${MODE}")
endif()

# The example IDs of the finished steps are the code spans of their section
# of the reader-case table. The last step runs to the end of the table
# when no later step follows it.
set(required_steps 8)
set(required_count 272)
file(READ "${REPOSITORY}/docs/1.0-reader-cases.md" table)
string(FIND "${table}" "\n## 0. " start)
math(EXPR last "${required_steps} - 1")
string(FIND "${table}" "\n## ${last}. " last_start)
string(FIND "${table}" "\n## ${required_steps}. " end)
if(start EQUAL -1 OR last_start EQUAL -1)
  message(FATAL_ERROR "docs/1.0-reader-cases.md has no steps 0 to ${last}")
endif()
if(end EQUAL -1)
  string(LENGTH "${table}" end)
endif()
math(EXPR length "${end} - ${start}")
string(SUBSTRING "${table}" ${start} ${length} steps)
string(REGEX MATCHALL "`[^`\n]+`" spans "${steps}")
set(ids "")
foreach(span IN LISTS spans)
  string(REGEX REPLACE "^`(.*)`$" "\\1" id "${span}")
  list(APPEND ids "${id}")
endforeach()

# A case directory holds a case.toml. An extracted example is
# CHAPTER--ID.
file(GLOB_RECURSE markers LIST_DIRECTORIES false "${root}/case.toml")
set(selected "")
foreach(marker IN LISTS markers)
  get_filename_component(case "${marker}" DIRECTORY)
  get_filename_component(name "${case}" NAME)
  get_filename_component(parent "${case}" DIRECTORY)
  get_filename_component(parent "${parent}" NAME)
  string(REGEX REPLACE "^.*--" "" id "${name}")
  if(parent STREQUAL "read" OR id IN_LIST ids)
    list(APPEND selected "${case}")
  endif()
endforeach()
list(LENGTH selected count)
if(NOT count EQUAL required_count)
  message(FATAL_ERROR "selected ${count} required cases, not ${required_count}")
endif()

execute_process(
  COMMAND ${runner_command} ${selected}
  WORKING_DIRECTORY "${runner_directory}"
  RESULT_VARIABLE exit_status
  OUTPUT_VARIABLE output
  ERROR_VARIABLE errors)
message("${output}${errors}")
if(NOT output MATCHES "Summary: total=([0-9]+) pass=([0-9]+)")
  message(FATAL_ERROR "the runner printed no summary (status ${exit_status})")
endif()
if(NOT exit_status EQUAL 0 OR NOT CMAKE_MATCH_1 EQUAL required_count OR
   NOT CMAKE_MATCH_2 EQUAL required_count)
  message(FATAL_ERROR "${CMAKE_MATCH_2} of ${CMAKE_MATCH_1} required cases "
    "passed, not all ${required_count} (status ${exit_status})")
endif()
