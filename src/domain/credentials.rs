use std::{error::Error, fmt};

use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum VpnProtocol {
    #[default]
    AnyConnect,
    CiscoSecure,
    Ocserv,
    PanGp,
    PrismaAccess,
    Pulse,
    Ivanti,
    Juniper,
    F5,
    Fortinet,
    Array,
}

impl VpnProtocol {
    pub const ALL: [Self; 11] = [
        Self::AnyConnect,
        Self::CiscoSecure,
        Self::Ocserv,
        Self::PanGp,
        Self::PrismaAccess,
        Self::Pulse,
        Self::Ivanti,
        Self::Juniper,
        Self::F5,
        Self::Fortinet,
        Self::Array,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::AnyConnect => "Cisco AnyConnect / OpenConnect",
            Self::CiscoSecure => "Cisco Secure Client (AnyConnect)",
            Self::Ocserv => "OpenConnect Server (ocserv)",
            Self::PanGp => "Palo Alto Networks GlobalProtect",
            Self::PrismaAccess => "Prisma Access (GlobalProtect)",
            Self::Pulse => "Pulse Secure",
            Self::Ivanti => "Ivanti Connect Secure",
            Self::Juniper => "Juniper Network Connect",
            Self::F5 => "F5 BIG-IP",
            Self::Fortinet => "Fortinet FortiGate",
            Self::Array => "Array Networks AG SSL VPN",
        }
    }

    pub fn openconnect_name(self) -> &'static str {
        match self {
            Self::AnyConnect | Self::CiscoSecure | Self::Ocserv => "anyconnect",
            Self::PanGp | Self::PrismaAccess => "gp",
            Self::Pulse | Self::Ivanti => "pulse",
            Self::Juniper => "nc",
            Self::F5 => "f5",
            Self::Fortinet => "fortinet",
            Self::Array => "array",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServerAddress(String);

impl ServerAddress {
    pub fn parse(value: &str) -> Result<Self, CredentialError> {
        let value = value.trim();

        if value.is_empty() {
            return Err(CredentialError::EmptyServer);
        }

        if !is_safe_server(value) {
            return Err(CredentialError::InvalidServer);
        }

        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Rejects values that OpenConnect would parse as an option (leading `-`) and
/// any character that is not part of a hostname, scheme, port, or portal path.
/// This keeps user input from becoming an argument of a root process.
fn is_safe_server(value: &str) -> bool {
    let starts_with_option_like_char = matches!(value.chars().next(), Some('-' | '/'));
    let has_alphanumeric = value.chars().any(|c| c.is_ascii_alphanumeric());
    let has_only_allowed_characters = value.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, '.' | '-' | ':' | '/' | '[' | ']' | '_' | '%' | '+' | '~')
    });

    !starts_with_option_like_char && has_alphanumeric && has_only_allowed_characters
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Username(String);

impl Username {
    pub fn parse(value: &str) -> Result<Self, CredentialError> {
        let value = value.trim();

        if value.is_empty() {
            Err(CredentialError::EmptyUsername)
        } else {
            Ok(Self(value.to_owned()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Non-secret options that adjust an OpenConnect invocation. All fields are
/// optional; the default produces the plain password flow.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ConnectionOptions {
    auth_group: Option<String>,
    server_cert: Option<String>,
    certificate: Option<String>,
    ssl_key: Option<String>,
}

impl ConnectionOptions {
    /// Builds options from a raw auth-group field. Trims surrounding whitespace
    /// and treats an empty value as "no group". The value is always rendered as
    /// a single `--authgroup=<value>` argument, so it can never become a
    /// separate option.
    pub fn with_auth_group(auth_group: &str) -> Self {
        Self {
            auth_group: trimmed(auth_group),
            ..Self::default()
        }
    }

    /// Adds an optional server-certificate pin. Accepts the forms OpenConnect's
    /// `--servercert` understands (for example `sha256:...` or
    /// `pin-sha256:...`) and renders them as a single `--servercert=<value>`
    /// argument.
    pub fn and_server_cert(mut self, server_cert: &str) -> Self {
        self.server_cert = trimmed(server_cert);
        self
    }

    /// Adds optional client-certificate paths, rendered as
    /// `--certificate=<path>` and `--sslkey=<path>`. Empty values are ignored.
    pub fn and_certificate(mut self, certificate: &str, ssl_key: &str) -> Self {
        self.certificate = trimmed(certificate);
        self.ssl_key = trimmed(ssl_key);
        self
    }

    pub fn auth_group(&self) -> Option<&str> {
        self.auth_group.as_deref()
    }

    pub fn server_cert(&self) -> Option<&str> {
        self.server_cert.as_deref()
    }

    pub fn certificate(&self) -> Option<&str> {
        self.certificate.as_deref()
    }

    pub fn ssl_key(&self) -> Option<&str> {
        self.ssl_key.as_deref()
    }
}

fn trimmed(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

pub struct Credentials {
    server: ServerAddress,
    protocol: VpnProtocol,
    username: Username,
    password: Zeroizing<String>,
    options: ConnectionOptions,
}

impl Credentials {
    pub fn new(
        server: ServerAddress,
        protocol: VpnProtocol,
        username: Username,
        password: Zeroizing<String>,
    ) -> Result<Self, CredentialError> {
        Self::with_options(
            server,
            protocol,
            username,
            password,
            ConnectionOptions::default(),
        )
    }

    pub fn with_options(
        server: ServerAddress,
        protocol: VpnProtocol,
        username: Username,
        password: Zeroizing<String>,
        options: ConnectionOptions,
    ) -> Result<Self, CredentialError> {
        if password.is_empty() {
            return Err(CredentialError::EmptyPassword);
        }

        Ok(Self {
            server,
            protocol,
            username,
            password,
            options,
        })
    }

    pub fn into_parts(
        self,
    ) -> (
        ServerAddress,
        VpnProtocol,
        Username,
        Zeroizing<String>,
        ConnectionOptions,
    ) {
        (
            self.server,
            self.protocol,
            self.username,
            self.password,
            self.options,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialError {
    EmptyServer,
    InvalidServer,
    EmptyUsername,
    EmptyPassword,
}

impl fmt::Display for CredentialError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::EmptyServer => "Informe o servidor VPN.",
            Self::InvalidServer => "Informe um servidor VPN sem espaços.",
            Self::EmptyUsername => "Informe o usuário.",
            Self::EmptyPassword => "Informe a senha.",
        };
        formatter.write_str(message)
    }
}

impl Error for CredentialError {}
