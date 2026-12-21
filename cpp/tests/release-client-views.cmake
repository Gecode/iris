# Generate the views of the release client in release-client/ fresh with
# `iris gen --lang cpp` through the CLI in rust/: jobshop.hpp and suite.hpp
# from its reader specs with Gecode's limits as a library declaration, and
# qaplib.hpp and wcnf.hpp from the format library. Copy the specs and
# inputs beside them, and require that the views and the client use the
# data API alone: no builder and nothing of `detail`.
#
#   cmake -DCARGO=... -DREPOSITORY=... -DWORK=... -P release-client-views.cmake
cmake_minimum_required(VERSION 3.28)

foreach(variable IN ITEMS CARGO REPOSITORY WORK)
  if(NOT DEFINED ${variable})
    message(FATAL_ERROR "release-client-views.cmake needs -D${variable}=...")
  endif()
endforeach()

file(REAL_PATH "${REPOSITORY}" REPOSITORY)
set(client "${REPOSITORY}/cpp/tests/release-client")
file(REMOVE_RECURSE "${WORK}/views" "${WORK}/specs")
file(MAKE_DIRECTORY "${WORK}/views")
file(COPY "${client}/specs/" DESTINATION "${WORK}/specs")
file(COPY "${REPOSITORY}/formats/qaplib/qaplib.iris"
  "${REPOSITORY}/formats/wcnf/wcnf.iris" DESTINATION "${WORK}/specs")

foreach(view IN ITEMS jobshop suite qaplib wcnf)
  if(view MATCHES "^(jobshop|suite)$")
    set(options --library "${WORK}/specs/gecode.iris-library")
  else()
    set(options)
  endif()
  execute_process(
    COMMAND "${CARGO}" run --quiet --locked
      --manifest-path "${REPOSITORY}/rust/Cargo.toml"
      -p gecode-iris-cli --bin iris --
      gen --lang cpp ${options} "${WORK}/specs/${view}.iris"
    OUTPUT_FILE "${WORK}/views/${view}.hpp"
    ERROR_VARIABLE errors
    RESULT_VARIABLE status)
  if(NOT status EQUAL 0)
    message(FATAL_ERROR "iris gen --lang cpp ${view}.iris exited with ${status}:\n${errors}")
  endif()
  # A view includes <iris/handle.hpp> and standard headers alone
  file(STRINGS "${WORK}/views/${view}.hpp" includes REGEX "^#include")
  if(NOT includes MATCHES "^#include <iris/handle.hpp>(;#include <[a-z_]+>)*$")
    message(FATAL_ERROR "the view ${view}.hpp includes more than handles:\n${includes}")
  endif()
endforeach()

file(READ "${client}/main.cpp" source)
foreach(internal IN ITEMS "iris/build.hpp" "detail::" "iris::build")
  string(FIND "${source}" "${internal}" found)
  if(NOT found EQUAL -1)
    message(FATAL_ERROR "the release client uses ${internal}, outside the data API")
  endif()
endforeach()
message("Generated the views of the release client in ${WORK}/views")
