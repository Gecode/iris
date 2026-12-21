#!/usr/bin/env bash
# Builds and installs a C++ release archive as a project of its own, checks
# that the install holds the license and iris.pc, then builds and runs
# cpp/tests/consumer against the installed copy, through pkg-config when it
# is found, and through FetchContent of the archive,
# cpp/tests/jobshop-consumer against the installed static library, and the
# ports of Gecode's examples in cpp/tests/gecode_examples against the
# installed copy, with the cases of formats/ in this checkout. See
# scripts/README.md.
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
  printf 'Usage: %s ARCHIVE [WORKDIR]\n' "$0" >&2
  exit 2
fi
archive=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
repo_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
consumer="$repo_dir/cpp/tests/consumer"
jobshop_consumer="$repo_dir/cpp/tests/jobshop-consumer"
gecode_examples="$repo_dir/cpp/tests/gecode_examples"
consumer_install="$repo_dir/cpp/tests/consumer-install.cmake"

name=$(basename "$archive" .tar.gz)
if [[ "$name" != iris-cpp-* || "$archive" != *.tar.gz ]]; then
  printf 'check-cpp-dist: %s is not named iris-cpp-VERSION.tar.gz\n' "$archive" >&2
  exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
  hash=$(sha256sum "$archive" | cut -d ' ' -f 1)
else
  hash=$(shasum -a 256 "$archive" | cut -d ' ' -f 1)
fi
if [[ -f "$archive.sha256" ]]; then
  read -r recorded file <"$archive.sha256"
  if [[ "$recorded" != "$hash" || "$file" != "$name.tar.gz" ]]; then
    printf 'check-cpp-dist: %s does not match the archive\n' "$archive.sha256" >&2
    exit 1
  fi
fi

if [[ $# -eq 2 ]]; then
  work=$2
  mkdir -p "$work"
else
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
fi
work=$(cd "$work" && pwd)
rm -rf "$work/src" "$work/build" "$work/prefix" "$work/pkg-config" "$work/find-package" \
  "$work/fetch-content" "$work/jobshop-consumer" "$work/gecode-examples"
mkdir "$work/src"

# One top-level directory, named after the archive.
tar -xzf "$archive" -C "$work/src"
top=$(ls -A "$work/src")
if [[ "$top" != "$name" ]]; then
  printf 'check-cpp-dist: the archive holds %s, not one directory %s\n' \
    "$(echo "$top" | tr '\n' ' ')" "$name" >&2
  exit 1
fi

set -x
# The install directories are given, so that the checks below know them.
cmake -S "$work/src/$name" -B "$work/build" -G Ninja \
  -DCMAKE_BUILD_TYPE=Release -DCMAKE_COMPILE_WARNING_AS_ERROR=ON \
  -DCMAKE_INSTALL_LIBDIR=lib -DCMAKE_INSTALL_DOCDIR=share/doc/iris
cmake --build "$work/build"
cxx=$(sed -n 's/^CMAKE_CXX_COMPILER:[A-Z]*=//p' "$work/build/CMakeCache.txt")
sysroot=$(sed -n 's/^CMAKE_OSX_SYSROOT:[A-Z]*=//p' "$work/build/CMakeCache.txt")
# Installs to the prefix, checks the license and iris.pc there, and builds
# and runs the consumer through pkg-config, or says that it skips that.
mkdir "$work/pkg-config"
cmake "-DBUILD_DIR=$work/build" "-DPREFIX=$work/prefix" -DCONFIG=Release \
  "-DWORK=$work/pkg-config" "-DSOURCE=$consumer/main.cpp" -DLIBDIR=lib \
  -DDOCDIR=share/doc/iris "-DCXX=$cxx" "-DSYSROOT=$sysroot" -DSHARED=OFF \
  -P "$consumer_install"

cmake -S "$consumer" -B "$work/find-package" -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_COMPILE_WARNING_AS_ERROR=ON "-DCMAKE_PREFIX_PATH=$work/prefix"
cmake --build "$work/find-package"
"$work/find-package/consumer"

cmake -S "$jobshop_consumer" -B "$work/jobshop-consumer" -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_COMPILE_WARNING_AS_ERROR=ON "-DCMAKE_PREFIX_PATH=$work/prefix" \
  -DIRIS_EXPECTED_LINKAGE=STATIC
cmake --build "$work/jobshop-consumer"
"$work/jobshop-consumer/jobshop-consumer"

cmake -S "$gecode_examples" -B "$work/gecode-examples" -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_COMPILE_WARNING_AS_ERROR=ON "-DCMAKE_PREFIX_PATH=$work/prefix" \
  "-DIRIS_REPOSITORY=$repo_dir"
cmake --build "$work/gecode-examples"
ctest --test-dir "$work/gecode-examples" --output-on-failure

cmake -S "$consumer" -B "$work/fetch-content" -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_COMPILE_WARNING_AS_ERROR=ON "-DIRIS_URL=file://$archive" "-DIRIS_URL_SHA256=$hash"
cmake --build "$work/fetch-content"
"$work/fetch-content/consumer"
