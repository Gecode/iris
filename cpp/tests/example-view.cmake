# Run the command line of examples/view.sh, an `iris` command, from the
# repository root through the CLI in rust/, and require exit status 0 and
# the output in examples/view.out, so that the guide's view cannot fall
# behind `iris gen --lang cpp`.
#
#   cmake -DCARGO=... -DREPOSITORY=... -P example-view.cmake
cmake_minimum_required(VERSION 3.28)

foreach(variable IN ITEMS CARGO REPOSITORY)
  if(NOT DEFINED ${variable})
    message(FATAL_ERROR "example-view.cmake needs -D${variable}=...")
  endif()
endforeach()

file(REAL_PATH "${REPOSITORY}" REPOSITORY)
set(examples "${REPOSITORY}/cpp/examples")
file(READ "${examples}/view.sh" command_line)
if(NOT command_line MATCHES "^iris ([^\n]+)\n$")
  message(FATAL_ERROR "view.sh is not one iris command line")
endif()
separate_arguments(arguments UNIX_COMMAND "${CMAKE_MATCH_1}")
# The CLI runs from the repository root, as the guide's command does.
execute_process(
  COMMAND "${CARGO}" run --quiet --locked
    --manifest-path "${REPOSITORY}/rust/Cargo.toml"
    -p gecode-iris-cli --bin iris -- ${arguments}
  WORKING_DIRECTORY "${REPOSITORY}"
  OUTPUT_VARIABLE output
  ERROR_VARIABLE errors
  RESULT_VARIABLE status)
if(NOT status EQUAL 0)
  message(FATAL_ERROR "view.sh exited with ${status}:\n${errors}")
endif()
string(REPLACE "\r\n" "\n" output "${output}")
file(READ "${examples}/view.out" expected)
if(NOT output STREQUAL expected)
  message(FATAL_ERROR "view.sh printed:\n${output}\ninstead of view.out:\n${expected}")
endif()
