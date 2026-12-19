//! A file that cannot be read is reported with its path, and the operating
//! system's error is kept unchanged.

use gecode_iris_core::{Failure, HostError, Params, Spec};
use std::{
    error::Error as _,
    io,
    path::{Path, PathBuf},
};

fn spec() -> Spec {
    Spec::parse(b"n: int\n", "spec.iris").unwrap()
}

/// The path and error of a file failure.
fn file_error(failure: &Failure) -> (&Path, &io::Error) {
    match failure {
        Failure::Host(HostError::File { path, error }) => (path, error),
        other => panic!("expected a file failure, got {other:?}"),
    }
}

fn missing() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("no-such-input.txt")
}

/// A directory cannot be read as a file on any platform.
fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn check(path: &Path, failure: Failure) {
    let shown = failure.to_string();
    assert!(
        shown.starts_with(&format!("{}: ", path.display())),
        "{shown:?} does not name {}",
        path.display()
    );
    let (named, error) = file_error(&failure);
    assert_eq!(named, path);
    assert!(error.raw_os_error().is_some(), "{error:?}");
    let Failure::Host(host) = &failure else {
        unreachable!()
    };
    let source = host.source().and_then(|s| s.downcast_ref::<io::Error>());
    assert_eq!(
        source.and_then(io::Error::raw_os_error),
        error.raw_os_error()
    );
}

#[test]
fn read_path_names_a_missing_file() {
    let path = missing();
    let failure = spec().read_path(&path, &Params::new()).unwrap_err();
    assert!(
        matches!(&failure, Failure::Host(HostError::File { error, .. }) if error.kind() == io::ErrorKind::NotFound)
    );
    check(&path, failure);
}

#[test]
fn catalog_path_names_a_missing_file() {
    let path = missing();
    check(
        &path,
        spec().catalog_path(&path, &Params::new()).unwrap_err(),
    );
}

#[test]
fn read_path_names_a_directory() {
    let path = directory();
    check(&path, spec().read_path(&path, &Params::new()).unwrap_err());
}

#[test]
fn catalog_path_names_a_directory() {
    let path = directory();
    check(
        &path,
        spec().catalog_path(&path, &Params::new()).unwrap_err(),
    );
}

#[test]
fn read_all_path_names_a_missing_file() {
    let path = missing();
    check(
        &path,
        spec().read_all_path(&path, &Params::new()).unwrap_err(),
    );
}
