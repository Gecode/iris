# Compare the text that each format's builder builds with the format's
# reader spec, as syntax trees through the grammar of spec/1.0.
#
#   cmake -DDRIVER=... -DREPOSITORY=... -DRUNNER=... -DRUNNER_KIND=...
#         -DWORK=directory -P format-builder-sources.cmake
#
# DRIVER is the format builder driver, whose --source FORMAT prints the
# built text, and WORK a directory for those texts. RUNNER and RUNNER_KIND
# name the runner (see runner.cmake), whose compare needs uv.
cmake_minimum_required(VERSION 3.28)

foreach(variable IN ITEMS DRIVER REPOSITORY RUNNER RUNNER_KIND WORK)
  if(NOT DEFINED ${variable})
    message(FATAL_ERROR "format-builder-sources.cmake needs -D${variable}=...")
  endif()
endforeach()
set(CASE_TIMEOUT 30)

file(REAL_PATH "${REPOSITORY}" REPOSITORY)
include("${CMAKE_CURRENT_LIST_DIR}/runner.cmake")
file(REMOVE_RECURSE "${WORK}")
file(MAKE_DIRECTORY "${WORK}")
file(GLOB entries LIST_DIRECTORIES true "${REPOSITORY}/formats/*")
set(manifest "")
set(format_count 0)
foreach(entry IN LISTS entries)
  if(NOT IS_DIRECTORY "${entry}")
    continue()
  endif()
  cmake_path(GET entry FILENAME format)
  execute_process(
    COMMAND "${DRIVER}" --source "${format}"
    RESULT_VARIABLE exit_status
    OUTPUT_FILE "${WORK}/${format}.iris"
    ERROR_VARIABLE errors)
  if(NOT exit_status EQUAL 0)
    message(FATAL_ERROR "${format}: the driver printed no built text "
      "(status ${exit_status}): ${errors}")
  endif()
  string(APPEND manifest "${entry}/${format}.iris\t${WORK}/${format}.iris\n")
  math(EXPR format_count "${format_count} + 1")
endforeach()
file(WRITE "${WORK}/manifest" "${manifest}")

iris_runner_subcommand(command directory
  compare --version 1.0 --spec-dir "${REPOSITORY}/spec/1.0"
  --manifest "${WORK}/manifest")
execute_process(
  COMMAND ${command}
  WORKING_DIRECTORY "${directory}"
  RESULT_VARIABLE exit_status
  OUTPUT_VARIABLE output
  ERROR_VARIABLE errors)
message("${output}${errors}")
if(NOT output MATCHES
    "Compare summary: compared=${format_count} skipped=0 differences=0")
  message(FATAL_ERROR "the built texts of ${format_count} formats differ "
    "from their reader specs (status ${exit_status})")
endif()
if(NOT exit_status EQUAL 0)
  message(FATAL_ERROR "compare failed (status ${exit_status})")
endif()
