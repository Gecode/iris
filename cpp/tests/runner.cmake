# The command that runs conformance cases, for conformance.cmake and
# format-builders.cmake. RUNNER names the program and RUNNER_KIND says how
# it takes the driver:
#
#   cargo             cargo, which runs gecode-iris-conformance from rust/
#   iris-conformance  a built iris-conformance, through its `run` subcommand
#   iris              a built iris CLI, through its `conformance` subcommand
#
# iris_runner_command(COMMAND DIRECTORY DRIVER) sets COMMAND to the command
# up to the case paths, with the driver command DRIVER, version 0.1 and
# CASE_TIMEOUT, and DIRECTORY to the directory it runs in.

foreach(variable IN ITEMS RUNNER RUNNER_KIND REPOSITORY CASE_TIMEOUT)
  if(NOT DEFINED ${variable})
    message(FATAL_ERROR "runner.cmake needs ${variable}")
  endif()
endforeach()

function(iris_runner_command command_result directory_result driver)
  set(options --version 0.1 --timeout ${CASE_TIMEOUT})
  if(RUNNER_KIND STREQUAL "cargo")
    set(command "${RUNNER}" run --quiet --locked -p gecode-iris-conformance --
      run --driver "${driver}" ${options})
    set(directory "${REPOSITORY}/rust")
  elseif(RUNNER_KIND STREQUAL "iris-conformance")
    set(command "${RUNNER}" run --driver "${driver}" ${options})
    set(directory "${REPOSITORY}")
  elseif(RUNNER_KIND STREQUAL "iris")
    set(command "${RUNNER}" conformance "${driver}" ${options})
    set(directory "${REPOSITORY}")
  else()
    message(FATAL_ERROR "unknown RUNNER_KIND ${RUNNER_KIND}")
  endif()
  set(${command_result} "${command}" PARENT_SCOPE)
  set(${directory_result} "${directory}" PARENT_SCOPE)
endfunction()
