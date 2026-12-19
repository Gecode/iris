# Check version requests, the whole-file operations and selectors, and the
# operations the driver declines.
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

# A file without instances is one instance, at index 0 without a key.
set(all "{\"iris\":\"1.0\",\"schema\":{\"array\":{\"record\":[[\"n\",\"int\"]]}},\"data\":[{\"n\":5}]}\n")
set(catalog "{\"iris\":\"1.0\",\"catalog\":[{\"index\":0,\"rejection\":null}]}\n")
check_run(0 "${all}" "^$" read_all "${spec}" "${input}")
check_run(0 "${catalog}" "^$" catalog "${spec}" "${input}")
check_run(0 "${catalog}" "^$" catalog "${spec}" "${input}" --format json)
check_run(0 "${read}" "^$" read "${spec}" "${input}" --selector "{\"index\": 0}")
set(no_key "{\"iris\":\"1.0\",\"code\":\"E-CALL-SELECTOR\",\"class\":\"caller\",\"message\":\"the reader spec declares no instance key to select by\",\"spec_span\":null,\"input_span\":null,\"path\":null,\"instance\":null,\"context\":[]}\n")
check_run(1 "${no_key}" "E-CALL-SELECTOR"
  read "${spec}" "${input}" --selector "{\"key_string\":\"a\"}")

# A selector is for read alone, and has exactly one member of its type; a
# catalog is in json.
check_run(2 "" "unknown option" read_all "${spec}" "${input}" --selector "{\"index\":0}")
check_run(2 "" "unknown option" catalog "${spec}" "${input}" --selector "{\"index\":0}")
check_run(2 "" "unknown option" read "${spec}" "${input}" --format json)
foreach(selector IN ITEMS "{}" "{\"index\":-1}" "{\"index\":9223372036854775808}"
        "{\"index\":0,\"key_int\":1}" "{\"key_int\":1.5}" "{\"key_int\":\"1\"}"
        "{\"key_string\":1}" "{\"key\":1}" "{\"index\":01}" "[0]")
  check_run(2 "" "selector" read "${spec}" "${input}" --selector "${selector}")
endforeach()
check_run(2 "" "repeated option"
  read "${spec}" "${input}" --selector "{\"index\":0}" --selector "{\"index\":0}")
check_run(2 "" "format json or dzn" catalog "${spec}" "${input}" --format xml)

# The operations and options of later tasks are driver misuse, which names
# the task.
check_run(2 "" "v1-035" dzn "${spec}" "${input}")
check_run(2 "" "v1-035" catalog "${spec}" "${input}" --format dzn)
check_run(2 "" "v1-035" read "${spec}" "${input}" --library lib.json)
