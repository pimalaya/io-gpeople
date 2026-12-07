//! # Google People client error
//!
//! [`GpeopleClientError`], what every method of the client surfaces fails
//! with: a People exchange, or the implementor's own transport.

use core::fmt;

use alloc::boxed::Box;

use io_http::coroutine::{HttpSendError, http_send_error};

use crate::v1::send::GpeopleSendError;

/// Errors returned by the client surfaces.
#[derive(Debug)]
pub enum GpeopleClientError {
    /// A People exchange failed.
    Send(GpeopleSendError),
    /// The implementor's own transport failed.
    ///
    /// [`GpeopleClientStd`] answers its network failures to the
    /// coroutine, so they come back in its error; this variant is for
    /// failures outside any coroutine, such as a JNI upcall or a
    /// runtime-specific socket error.
    ///
    /// [`GpeopleClientStd`]: crate::v1::client::std::GpeopleClientStd
    Transport(Box<dyn core::error::Error + Send + Sync>),
}

impl GpeopleClientError {
    /// The HTTP exchange failure this error comes from, if any, whatever
    /// the method: the connection could not be opened
    /// ([`HttpSendError::Connect`], no byte of the request written), was
    /// lost or interrupted once the exchange started
    /// ([`HttpSendError::Net`]), or the response could not be read
    /// ([`HttpSendError::Send`]).
    ///
    /// `None` for a failure of the People API's own: a status, a
    /// redirect, a response that does not parse, an argument refused; and
    /// `None` for a request refused before any byte of it was sent
    /// ([`HttpSendError::is_refused`]), which fails the same way when sent
    /// again.
    ///
    /// It walks the source chain with io-http's [`http_send_error`], so
    /// that a caller tells a network failure from a refusal without
    /// matching every method's error.
    pub fn http_send_error(&self) -> Option<&HttpSendError> {
        match self {
            Self::Transport(err) => http_send_error(err.as_ref()),
            err => http_send_error(err),
        }
    }
}

impl fmt::Display for GpeopleClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Send(err) => fmt::Display::fmt(err, f),
            Self::Transport(err) => fmt::Display::fmt(err, f),
        }
    }
}

impl core::error::Error for GpeopleClientError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Send(err) => err.source(),
            Self::Transport(err) => err.source(),
        }
    }
}

impl From<GpeopleSendError> for GpeopleClientError {
    fn from(err: GpeopleSendError) -> Self {
        Self::Send(err)
    }
}
