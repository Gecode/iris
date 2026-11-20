#pragma once

/**
 * @file
 * The macros that mark the library's interface, which a shared library
 * exports while it hides everything else
 *
 * CMake defines IRIS_BUILDING while it compiles the shared library, and gives
 * every user of the shared library IRIS_SHARED through the target iris::iris.
 * A build without CMake defines them the same way. The static library needs
 * neither.
 *
 * IRIS_API goes on functions that the library defines, never on a whole
 * class: on Windows a class-level export also exports the standard-library
 * members and bases of the class and warns about them (C4251, C4275) in
 * every user. A public header must not add data, or a function-local static
 * in inline code, as the library and each user would then have a copy.
 */

#if defined(_WIN32) || defined(__CYGWIN__)
#if defined(IRIS_BUILDING)
#define IRIS_API __declspec(dllexport)
#elif defined(IRIS_SHARED)
#define IRIS_API __declspec(dllimport)
#else
#define IRIS_API
#endif
// Windows matches a thrown type by its name, so it needs no export.
#define IRIS_EXCEPTION
#else
/// Marks a function that the library defines for code outside it
#define IRIS_API __attribute__((visibility("default")))
/// Marks a class whose objects the library throws, so that its type
/// information is shared and `catch` matches it outside the library
#define IRIS_EXCEPTION __attribute__((visibility("default")))
#endif
