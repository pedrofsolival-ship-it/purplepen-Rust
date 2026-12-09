//! The .NET exceptions that the graphics base raises, as error values.

use std::fmt;

/// Defines an exception type with a message, `Display` and `Error`.
macro_rules! exception {
    ($(#[$doc:meta] $name:ident),*) => {$(
        #[$doc]
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name {
            /// The message of the exception.
            pub message: String,
        }

        impl $name {
            /// Creates the exception with a message.
            pub fn new(message: impl Into<String>) -> $name {
                $name { message: message.into() }
            }
        }

        impl fmt::Display for $name {
            /// Writes the message.
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.message)
            }
        }

        impl std::error::Error for $name {}
    )*};
}

exception!(
    /// `MapUsageException` of the map model: a path or other map object was built or used with invalid arguments.
    MapUsageException,
    /// `System.InvalidOperationException`, for example inverting a matrix that has no inverse.
    InvalidOperationException,
    /// A general `System.Exception` raised by the matrix arithmetic of `MatrixUtil`.
    GeneralException
);
