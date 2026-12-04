mod openconnect;
pub mod platform;

pub use openconnect::{DoctorReport, OpenConnectBackend};

pub mod openconnect_support {
    pub use super::openconnect::{command_error, openconnect_args, openconnect_args_with};
}
