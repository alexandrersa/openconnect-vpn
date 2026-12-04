mod connection;
mod credentials;

pub use connection::{ConnectionState, PrimaryAction, primary_action_for};
pub use credentials::{
    ConnectionOptions, CredentialError, Credentials, ServerAddress, Username, VpnProtocol,
};
