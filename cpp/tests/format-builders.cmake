# Run every case of every format in formats/ through the format builder
# driver, which answers with the spec that the format's builder in
# cpp/examples builds in place of the case's own.
#
#   cmake -DDRIVER=... -DREPOSITORY=... -DRUNNER=... -DRUNNER_KIND=...
#         [-DCASE_TIMEOUT=seconds] -P format-builders.cmake
#
# RUNNER and RUNNER_KIND name the runner (see runner.cmake).
#
# Each format directory needs, with NAME the directory's name in snake
# case, a builder examples/build_NAME.hpp, a program examples/build_NAME.cpp
# and its recording examples/build_NAME.out, and no other build_ file may
# lie in examples/. Every case must pass, judged with the case's operation
# and parameters: the data must be the expected data and a failure the
# expected error, with the reader spec's spans. Fails unless the runner runs
# every case directory, skips none and finds none unrepresentable.
cmake_minimum_required(VERSION 3.28)

foreach(variable IN ITEMS DRIVER REPOSITORY RUNNER RUNNER_KIND)
  if(NOT DEFINED ${variable})
    message(FATAL_ERROR "format-builders.cmake needs -D${variable}=...")
  endif()
endforeach()
if(NOT DEFINED CASE_TIMEOUT)
  set(CASE_TIMEOUT 30)
endif()

file(REAL_PATH "${REPOSITORY}" REPOSITORY)
include("${CMAKE_CURRENT_LIST_DIR}/runner.cmake")
file(GLOB entries LIST_DIRECTORIES true "${REPOSITORY}/formats/*")
set(formats "")
foreach(entry IN LISTS entries)
  if(IS_DIRECTORY "${entry}")
    cmake_path(GET entry FILENAME format)
    list(APPEND formats "${format}")
  endif()
endforeach()
list(SORT formats)
list(LENGTH formats format_count)
if(format_count EQUAL 0)
  message(FATAL_ERROR "no formats in ${REPOSITORY}/formats")
endif()

set(problems "")
set(expected_files "")
set(all_cases 0)
set(all_skipped 0)
foreach(format IN LISTS formats)
  string(REPLACE "-" "_" name "${format}")
  set(missing FALSE)
  foreach(extension IN ITEMS hpp cpp out)
    set(file "${REPOSITORY}/cpp/examples/build_${name}.${extension}")
    list(APPEND expected_files "${file}")
    if(NOT EXISTS "${file}")
      list(APPEND problems "${format} has no cpp/examples/build_${name}.${extension}")
      set(missing TRUE)
    endif()
  endforeach()
  if(missing)
    continue()
  endif()
  # A case directory has a case.toml.
  file(GLOB_RECURSE markers LIST_DIRECTORIES false
    "${REPOSITORY}/formats/${format}/case.toml")
  set(cases "")
  foreach(marker IN LISTS markers)
    get_filename_component(case "${marker}" DIRECTORY)
    list(APPEND cases "${case}")
  endforeach()
  list(REMOVE_DUPLICATES cases)
  list(LENGTH cases expected)
  iris_runner_command(runner_command runner_directory "\"${DRIVER}\" ${format}")
  execute_process(
    COMMAND ${runner_command} "${REPOSITORY}/formats/${format}"
    WORKING_DIRECTORY "${runner_directory}"
    RESULT_VARIABLE exit_status
    OUTPUT_VARIABLE output
    ERROR_VARIABLE errors)
  if(NOT output MATCHES "Summary: total=([0-9]+) pass=([0-9]+) ")
    message("${output}${errors}")
    list(APPEND problems "${format}: the runner printed no summary "
      "(status ${exit_status})")
    continue()
  endif()
  set(total "${CMAKE_MATCH_1}")
  set(pass "${CMAKE_MATCH_2}")
  set(skipped 0)
  if(output MATCHES " skipped=([0-9]+)")
    set(skipped "${CMAKE_MATCH_1}")
  endif()
  message("${format}: ${pass} of ${total} cases pass through "
    "build_${name}.hpp (${expected} case directories, ${skipped} skipped)")
  math(EXPR all_cases "${all_cases} + ${total}")
  math(EXPR all_skipped "${all_skipped} + ${skipped}")
  if(NOT exit_status EQUAL 0 OR NOT pass EQUAL total)
    message("${output}${errors}")
    list(APPEND problems "${format}: ${pass} of ${total} cases pass "
      "(status ${exit_status})")
  endif()
  if(NOT skipped EQUAL 0 OR output MATCHES "(^|\n)(SKIP|UNREPRESENTABLE) ")
    list(APPEND problems "${format}: the runner skipped cases or found "
      "them unrepresentable")
  endif()
  if(NOT total EQUAL expected)
    list(APPEND problems
      "${format}: the runner ran ${total} cases of ${expected}")
  endif()
  if(total LESS 2)
    list(APPEND problems "${format}: too few cases (${total})")
  endif()
endforeach()

# A builder, program or recording without a format is a stray.
file(GLOB builder_files "${REPOSITORY}/cpp/examples/build_*")
foreach(file IN LISTS builder_files)
  if(NOT file IN_LIST expected_files)
    cmake_path(GET file FILENAME stray)
    list(APPEND problems "cpp/examples/${stray} belongs to no format")
  endif()
endforeach()

message("Format builders: ${format_count} formats, ${all_cases} cases, "
  "${all_skipped} skipped")
if(problems)
  list(JOIN problems "\n  " text)
  message(FATAL_ERROR "the format builders failed:\n  ${text}")
endif()
