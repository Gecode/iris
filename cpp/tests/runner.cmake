# The command that runs a subcommand of the conformance runner, for the
# scripts that run cases or compare specs. RUNNER names the program and
# RUNNER_KIND says how it takes the subcommand:
#
#   cargo             cargo, which runs gecode-iris-conformance from rust/
#   iris-conformance  a built iris-conformance
#
# iris_runner_subcommand(COMMAND DIRECTORY ARGS...) sets COMMAND to the
# command of the runner with the arguments ARGS, and DIRECTORY to the
# directory it runs in; paths in ARGS must be absolute.
#
# iris_runner_command(COMMAND DIRECTORY DRIVER) sets COMMAND to the command
# that runs cases, up to the case paths, with the driver command DRIVER,
# version 1.0 and CASE_TIMEOUT.

foreach(variable IN ITEMS RUNNER RUNNER_KIND REPOSITORY CASE_TIMEOUT)
  if(NOT DEFINED ${variable})
    message(FATAL_ERROR "runner.cmake needs ${variable}")
  endif()
endforeach()

function(iris_runner_subcommand command_result directory_result)
  if(RUNNER_KIND STREQUAL "cargo")
    set(command "${RUNNER}" run --quiet --locked -p gecode-iris-conformance --
      ${ARGN})
    set(directory "${REPOSITORY}/rust")
  elseif(RUNNER_KIND STREQUAL "iris-conformance")
    set(command "${RUNNER}" ${ARGN})
    set(directory "${REPOSITORY}")
  else()
    message(FATAL_ERROR "unknown RUNNER_KIND ${RUNNER_KIND}")
  endif()
  set(${command_result} "${command}" PARENT_SCOPE)
  set(${directory_result} "${directory}" PARENT_SCOPE)
endfunction()

function(iris_runner_command command_result directory_result driver)
  iris_runner_subcommand(command directory
    run --driver "${driver}" --version 1.0 --timeout ${CASE_TIMEOUT})
  set(${command_result} "${command}" PARENT_SCOPE)
  set(${directory_result} "${directory}" PARENT_SCOPE)
endfunction()
