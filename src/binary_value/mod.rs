//! Read and write the Vallang binary value format used by ValueIO.

mod decode;
mod encode;
mod wire;

pub(crate) use decode::decode;
pub(crate) use encode::encode;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Error {
    Format(&'static str),
    Unsupported(&'static str),
    Limit,
    Interrupted,
}
