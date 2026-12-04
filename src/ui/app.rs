use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use eframe::{App, Frame, egui};
use zeroize::Zeroizing;

use crate::{
    application::{SessionStatus, VpnBackend, VpnBackendError, VpnBackendResult, VpnSession},
    domain::{
        ConnectionOptions, ConnectionState, CredentialError, Credentials, PrimaryAction,
        ServerAddress, Username, VpnProtocol, primary_action_for,
    },
    i18n::Language,
    ui::{
        colors::{Palette, palette_for},
        theme::{FORM_WIDTH, app_theme, configure_fonts},
        widgets::{draw_status, field_error, primary_button, section_label},
    },
};

const POLL_INTERVAL: Duration = Duration::from_secs(1);

enum WorkerMessage {
    Connected(VpnBackendResult<Box<dyn VpnSession>>),
    Disconnected(VpnBackendResult<()>),
}

#[derive(Clone, Copy)]
enum StatusMessage {
    AlreadyConnected,
    EnterCredentials,
    AuthorizeOperation,
    NoConnection,
    InvalidStateFile,
    ClosingTunnel,
    ConnectionVerified,
    ConnectionUnverified,
    VpnDisconnected,
    OperationInterrupted,
    ConnectionEnded,
}

enum StatusDetail {
    Message(StatusMessage),
    CredentialError(CredentialError),
    BackendError(VpnBackendError),
}

pub struct VpnApp {
    backend: Arc<dyn VpnBackend>,
    server: String,
    protocol: VpnProtocol,
    auth_group: String,
    server_cert: String,
    certificate: String,
    ssl_key: String,
    username: String,
    password: Zeroizing<String>,
    show_password: bool,
    language: Language,
    cjk_fonts_loaded: bool,
    state: ConnectionState,
    detail: StatusDetail,
    worker: Option<Receiver<WorkerMessage>>,
    active_session: Option<Box<dyn VpnSession>>,
    last_poll: Instant,
    action_button_rect: Option<egui::Rect>,
}

impl VpnApp {
    pub fn new(backend: Arc<dyn VpnBackend>) -> Self {
        let connected = backend.is_connected();
        Self {
            backend,
            server: String::new(),
            protocol: VpnProtocol::default(),
            auth_group: String::new(),
            server_cert: String::new(),
            certificate: String::new(),
            ssl_key: String::new(),
            username: String::new(),
            password: Zeroizing::new(String::new()),
            show_password: false,
            language: Language::default(),
            cjk_fonts_loaded: false,
            state: if connected {
                ConnectionState::Connected
            } else {
                ConnectionState::Disconnected
            },
            detail: if connected {
                StatusDetail::Message(StatusMessage::AlreadyConnected)
            } else {
                StatusDetail::Message(StatusMessage::EnterCredentials)
            },
            worker: None,
            active_session: None,
            last_poll: Instant::now(),
            action_button_rect: None,
        }
    }

    fn is_busy(&self) -> bool {
        self.worker.is_some()
    }

    fn primary_action(&self) -> Option<PrimaryAction> {
        primary_action_for(self.state, self.is_busy())
    }

    fn run_primary_action(&mut self) {
        match self.primary_action() {
            Some(PrimaryAction::Connect) => self.connect(),
            Some(PrimaryAction::Disconnect) => self.disconnect(),
            None => {}
        }
    }

    /// Asks the backend to abort an in-flight connection attempt. Safe to call
    /// repeatedly; the backend keeps the signal until the next `connect`.
    fn request_cancel(&mut self) {
        self.backend.request_cancel();
        self.detail = StatusDetail::Message(StatusMessage::ClosingTunnel);
    }

    fn connect(&mut self) {
        let server = match ServerAddress::parse(&self.server) {
            Ok(server) => server,
            Err(error) => return self.show_credential_error(error),
        };

        let username = match Username::parse(&self.username) {
            Ok(username) => username,
            Err(error) => return self.show_credential_error(error),
        };

        if self.password.is_empty() {
            return self.show_credential_error(CredentialError::EmptyPassword);
        }

        if let Err(error) = self.backend.preflight() {
            self.state = ConnectionState::Error;
            self.detail = StatusDetail::BackendError(error);
            return;
        }

        if self.backend.is_connected() {
            self.state = ConnectionState::Connected;
            self.detail = StatusDetail::Message(StatusMessage::AlreadyConnected);
            return;
        }

        let password = std::mem::replace(&mut self.password, Zeroizing::new(String::new()));
        let options = ConnectionOptions::with_auth_group(&self.auth_group)
            .and_server_cert(&self.server_cert)
            .and_certificate(&self.certificate, &self.ssl_key);
        let credentials =
            match Credentials::with_options(server, self.protocol, username, password, options) {
                Ok(credentials) => credentials,
                Err(error) => return self.show_credential_error(error),
            };

        let backend = Arc::clone(&self.backend);
        let (sender, receiver) = mpsc::channel();
        self.worker = Some(receiver);
        self.state = ConnectionState::Connecting;
        self.detail = StatusDetail::Message(StatusMessage::AuthorizeOperation);

        thread::spawn(move || {
            let result = backend.connect(credentials);
            let _ = sender.send(WorkerMessage::Connected(result));
        });
    }

