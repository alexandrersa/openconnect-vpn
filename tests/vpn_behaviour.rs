use openconnect_vpn_gui::{
    domain::{
        ConnectionOptions, ConnectionState, PrimaryAction, ServerAddress, Username, VpnProtocol,
        primary_action_for,
    },
    infrastructure::openconnect_support::{command_error, openconnect_args, openconnect_args_with},
};

#[test]
fn given_server_without_spaces_when_validating_then_it_is_accepted() {
    assert!(ServerAddress::parse("vpn.example.org").is_ok());
    assert!(ServerAddress::parse("vpn.example.org/portal").is_ok());
}

#[test]
fn given_empty_or_spaced_server_when_validating_then_it_is_rejected() {
    for value in ["", "   ", "vpn example org"] {
        assert!(
            ServerAddress::parse(value).is_err(),
            "{value:?} deveria ser rejeitado"
        );
    }
}

#[test]
fn given_server_that_looks_like_an_option_when_validating_then_it_is_rejected() {
    for value in ["--script=/tmp/evil", "-vpn.example.org", "--user=root"] {
        assert!(
            ServerAddress::parse(value).is_err(),
            "{value:?} deveria ser rejeitado"
        );
    }
}

#[test]
fn given_server_with_control_or_shell_characters_when_validating_then_it_is_rejected() {
    for value in [
        "vpn;rm -rf /",
        "vpn|cat",
        "vpn$(id)",
        "vpn`id`",
        "vpn\n.example.org",
    ] {
        assert!(
            ServerAddress::parse(value).is_err(),
            "{value:?} deveria ser rejeitado"
        );
    }
}

#[test]
fn given_server_with_dash_in_the_middle_when_validating_then_it_is_accepted() {
    assert!(ServerAddress::parse("my-vpn.example.org").is_ok());
}

#[test]
fn given_server_with_port_or_scheme_when_validating_then_it_is_accepted() {
    assert!(ServerAddress::parse("vpn.example.org:443").is_ok());
    assert!(ServerAddress::parse("https://vpn.example.org/portal").is_ok());
}

#[test]
fn given_non_empty_username_when_validating_then_it_is_accepted() {
    assert!(Username::parse("alice").is_ok());
    assert!(Username::parse("user@example.org").is_ok());
}

#[test]
fn given_connection_state_when_deciding_primary_action_then_action_matches_status() {
    assert_eq!(
        primary_action_for(ConnectionState::Disconnected, false),
        Some(PrimaryAction::Connect)
    );
    assert_eq!(
        primary_action_for(ConnectionState::Error, false),
        Some(PrimaryAction::Connect)
    );
    assert_eq!(
        primary_action_for(ConnectionState::Connected, false),
        Some(PrimaryAction::Disconnect)
    );
    assert_eq!(primary_action_for(ConnectionState::Connecting, false), None);
    assert_eq!(
        primary_action_for(ConnectionState::Disconnecting, false),
        None
    );
    assert_eq!(
        primary_action_for(ConnectionState::Disconnected, true),
        None
    );
}

#[test]
fn given_openconnect_command_when_building_args_then_server_protocol_and_stdin_are_used() {
    let args = openconnect_args("vpn.example.org", VpnProtocol::PanGp, "alice");

    assert!(args.iter().any(|arg| arg == "--protocol=gp"));
    assert!(args.iter().any(|arg| arg == "vpn.example.org"));
    assert!(args.iter().any(|arg| arg == "alice"));
    assert!(args.iter().any(|arg| arg == "--passwd-on-stdin"));
    assert!(args.iter().any(|arg| arg == "--non-inter"));
    assert!(!args.iter().any(|arg| arg == "--background"));
    assert!(!args.iter().any(|arg| arg == "--pid-file"));
}

#[test]
fn given_provider_profiles_when_building_args_then_each_uses_its_supported_protocol() {
    let expected_protocols = [
        (VpnProtocol::CiscoSecure, "anyconnect"),
        (VpnProtocol::Ocserv, "anyconnect"),
        (VpnProtocol::PrismaAccess, "gp"),
        (VpnProtocol::Ivanti, "pulse"),
    ];

    for (profile, openconnect_protocol) in expected_protocols {
        let args = openconnect_args("vpn.example.org", profile, "alice");
        assert!(
            args.iter()
                .any(|arg| arg == &format!("--protocol={openconnect_protocol}")),
            "{profile:?} deveria usar {openconnect_protocol}"
        );
    }
}

