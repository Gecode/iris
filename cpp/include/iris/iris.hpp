#pragma once

/**
 * \mainpage C++ API reference
 *
 * The public API of the C++ library, which reads Iris 1.0.
 * `#include <iris/iris.hpp>` declares all of it, in the namespace iris.
 *
 * - iris::Spec prepares a reader spec, with the constants of each
 *   iris::Library, and reads input with it: the record of one instance,
 *   which an iris::Selector picks by index or iris::InstanceKey, the
 *   iris::Instances of all of them, or a iris::Catalog of their indices,
 *   keys and rejections. iris::ReadOptions sets the caller's limits of a
 *   read.
 * - iris::Data owns the record a read produces. iris::Value views one of its
 *   values without copying it, iris::Projection the values a field path
 *   selects through arrays, and iris::Schema their shape.
 *   iris::AccessError reports misuse of these views. Data, Instances and
 *   Catalog render their canonical JSON documents.
 * - iris::narrow() converts integers of the data to a narrower host type,
 *   and iris::NarrowingError reports one that does not fit, with its path
 *   when it was narrowed through a handle.
 * - iris::Error is a language error, with an iris::ErrorCode, the
 *   iris::Span of the reader spec and of the input it concerns, and the
 *   iris::Path of the value, and its canonical JSON document.
 *   iris::ResourceStop stops a read that exceeds the implementation's
 *   maximum of work or the caller's.
 * - iris::Params holds the parameters of a read, set by name or through a
 *   handle.
 * - iris::Field is a typed handle to a field of a result, which
 *   iris::Data::get() reads as a host type: generated views write handles
 *   out as constants. `<iris/build.hpp>`, which this header leaves out,
 *   builds reader specs in C++ and returns handles for what they read.
 */

#include <iris/data.hpp>
#include <iris/error.hpp>
#include <iris/handle.hpp>
#include <iris/instances.hpp>
#include <iris/library.hpp>
#include <iris/narrow.hpp>
#include <iris/params.hpp>
#include <iris/spec.hpp>

/// The C++ implementation of Iris
namespace iris {}