    fn disconnect(&mut self) {
        let Some(pid) = self
            .active_session
            .as_ref()
            .map(|session| session.pid())
            .or_else(|| self.backend.active_pid())
        else {
            self.state = ConnectionState::Disconnected;
            self.detail = StatusDetail::Message(StatusMessage::NoConnection);
            return;
        };

        if !self.backend.is_managed_process(pid) {
            self.state = ConnectionState::Error;
            self.detail = StatusDetail::Message(StatusMessage::InvalidStateFile);
            return;
        }

        let backend = Arc::clone(&self.backend);
        let (sender, receiver) = mpsc::channel();
        self.worker = Some(receiver);
        self.state = ConnectionState::Disconnecting;
        self.detail = StatusDetail::Message(StatusMessage::ClosingTunnel);

        thread::spawn(move || {
            let result = backend.disconnect(pid);
            let _ = sender.send(WorkerMessage::Disconnected(result));
        });
    }

    fn show_credential_error(&mut self, error: CredentialError) {
        self.state = ConnectionState::Error;
        self.detail = StatusDetail::CredentialError(error);
    }

    fn handle_worker_messages(&mut self) {
        let Some(receiver) = &self.worker else {
            return;
        };

        match receiver.try_recv() {
            Ok(WorkerMessage::Connected(Ok(session))) => {
                let verified = session.verified();
                self.worker = None;
                self.active_session = Some(session);
                self.state = ConnectionState::Connected;
                self.detail = if verified {
                    StatusDetail::Message(StatusMessage::ConnectionVerified)
                } else {
                    StatusDetail::Message(StatusMessage::ConnectionUnverified)
                };
            }
            Ok(WorkerMessage::Connected(Err(error))) => {
                self.worker = None;
                self.state = ConnectionState::Error;
                self.detail = StatusDetail::BackendError(error);
            }
            Ok(WorkerMessage::Disconnected(Ok(()))) => {
                self.worker = None;
                self.clear_active_session();
                self.state = ConnectionState::Disconnected;
                self.detail = StatusDetail::Message(StatusMessage::VpnDisconnected);
            }
            Ok(WorkerMessage::Disconnected(Err(error))) => {
                self.worker = None;
                self.state = ConnectionState::Error;
                self.detail = StatusDetail::BackendError(error);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.worker = None;
                self.state = ConnectionState::Error;
                self.detail = StatusDetail::Message(StatusMessage::OperationInterrupted);
            }
        }
    }

    fn refresh_state(&mut self) {
        if self.worker.is_some() || self.last_poll.elapsed() < POLL_INTERVAL {
            return;
        }
        self.last_poll = Instant::now();

        if let Some(session) = &mut self.active_session {
            match session.poll() {
                Ok(SessionStatus::Active) => {}
                Ok(SessionStatus::Exited) => {
                    self.active_session = None;
                    self.backend.clear_state();
                    self.state = ConnectionState::Disconnected;
                    self.detail = StatusDetail::Message(StatusMessage::ConnectionEnded);
                    return;
                }
                Err(error) => {
                    self.active_session = None;
                    self.state = ConnectionState::Error;
                    self.detail = StatusDetail::BackendError(error);
                    return;
                }
            }
        }

        if self.state == ConnectionState::Connected && !self.backend.is_connected() {
            self.clear_active_session();
            self.state = ConnectionState::Disconnected;
            self.detail = StatusDetail::Message(StatusMessage::ConnectionEnded);
        }
    }

    fn clear_active_session(&mut self) {
        if let Some(mut session) = self.active_session.take() {
            let _ = session.poll();
        }
        self.backend.clear_state();
    }

