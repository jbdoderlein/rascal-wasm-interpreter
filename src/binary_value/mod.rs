//! Read and write the Vallang binary value format used by ValueIO.

mod decode;
mod encode;
mod relocate;
mod wire;

pub(crate) use decode::decode;
pub(crate) use encode::encode;
pub use relocate::relocate_library_model;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Error {
    Format(&'static str),
    Unsupported(&'static str),
    Limit,
    Interrupted,
}
