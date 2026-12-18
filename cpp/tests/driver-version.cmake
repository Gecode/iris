# Check version requests and the operations the driver declines.
cmake_minimum_required(VERSION 3.28)
file(MAKE_DIRECTORY "${WORK}")
set(spec "${WORK}/spec.iris")
set(input "${WORK}/input.txt")
file(WRITE "${spec}" "n: int\n")
file(WRITE "${input}" "5\n")

# Run the driver with ARGN and fail unless it exits with `expected_status`
# and prints `expected` on standard output, and standard error matches
# `errors_pattern`.
function(check_run expected_status expected errors_pattern)
  execute_process(COMMAND "${DRIVER}" ${ARGN}
    RESULT_VARIABLE status OUTPUT_VARIABLE output ERROR_VARIABLE errors)
  if(NOT status STREQUAL expected_status OR NOT output STREQUAL expected OR
     NOT errors MATCHES "${errors_pattern}")
    message(FATAL_ERROR "${ARGN}: status ${status}, stdout '${output}', stderr '${errors}'")
  endif()
endfunction()

# The driver reads 1.0, whether it is requested or not.
set(parsed "{\"iris\":\"1.0\",\"parsed\":true}\n")
set(read "{\"iris\":\"1.0\",\"schema\":{\"record\":[[\"n\",\"int\"]]},\"data\":{\"n\":5}}\n")
check_run(0 "${parsed}" "^$" parse "${spec}")
check_run(0 "${parsed}" "^$" parse "${spec}" --version 1.0)
check_run(0 "${read}" "^$" read "${spec}" "${input}")
check_run(0 "${read}" "^$" read "${spec}" "${input}" --version 1.0)

# Another version is a caller error, with no locations, before any file is
# opened.
foreach(version IN ITEMS 0.1 9.9)
  set(refused "{\"iris\":\"1.0\",\"code\":\"E-CALL-VERSION\",\"class\":\"caller\",\"message\":\"this package reads Iris 1.0, not ${version}\",\"spec_span\":null,\"input_span\":null,\"path\":null,\"instance\":null,\"context\":[]}\n")
  check_run(1 "${refused}" "E-CALL-VERSION" parse "${WORK}/missing.iris" --version ${version})
  check_run(1 "${refused}" "E-CALL-VERSION"
    read "${WORK}/missing.iris" "${WORK}/missing.txt" --version ${version})
endforeach()

# The operations and options of later tasks are driver misuse, which names
# the task.
check_run(2 "" "v1-034" read_all "${spec}" "${input}")
check_run(2 "" "v1-034" catalog "${spec}" "${input}")
check_run(2 "" "v1-035" dzn "${spec}" "${input}")
check_run(2 "" "v1-034" read "${spec}" "${input}" --selector "{}")
check_run(2 "" "v1-035" read "${spec}" "${input}" --library lib.json)
