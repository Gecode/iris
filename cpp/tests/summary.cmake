# Run SUMMARY, the iris-summary program of the benchmark, from the repository
# root on INPUT with SPEC and the parameter PARAM, and require exit status 0,
# nothing on standard error, and the output in RECORDING.
execute_process(COMMAND "${SUMMARY}" --param "${PARAM}" "${SPEC}" "${INPUT}"
  WORKING_DIRECTORY "${REPOSITORY}"
  OUTPUT_VARIABLE output
  ERROR_VARIABLE errors
  RESULT_VARIABLE status)
if(NOT status EQUAL 0 OR NOT errors STREQUAL "")
  message(FATAL_ERROR "${SUMMARY} exited with ${status}:\n${errors}")
endif()

# Windows ends the lines of standard output with CRLF.
string(REPLACE "\r\n" "\n" output "${output}")
file(READ "${RECORDING}" expected)
if(NOT output STREQUAL expected)
  message(FATAL_ERROR "${SUMMARY} printed:\n${output}\ninstead of ${RECORDING}:\n${expected}")
endif()