    fn detail_text(&self) -> String {
        let text = self.language.catalog();
        match &self.detail {
            StatusDetail::Message(message) => match message {
                StatusMessage::AlreadyConnected => text.already_connected,
                StatusMessage::EnterCredentials => text.enter_credentials,
                StatusMessage::AuthorizeOperation => text.authorize_operation,
                StatusMessage::NoConnection => text.no_connection,
                StatusMessage::InvalidStateFile => text.invalid_state_file,
                StatusMessage::ClosingTunnel => text.closing_tunnel,
                StatusMessage::ConnectionVerified => text.connection_verified,
                StatusMessage::ConnectionUnverified => text.connection_unverified,
                StatusMessage::VpnDisconnected => text.vpn_disconnected,
                StatusMessage::OperationInterrupted => text.operation_interrupted,
                StatusMessage::ConnectionEnded => text.connection_ended,
            }
            .to_owned(),
            StatusDetail::CredentialError(error) => text.credential_error(*error).to_owned(),
            StatusDetail::BackendError(error) => text.backend_error(error),
        }
    }
}

impl App for VpnApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {
        self.handle_worker_messages();
        self.refresh_state();

        if self.language.needs_cjk() && !self.cjk_fonts_loaded {
            configure_fonts(ctx, true);
            self.cjk_fonts_loaded = true;
        }

        let close_requested = ctx.input(|input| input.viewport().close_requested());
        let escape_pressed = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        if self.state == ConnectionState::Connecting
            && (escape_pressed || (close_requested && self.worker.is_some()))
        {
            self.request_cancel();
        }

        if ctx.input(|input| input.key_pressed(egui::Key::Enter)) {
            self.run_primary_action();
        }

        if matches!(
            self.state,
            ConnectionState::Connecting | ConnectionState::Disconnecting
        ) {
            // Animate the spinner and poll the worker quickly while it runs.
            ctx.request_repaint_after(Duration::from_millis(100));
        } else if self.active_session.is_some() || self.state == ConnectionState::Connected {
            // Keep checking an established tunnel for unexpected exits.
            ctx.request_repaint_after(POLL_INTERVAL);
        }
        // Otherwise the app is idle: repaint only on real input events.

        egui::CentralPanel::default().show(ctx, |ui| {
            let palette = palette_for(ui.visuals().dark_mode);
            let background_rect = ui.max_rect();
            egui::Image::new(egui::include_image!("../../assets/security-background.svg"))
                .fit_to_exact_size(background_rect.size())
                .paint_at(ui, background_rect);

            if palette.background_overlay != egui::Color32::TRANSPARENT {
                ui.painter()
                    .rect_filled(background_rect, 0.0, palette.background_overlay);
            }
        });

        egui::Area::new(egui::Id::new("openconnect-vpn-card"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, -8.0))
            .show(ctx, |ui| self.render_card(ui));

        egui::Area::new(egui::Id::new("application-language"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-20.0, 18.0))
            .show(ctx, |ui| self.render_language_selector(ui));
    }
}

