// Upstream: PROJ/src/networkfilemanager.cpp

//! Grid files on a server.
//!
//! [`RemoteFiles`] opens them through a [`NetworkClient`], and keeps the parts that were
//! read. With the feature `network`, [`HttpClient`] is such a client.

mod cache;
mod client;
#[cfg(feature = "network")]
mod http;
mod remote;

pub use client::{NetworkClient, NetworkError, RemoteHandle};
#[cfg(feature = "network")]
pub use http::{HttpClient, HttpClientBuilder};
pub use remote::{RemoteFile, RemoteFiles, properties_of};