#[test]
fn given_all_supported_protocols_when_building_args_then_each_has_an_openconnect_name() {
    for protocol in VpnProtocol::ALL {
        let args = openconnect_args("vpn.example.org", protocol, "alice");
        assert!(
            args.iter()
                .any(|arg| arg == &format!("--protocol={}", protocol.openconnect_name())),
            "{protocol:?} deveria gerar argumento de protocolo"
        );
    }
}

#[test]
fn given_auth_group_when_building_args_then_authgroup_argument_is_included() {
    let options = ConnectionOptions::with_auth_group("staff");
    let args = openconnect_args_with(
        "vpn.example.org",
        VpnProtocol::AnyConnect,
        "alice",
        &options,
    );

    assert!(args.iter().any(|arg| arg == "--authgroup=staff"));
}

#[test]
fn given_blank_auth_group_when_building_args_then_no_authgroup_argument_is_added() {
    let options = ConnectionOptions::with_auth_group("   ");
    let args = openconnect_args_with(
        "vpn.example.org",
        VpnProtocol::AnyConnect,
        "alice",
        &options,
    );

    assert!(!args.iter().any(|arg| arg.starts_with("--authgroup=")));
}

#[test]
fn given_auth_group_that_looks_like_an_option_when_building_args_then_it_stays_one_argument() {
    let options = ConnectionOptions::with_auth_group("--script=/tmp/evil");
    let args = openconnect_args_with(
        "vpn.example.org",
        VpnProtocol::AnyConnect,
        "alice",
        &options,
    );

    assert!(
        args.iter()
            .any(|arg| arg == "--authgroup=--script=/tmp/evil")
    );
    assert!(!args.iter().any(|arg| arg == "--script=/tmp/evil"));
}

#[test]
fn given_server_cert_pin_when_building_args_then_servercert_argument_is_included() {
    let options = ConnectionOptions::with_auth_group("").and_server_cert("sha256:abc123");
    let args = openconnect_args_with(
        "vpn.example.org",
        VpnProtocol::AnyConnect,
        "alice",
        &options,
    );

    assert!(args.iter().any(|arg| arg == "--servercert=sha256:abc123"));
    assert!(!args.iter().any(|arg| arg.starts_with("--authgroup=")));
}

#[test]
fn given_blank_server_cert_pin_when_building_args_then_no_servercert_argument_is_added() {
    let options = ConnectionOptions::with_auth_group("").and_server_cert("   ");
    let args = openconnect_args_with(
        "vpn.example.org",
        VpnProtocol::AnyConnect,
        "alice",
        &options,
    );

    assert!(!args.iter().any(|arg| arg.starts_with("--servercert=")));
}

#[test]
fn given_client_certificate_when_building_args_then_certificate_and_key_are_included() {
    let options = ConnectionOptions::with_auth_group("")
        .and_certificate("/etc/vpn/client.pem", "/etc/vpn/client.key");
    let args = openconnect_args_with(
        "vpn.example.org",
        VpnProtocol::AnyConnect,
        "alice",
        &options,
    );

    assert!(
        args.iter()
            .any(|arg| arg == "--certificate=/etc/vpn/client.pem")
    );
    assert!(args.iter().any(|arg| arg == "--sslkey=/etc/vpn/client.key"));
}

#[test]
fn given_blank_client_certificate_when_building_args_then_no_certificate_argument_is_added() {
    let options = ConnectionOptions::with_auth_group("").and_certificate("  ", "");
    let args = openconnect_args_with(
        "vpn.example.org",
        VpnProtocol::AnyConnect,
        "alice",
        &options,
    );

    assert!(!args.iter().any(|arg| arg.starts_with("--certificate=")));
    assert!(!args.iter().any(|arg| arg.starts_with("--sslkey=")));
}

#[test]
fn given_noisy_command_output_when_formatting_error_then_message_is_human_sized() {
    let stderr = b"falha\nna\tconexao";
    assert_eq!(
        command_error("Erro", stderr, b"stdout"),
        "Erro: falha na conexao"
    );

    let long_error = vec![b'x'; 400];
    assert_eq!(command_error("Erro", &long_error, b"").chars().count(), 306);
}