impl VpnApp {
    fn render_language_selector(&mut self, ui: &mut egui::Ui) {
        let palette = palette_for(ui.visuals().dark_mode);
        let text = self.language.catalog();
        let theme = app_theme(palette);

        egui::Frame::new()
            .fill(palette.card)
            .stroke(theme.stroke)
            .corner_radius(10.0)
            .inner_margin(egui::Margin::symmetric(9, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(text.language)
                            .small()
                            .color(palette.text_secondary),
                    );
                    let selected_language = self.language;
                    egui::ComboBox::from_id_salt("application-language-choice")
                        .selected_text(selected_language.native_name())
                        .show_ui(ui, |ui| {
                            for language in Language::ALL {
                                ui.selectable_value(
                                    &mut self.language,
                                    language,
                                    language.native_name(),
                                );
                            }
                        });
                    if self.language != selected_language {
                        ui.ctx().request_repaint();
                    }
                });
            });
    }

    fn render_card(&mut self, ui: &mut egui::Ui) {
        let palette = palette_for(ui.visuals().dark_mode);
        let text = self.language.catalog();
        let theme = app_theme(palette);
        let credential_error = match &self.detail {
            StatusDetail::CredentialError(error) => Some(*error),
            _ => None,
        };

        egui::Frame::new()
            .fill(palette.card)
            .stroke(theme.stroke)
            .shadow(egui::Shadow {
                offset: [0, 14],
                blur: 30,
                spread: 0,
                color: palette.shadow,
            })
            .corner_radius(theme.corner_radius)
            .inner_margin(egui::Margin::symmetric(34, 26))
            .show(ui, |ui| {
                ui.set_width(FORM_WIDTH);

                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("OpenConnect VPN")
                            .strong()
                            .text_style(egui::TextStyle::Heading)
                            .color(palette.success),
                    );
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(text.subtitle).color(palette.text_secondary));
                });
                ui.add_space(20.0);

                let busy = self.is_busy();
                let editable = !busy && self.state != ConnectionState::Connected;

                section_label(ui, palette, text.server);
                ui.add_enabled(
                    editable,
                    egui::TextEdit::singleline(&mut self.server)
                        .hint_text(text.server_hint)
                        .desired_width(FORM_WIDTH),
                );
                if let Some(error) = server_credential_error(credential_error) {
                    field_error(ui, palette, text.credential_error(error));
                }
                ui.add_space(10.0);

                section_label(ui, palette, text.protocol);
                ui.add_enabled_ui(editable, |ui| {
                    egui::ComboBox::from_id_salt("vpn-protocol")
                        .width(FORM_WIDTH)
                        .height(320.0)
                        .selected_text(self.protocol.label())
                        .show_ui(ui, |ui| {
                            for protocol in VpnProtocol::ALL {
                                ui.selectable_value(&mut self.protocol, protocol, protocol.label());
                            }
                        });
                });
                ui.add_space(10.0);

                section_label(ui, palette, text.auth_group);
                ui.add_enabled(
                    editable,
                    egui::TextEdit::singleline(&mut self.auth_group)
                        .hint_text(text.auth_group_hint)
                        .desired_width(FORM_WIDTH),
                );
                ui.add_space(10.0);

                section_label(ui, palette, text.server_cert);
                ui.add_enabled(
                    editable,
                    egui::TextEdit::singleline(&mut self.server_cert)
                        .hint_text(text.server_cert_hint)
                        .desired_width(FORM_WIDTH),
                );
                ui.add_space(10.0);

                section_label(ui, palette, text.certificate);
                ui.add_enabled(
                    editable,
                    egui::TextEdit::singleline(&mut self.certificate)
                        .hint_text(text.certificate_hint)
                        .desired_width(FORM_WIDTH),
                );
                ui.add_space(10.0);

                section_label(ui, palette, text.ssl_key);
                ui.add_enabled(
                    editable,
                    egui::TextEdit::singleline(&mut self.ssl_key)
                        .hint_text(text.ssl_key_hint)
                        .desired_width(FORM_WIDTH),
                );
                ui.add_space(10.0);

                section_label(ui, palette, text.username);
                ui.add_enabled(
                    editable,
                    egui::TextEdit::singleline(&mut self.username)
                        .hint_text(text.username_hint)
                        .desired_width(FORM_WIDTH),
                );
                if let Some(error) = username_credential_error(credential_error) {
                    field_error(ui, palette, text.credential_error(error));
                }
                ui.add_space(10.0);

                section_label(ui, palette, text.password);
                ui.add_enabled(
                    editable,
                    egui::TextEdit::singleline(&mut *self.password)
                        .password(!self.show_password)
                        .hint_text(text.password_hint)
                        .desired_width(FORM_WIDTH),
                );
                if editable {
                    ui.checkbox(&mut self.show_password, text.show_password);
                }
                if let Some(error) = password_credential_error(credential_error) {
                    field_error(ui, palette, text.credential_error(error));
                }

                ui.add_space(16.0);
                let detail = self.detail_text();
                draw_status(
                    ui,
                    palette,
                    text.connection_state(self.state),
                    self.state,
                    &detail,
                    busy,
                    FORM_WIDTH,
                );

                ui.add_space(16.0);
                self.action_button_rect = None;
                self.render_primary_button(ui, palette, busy);

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(7.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(text.security_notice)
                            .small()
                            .color(palette.text_secondary),
                    );
                });
            });
    }

    fn render_primary_button(&mut self, ui: &mut egui::Ui, palette: &Palette, busy: bool) {
        let text = self.language.catalog();
        let (enabled, label, fill, text_color, cancels) = match self.state {
            ConnectionState::Connected => (
                !busy,
                text.disconnect,
                palette.danger,
                palette.on_accent,
                false,
            ),
            ConnectionState::Connecting => (
                true,
                text.cancel,
                palette.input_active,
                palette.text_primary,
                true,
            ),
            ConnectionState::Disconnecting => (
                false,
                text.wait,
                palette.disabled,
                palette.text_secondary,
                false,
            ),
            ConnectionState::Disconnected | ConnectionState::Error => (
                true,
                text.connect,
                palette.success,
                palette.on_accent,
                false,
            ),
        };

        let response = primary_button(
            ui,
            enabled,
            FORM_WIDTH,
            egui::RichText::new(label).strong().color(text_color),
            fill,
        );

        self.action_button_rect = Some(response.rect);
        if response.clicked() {
            if cancels {
                self.request_cancel();
            } else {
                self.run_primary_action();
            }
        }
    }
}

