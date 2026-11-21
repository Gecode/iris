# Install the build to a prefix, check that the prefix holds the license and
# the pkg-config file, and build and run the consumer through pkg-config.
#
#   cmake -DBUILD_DIR=... -DPREFIX=... -DCONFIG=... -DWORK=... -DSOURCE=...
#         -DLIBDIR=... -DDOCDIR=... -DCXX=... [-DMSVC_FLAGS=ON]
#         [-DCXX_FLAGS=...] [-DLINKER_FLAGS=...] [-DSYSROOT=...] [-DSHARED=ON]
#         -P consumer-install.cmake
#
# LIBDIR and DOCDIR are the build's CMAKE_INSTALL_LIBDIR and
# CMAKE_INSTALL_DOCDIR, relative to the prefix unless absolute. MSVC_FLAGS
# says that the compiler takes MSVC's flags, not GCC's.
#
# The prefix differs from the configured one, so the pkg-config file must
# find the prefix from its own place. Without pkg-config, or with a compiler
# that does not take the flags it prints, the script checks the files and
# skips the build with a message. A static library is linked with
# `pkg-config --static`, which adds Libs.private.
cmake_minimum_required(VERSION 3.28)

foreach(variable IN ITEMS BUILD_DIR PREFIX CONFIG WORK SOURCE LIBDIR DOCDIR CXX)
  if(NOT DEFINED ${variable})
    message(FATAL_ERROR "consumer-install.cmake needs -D${variable}=...")
  endif()
endforeach()

file(REMOVE_RECURSE "${PREFIX}")
execute_process(
  COMMAND "${CMAKE_COMMAND}" --install "${BUILD_DIR}" --prefix "${PREFIX}"
    --config "${CONFIG}"
  RESULT_VARIABLE status)
if(NOT status EQUAL 0)
  message(FATAL_ERROR "installing failed with status ${status}")
endif()

foreach(variable IN ITEMS LIBDIR DOCDIR)
  if(NOT IS_ABSOLUTE "${${variable}}")
    set(${variable} "${PREFIX}/${${variable}}")
  endif()
endforeach()
set(license "${DOCDIR}/LICENSE")
set(pc_dir "${LIBDIR}/pkgconfig")
foreach(file IN ITEMS "${license}" "${pc_dir}/iris.pc")
  if(NOT EXISTS "${file}")
    message(FATAL_ERROR "the install has no ${file}")
  endif()
endforeach()
file(READ "${license}" text)
if(NOT text MATCHES "MIT License")
  message(FATAL_ERROR "${license} is not the MIT License")
endif()
message("The install holds ${license} and ${pc_dir}/iris.pc")

find_program(PKG_CONFIG NAMES pkgconf pkg-config)
if(NOT PKG_CONFIG)
  message("Skipped the pkg-config consumer: no pkg-config or pkgconf on PATH")
  return()
endif()
if(MSVC_FLAGS)
  message("Skipped the pkg-config consumer: it builds with GCC's flags, "
    "which ${CXX} does not take")
  return()
endif()

# Only this prefix, whatever the environment names.
set(ENV{PKG_CONFIG_PATH} "${pc_dir}")
set(ENV{PKG_CONFIG_LIBDIR} "${pc_dir}")
unset(ENV{PKG_CONFIG_SYSROOT_DIR})
set(link_mode "")
if(NOT SHARED)
  set(link_mode --static)
endif()
function(pkg_config result)
  execute_process(COMMAND "${PKG_CONFIG}" ${ARGN} iris
    RESULT_VARIABLE status OUTPUT_VARIABLE output ERROR_VARIABLE errors
    OUTPUT_STRIP_TRAILING_WHITESPACE)
  if(NOT status EQUAL 0)
    message(FATAL_ERROR "${PKG_CONFIG} ${ARGN} iris failed:\n${errors}")
  endif()
  set(${result} "${output}" PARENT_SCOPE)
endfunction()
pkg_config(version --modversion)
pkg_config(cflags --cflags ${link_mode})
pkg_config(libs --libs ${link_mode})
pkg_config(libdir --variable=libdir)
message("${PKG_CONFIG} finds iris ${version}: ${cflags} ${libs}")

# pkg-config escapes the spaces in a variable as a shell would; the result
# is one argument.
separate_arguments(libdir_arguments UNIX_COMMAND "${libdir}")
list(LENGTH libdir_arguments libdir_argument_count)
if(NOT libdir_argument_count EQUAL 1)
  message(FATAL_ERROR "iris.pc names libdir as ${libdir_argument_count} "
    "arguments: ${libdir}")
endif()
set(libdir "${libdir_arguments}")

# The flags must name this prefix, wherever the build configured another.
file(REAL_PATH "${libdir}" libdir)
file(REAL_PATH "${LIBDIR}" expected_libdir)
if(NOT libdir STREQUAL expected_libdir)
  message(FATAL_ERROR "iris.pc names libdir ${libdir}, not ${expected_libdir}")
endif()
if(SHARED AND NOT cflags MATCHES "(^| )-DIRIS_SHARED( |$)")
  message(FATAL_ERROR "iris.pc of a shared library lacks -DIRIS_SHARED: ${cflags}")
endif()
if(NOT SHARED AND cflags MATCHES "IRIS_SHARED")
  message(FATAL_ERROR "iris.pc of a static library defines IRIS_SHARED: ${cflags}")
endif()

separate_arguments(cflags UNIX_COMMAND "${cflags}")
separate_arguments(libs UNIX_COMMAND "${libs}")
separate_arguments(cxx_flags UNIX_COMMAND "${CXX_FLAGS}")
separate_arguments(linker_flags UNIX_COMMAND "${LINKER_FLAGS}")
set(sysroot "")
if(SYSROOT)
  set(sysroot -isysroot "${SYSROOT}")
endif()
# A shared library is found at run time through the rpath.
set(rpath "")
if(SHARED)
  set(rpath "-Wl,-rpath,${libdir}")
endif()
set(executable "${WORK}/pkg-config-consumer")
execute_process(
  COMMAND "${CXX}" ${cxx_flags} ${sysroot} -std=c++23 ${cflags}
    "${SOURCE}" -o "${executable}" ${linker_flags} ${libs} ${rpath}
  RESULT_VARIABLE status)
if(NOT status EQUAL 0)
  message(FATAL_ERROR "building the consumer through pkg-config failed")
endif()
execute_process(COMMAND "${executable}" RESULT_VARIABLE status)
if(NOT status EQUAL 0)
  message(FATAL_ERROR "the consumer built through pkg-config failed")
endif()
message("Built and ran the consumer through pkg-config")
