//! Brum layout: page geometry (margins and columns), fitting an image to its frame, a base64 reader for
//! images sent as text, and IDML read and write. It works on the document and has no UI; the commands
//! that edit pages, masters and stories are in the engine (`layout.*`).
//!
//! Written for Brum from scratch from the open IDML specification (`docs/idml-spec.md`); nothing was
//! taken from DesignCraft or any other product.
#![forbid(unsafe_code)]
#![doc(test(attr(forbid(unsafe_code))))]

pub mod base64;
pub mod fit;
pub mod geometry;
pub mod idml;
