use std::fmt::Display;
use std::fmt;

#[derive(Debug)]
pub enum NotificationError {
    DatabaseError,
    IoError,
    ConfigError,
    UnknownError,
    Internal,
    InvalidEvent,
}

impl Display for NotificationError{
 fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({})", self)
    }
}