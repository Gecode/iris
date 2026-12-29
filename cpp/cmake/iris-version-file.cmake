# Write the version file of the package for VERSION. Within 0.x it accepts a
# request for the same minor version only, as every 0.x minor version may
# break the interface. From 1.0 it accepts a request for any earlier minor
# version of the same major version, as the interface then stays compatible.
include(CMakePackageConfigHelpers)
function(iris_write_version_file file version)
  if(version VERSION_LESS 1.0)
    set(compatibility SameMinorVersion)
  else()
    set(compatibility SameMajorVersion)
  endif()
  write_basic_package_version_file("${file}"
    VERSION "${version}"
    COMPATIBILITY ${compatibility})
endfunction()
