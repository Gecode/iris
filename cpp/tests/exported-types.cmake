# Fail unless the shared library LIBRARY exports the type information of
# every exception the library throws, as NM lists the dynamic symbols.
execute_process(COMMAND "${NM}" -D --defined-only "${LIBRARY}"
  OUTPUT_VARIABLE symbols
  RESULT_VARIABLE status)
if(NOT status EQUAL 0)
  message(FATAL_ERROR "${NM} failed on ${LIBRARY} with ${status}")
endif()
foreach(type IN ITEMS
    _ZTIN4iris5ErrorE
    _ZTIN4iris11AccessErrorE
    _ZTIN4iris14NarrowingErrorE
    _ZTIN4iris12ResourceStopE)
  if(NOT symbols MATCHES " ${type}\n")
    message(SEND_ERROR "${LIBRARY} does not export ${type}")
  endif()
endforeach()
