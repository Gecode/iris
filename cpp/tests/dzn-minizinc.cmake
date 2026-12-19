# Load the driver's dzn of draft cases into small MiniZinc models: offsets
# around an empty middle job and of the opening job shop, a simple choice,
# exact bigints and floats with exponents. A name collision fails before any
# text exists to load.
#
#   cmake -DDRIVER=... -DMINIZINC=... -DREPOSITORY=... -DWORK=...
#         -P dzn-minizinc.cmake
cmake_minimum_required(VERSION 3.28)

foreach(variable IN ITEMS DRIVER MINIZINC REPOSITORY WORK)
  if(NOT DEFINED ${variable})
    message(FATAL_ERROR "dzn-minizinc.cmake needs -D${variable}=...")
  endif()
endforeach()
file(MAKE_DIRECTORY "${WORK}")
set(cases "${REPOSITORY}/conformance/cases/1.0/spec-examples")

execute_process(COMMAND "${MINIZINC}" --version
  RESULT_VARIABLE status OUTPUT_VARIABLE version)
if(NOT status EQUAL 0 OR NOT version MATCHES "version 2\\.11")
  message(FATAL_ERROR "MINIZINC names no MiniZinc 2.11: ${version}")
endif()

# Write the driver's dzn of `spec` and `input` to `dzn`
function(export spec input dzn)
  execute_process(COMMAND "${DRIVER}" dzn "${spec}" "${input}"
    RESULT_VARIABLE status OUTPUT_VARIABLE output ERROR_VARIABLE errors)
  if(NOT status EQUAL 0)
    message(FATAL_ERROR "dzn ${spec}: status ${status}, ${output}${errors}")
  endif()
  file(WRITE "${dzn}" "${output}")
endfunction()

# Fail unless MiniZinc prints `expected` for the model `model` with the data
# of case `case`
function(check_case case model expected)
  export("${cases}/${case}/spec.iris" "${cases}/${case}/input.bin"
    "${WORK}/${case}.dzn")
  file(WRITE "${WORK}/${case}.mzn" "${model}")
  execute_process(
    COMMAND "${MINIZINC}" "${WORK}/${case}.mzn" "${WORK}/${case}.dzn"
    RESULT_VARIABLE status OUTPUT_VARIABLE output ERROR_VARIABLE errors)
  if(NOT status EQUAL 0 OR NOT output STREQUAL expected)
    message(FATAL_ERROR
      "${case}: status ${status}, printed '${output}', not '${expected}'\n${errors}")
  endif()
endfunction()

# The pairs of each job, from the shared offsets
set(pairs [=[array[int] of int: jobs_steps_offsets;
array[int] of int: jobs_steps_machine;
array[int] of int: jobs_steps_duration;
int: jobs = length(jobs_steps_offsets) - 1;
solve satisfy;
output ["job \(j):" ++ concat([" (\(jobs_steps_machine[s]),\(jobs_steps_duration[s]))"
  | s in jobs_steps_offsets[j] + 1..jobs_steps_offsets[j + 1]]) ++ "\n" | j in 1..jobs];
]=])
check_case(cases--empty-middle-offsets "${pairs}"
  "job 1: (0,4) (1,3)\njob 2:\njob 3: (1,9)\n----------\n")
check_case(cases--opening-offsets "int: n;\narray[int] of int: jobs_m;\n${pairs}"
  "job 1: (0,4) (1,3)\njob 2:\n----------\n")

check_case(cases--simple-choice-dzn [=[array[int] of record(string: tag, opt int: x, opt string: name): items;
solve satisfy;
output ["\(items[i].tag) \(items[i].x) \(items[i].name)\n" | i in index_set(items)];
]=] "\"number\" 3 <>\n----------\n")

# Bigints keep their exact digits as strings
check_case(cases--bigint-dzn [=[array[int] of string: numbers;
array[int] of string: terms;
string: total;
solve satisfy;
output ["\(numbers) \(terms) \(total)\n"];
]=] "[\"0\", \"0\", \"-7\"] [] \"0\"\n----------\n")

# A float with an exponent keeps a point and a fractional digit, and loads
# as the same float; a negative zero keeps its sign
check_case(cases--float-negative-zero-dzn [=[float: x;
solve satisfy;
output ["\(x) \(x = 0.0)\n"];
]=] "-0.0 true\n----------\n")
file(MAKE_DIRECTORY "${WORK}/cases--floats")
file(WRITE "${WORK}/cases--floats/spec.iris" "x: float\nys: [2] float\n")
file(WRITE "${WORK}/cases--floats/input.bin" "1e300 -1e-5 2.5\n")
set(cases "${WORK}")
check_case(cases--floats [=[float: x;
array[int] of float: ys;
solve satisfy;
output ["\(x = 1.0e300) \(ys[1] = -1.0e-5) \(ys[2])\n"];
]=] "true true 2.5\n----------\n")

# A collision is an error document, with no dzn before it
set(collision "${REPOSITORY}/conformance/cases/1.0/spec-examples/errors--error-export-name")
execute_process(
  COMMAND "${DRIVER}" dzn "${collision}/spec.iris" "${collision}/input.bin"
  RESULT_VARIABLE status OUTPUT_VARIABLE output ERROR_VARIABLE errors)
if(NOT status EQUAL 1 OR NOT output MATCHES "^{\"iris\":\"1.0\",\"code\":\"E-EXPORT-NAME\"")
  message(FATAL_ERROR "a collision: status ${status}, ${output}${errors}")
endif()