fn server_credential_error(error: Option<CredentialError>) -> Option<CredentialError> {
    error.filter(|error| {
        matches!(
            error,
            CredentialError::EmptyServer | CredentialError::InvalidServer
        )
    })
}

fn username_credential_error(error: Option<CredentialError>) -> Option<CredentialError> {
    error.filter(|error| matches!(error, CredentialError::EmptyUsername))
}

fn password_credential_error(error: Option<CredentialError>) -> Option<CredentialError> {
    error.filter(|error| matches!(error, CredentialError::EmptyPassword))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use eframe::egui;

    use super::*;
    use crate::application::{VpnBackendError, VpnBackendResult};

    #[derive(Default)]
    struct FakeBackend {
        connected: bool,
        cancel_requests: std::sync::atomic::AtomicUsize,
    }

    impl VpnBackend for FakeBackend {
        fn preflight(&self) -> VpnBackendResult<()> {
            Ok(())
        }

        fn is_connected(&self) -> bool {
            self.connected
        }

        fn active_pid(&self) -> Option<u32> {
            None
        }

        fn is_managed_process(&self, _pid: u32) -> bool {
            true
        }

        fn connect(&self, _credentials: Credentials) -> VpnBackendResult<Box<dyn VpnSession>> {
            Err(VpnBackendError::new("fake backend não conecta"))
        }

        fn disconnect(&self, _pid: u32) -> VpnBackendResult<()> {
            Ok(())
        }

        fn clear_state(&self) {}

        fn request_cancel(&self) {
            self.cancel_requests
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    fn test_app() -> VpnApp {
        VpnApp::new(Arc::new(FakeBackend::default()))
    }

    #[test]
    fn changing_language_translates_the_current_status_message() {
        let mut app = test_app();

        app.language = Language::English;

        assert_eq!(
            app.detail_text(),
            "Enter the server, username, and password to start."
        );
    }

    #[test]
    fn given_connecting_state_when_requesting_cancel_then_backend_is_signalled() {
        let backend = Arc::new(FakeBackend::default());
        let mut app = VpnApp::new(backend.clone());
        app.state = ConnectionState::Connecting;

        app.request_cancel();

        assert_eq!(
            backend
                .cancel_requests
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn given_connecting_state_when_escape_is_pressed_then_cancellation_starts() {
        let backend = Arc::new(FakeBackend::default());
        let mut app = VpnApp::new(backend.clone());
        app.state = ConnectionState::Connecting;
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 640.0));

        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: Some(egui::Key::Escape),
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ctx| app.update(ctx, &mut frame),
        );

        assert_eq!(
            backend
                .cancel_requests
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn enter_key_activates_connect_action_inside_the_fixed_window() {
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut app = test_app();
        app.server = "vpn.exemplo.org".into();
        app.username = "invalido".into();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 640.0));

        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                events: vec![egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: Some(egui::Key::Enter),
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ctx| app.update(ctx, &mut frame),
        );

        assert_eq!(app.state, ConnectionState::Error);
    }

    #[test]
    fn connect_button_receives_clicks_inside_the_fixed_window() {
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut app = test_app();
        app.server = "vpn.exemplo.org".into();
        app.username = "invalido".into();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 640.0));

        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                ..Default::default()
            },
            |ctx| app.update(ctx, &mut frame),
        );
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                ..Default::default()
            },
            |ctx| app.update(ctx, &mut frame),
        );
        let button_rect = app
            .action_button_rect
            .expect("the connection button should be visible");
        assert!((button_rect.width() - FORM_WIDTH).abs() < 1.0);
        let button_center = button_rect.center();

        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                events: vec![egui::Event::PointerMoved(button_center)],
                ..Default::default()
            },
            |ctx| app.update(ctx, &mut frame),
        );
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                events: vec![egui::Event::PointerButton {
                    pos: button_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ctx| app.update(ctx, &mut frame),
        );
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                events: vec![egui::Event::PointerButton {
                    pos: button_center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ctx| app.update(ctx, &mut frame),
        );

        assert_eq!(app.state, ConnectionState::Error);
    }
}
