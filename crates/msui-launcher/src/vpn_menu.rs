use crate::modal_style::{default_modal_card_style, default_subcard_style};
use iced::keyboard::key::Named;
use iced::keyboard::{Event as KeyboardEvent, Key};
use iced::widget::{button, column, container, row, scrollable, space, text};
use iced::{Alignment, Element, Event, Font, Length, Task as Command, event};
use iced_exwlshell::actions::ExwlShellCustomActionWithId;
use iced_exwlshell::layershell::application;
use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer, LayerSize};
use iced_exwlshell::settings::LayerShellSettings;
use msui_core::{ThemeManager, VpnManager, VpnStatus, VpnTunnel};
use std::time::Duration;

pub fn run_vpn_menu() -> Result<(), iced_exwlshell::Error> {
    application(
        VpnMenu::new,
        VpnMenu::namespace,
        VpnMenu::update,
        VpnMenu::view,
    )
    .theme(ThemeManager::current_theme())
    .default_font(Font {
        family: iced::font::Family::Name("JetBrainsMono Nerd Font"),
        ..Font::DEFAULT
    })
    .layer_settings(LayerShellSettings {
        size: LayerSize::px(680, 520),
        anchor: Anchor::empty(),
        layer: Layer::Overlay,
        keyboard_interactivity: KeyboardInteractivity::Exclusive,
        ..Default::default()
    })
    .subscription(VpnMenu::subscription)
    .run()
}

pub struct VpnMenu {
    status: VpnStatus,
    status_msg: Option<(String, bool)>,
    busy: bool,
    is_standalone: bool,
    should_close: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    StatusLoaded(VpnStatus),
    Connect(String),
    Disconnect(String),
    ToggleDefault,
    ActionDone(Result<String, String>),
    Close,
    IcedEvent(Event),
}

impl TryInto<ExwlShellCustomActionWithId> for Message {
    type Error = Self;
    fn try_into(self) -> Result<ExwlShellCustomActionWithId, Self::Error> {
        Err(self)
    }
}

impl VpnMenu {
    pub fn new() -> (Self, Command<Message>) {
        Self::new_internal(true)
    }

    pub fn new_embedded() -> (Self, Command<Message>) {
        Self::new_internal(false)
    }

    fn new_internal(is_standalone: bool) -> (Self, Command<Message>) {
        let status = VpnManager::status();
        (
            Self {
                status,
                status_msg: None,
                busy: false,
                is_standalone,
                should_close: false,
            },
            Command::none(),
        )
    }

    pub fn should_close(&self) -> bool {
        self.should_close
    }

    pub fn reset_should_close(&mut self) {
        self.should_close = false;
    }

    pub fn reset(&mut self) -> Command<Message> {
        self.status_msg = None;
        self.busy = false;
        self.should_close = false;
        Command::perform(
            tokio::task::spawn_blocking(VpnManager::status),
            |res| Message::StatusLoaded(res.unwrap_or_default()),
        )
    }

    pub fn namespace() -> String {
        String::from("msui-vpn-menu")
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        let tick = iced::time::every(Duration::from_secs(4)).map(|_| Message::Refresh);
        let events = event::listen().map(Message::IcedEvent);
        iced::Subscription::batch([tick, events])
    }

    pub fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::Refresh => {
                return Command::perform(
                    tokio::task::spawn_blocking(VpnManager::status),
                    |res| Message::StatusLoaded(res.unwrap_or_default()),
                );
            }
            Message::StatusLoaded(st) => {
                self.status = st;
                self.busy = false;
            }
            Message::Connect(uuid) => {
                self.busy = true;
                self.status_msg = Some(("Connecting tunnel...".into(), false));
                return Command::perform(
                    tokio::task::spawn_blocking(move || VpnManager::connect(&uuid)),
                    |res| match res {
                        Ok(Ok(_)) => Message::ActionDone(Ok("VPN tunnel connected".into())),
                        Ok(Err(e)) => Message::ActionDone(Err(e)),
                        Err(e) => Message::ActionDone(Err(e.to_string())),
                    },
                );
            }
            Message::Disconnect(uuid) => {
                self.busy = true;
                self.status_msg = Some(("Disconnecting tunnel...".into(), false));
                return Command::perform(
                    tokio::task::spawn_blocking(move || VpnManager::disconnect(&uuid)),
                    |res| match res {
                        Ok(Ok(_)) => Message::ActionDone(Ok("VPN tunnel disconnected".into())),
                        Ok(Err(e)) => Message::ActionDone(Err(e)),
                        Err(e) => Message::ActionDone(Err(e.to_string())),
                    },
                );
            }
            Message::ToggleDefault => {
                self.busy = true;
                return Command::perform(
                    tokio::task::spawn_blocking(VpnManager::toggle_default),
                    |res| match res {
                        Ok(Ok(true)) => Message::ActionDone(Ok("VPN connected".into())),
                        Ok(Ok(false)) => Message::ActionDone(Ok("VPN disconnected".into())),
                        Ok(Err(e)) => Message::ActionDone(Err(e)),
                        Err(e) => Message::ActionDone(Err(e.to_string())),
                    },
                );
            }
            Message::ActionDone(res) => {
                self.busy = false;
                match res {
                    Ok(msg) => self.status_msg = Some((msg, false)),
                    Err(e) => self.status_msg = Some((e, true)),
                }
                return Command::done(Message::Refresh);
            }
            Message::Close => {
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::IcedEvent(Event::Keyboard(KeyboardEvent::KeyPressed {
                key: Key::Named(Named::Escape),
                ..
            })) => {
                return Command::done(Message::Close);
            }
            _ => {}
        }
        Command::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let header_title = text("󰒃  WireGuard & ProtonVPN").size(18);
        let refresh_btn = button(text("󰑐 Refresh").size(13))
            .style(button::secondary)
            .padding([6, 12])
            .on_press(Message::Refresh);
        let close_btn = button(text("󰅖").size(15))
            .style(button::danger)
            .padding([4, 10])
            .on_press(Message::Close);

        let header = row![
            header_title,
            space().width(Length::Fill),
            refresh_btn,
            close_btn
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let active_banner: Element<'_, Message> = if let Some(active) = &self.status.active_tunnel {
            let country_badge = active
                .country
                .as_deref()
                .map(|c| format!(" [{}]", c))
                .unwrap_or_default();
            let title = format!("󰦝  Protected: {}{}", active.name, country_badge);
            let meta = format!(
                "Interface: {} • Type: {} • IP: {} • ↓ {} / ↑ {}{}",
                if active.device.is_empty() { "-" } else { &active.device },
                active.kind,
                if active.address.is_empty() { "-" } else { &active.address },
                VpnManager::format_bytes(active.rx_bytes),
                VpnManager::format_bytes(active.tx_bytes),
                if self.status.killswitch_active { " • Killswitch ON" } else { "" },
            );
            let disc_btn = button(text("Disconnect").size(12))
                .style(button::danger)
                .padding([6, 14])
                .on_press_maybe((!self.busy).then(|| Message::Disconnect(active.uuid.clone())));

            container(
                row![
                    column![text(title).size(14), text(meta).size(11).style(text::secondary)].spacing(4),
                    space().width(Length::Fill),
                    disc_btn,
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding(14)
            .style(default_subcard_style())
            .into()
        } else {
            let quick_btn = button(text("Quick Connect").size(12))
                .style(button::primary)
                .padding([6, 14])
                .on_press_maybe(
                    (!self.busy && !self.status.tunnels.is_empty()).then_some(Message::ToggleDefault),
                );
            container(
                row![
                    column![
                        text("󰦞  VPN Disconnected").size(14),
                        text(if self.status.tunnels.is_empty() {
                            "No NetworkManager WireGuard or VPN profiles found"
                        } else {
                            "Select a tunnel below to connect immediately"
                        })
                        .size(11)
                        .style(text::secondary),
                    ]
                    .spacing(4),
                    space().width(Length::Fill),
                    quick_btn,
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding(14)
            .style(default_subcard_style())
            .into()
        };

        let list_view: Element<'_, Message> = if self.status.tunnels.is_empty() {
            container(
                text("Import a WireGuard `.conf` (`nmcli connection import type wireguard file ...`) or connect via ProtonVPN.")
                    .size(13)
                    .style(text::secondary),
            )
            .center(Length::Fill)
            .padding(32)
            .into()
        } else {
            let mut col = column![].spacing(10);
            for t in &self.status.tunnels {
                col = col.push(self.view_tunnel_card(t));
            }
            scrollable(col).height(Length::Fill).into()
        };

        let footer = if let Some((msg, is_err)) = &self.status_msg {
            text(msg)
                .size(12)
                .style(if *is_err { text::danger } else { text::success })
        } else {
            text("Esc: Close • NetworkManager WireGuard & VPN Profiles")
                .size(11)
                .style(text::secondary)
        };

        let main_layout = column![
            header,
            active_banner,
            container(list_view).height(Length::Fill),
            footer,
        ]
        .spacing(14)
        .padding(20);

        container(main_layout)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(default_modal_card_style())
            .into()
    }

    fn view_tunnel_card<'a>(&'a self, t: &'a VpnTunnel) -> Element<'a, Message> {
        let icon = if t.is_active { "󰦝" } else if t.is_proton { "󰒃" } else { "󰌾" };
        let country_tag = t
            .country
            .as_deref()
            .map(|c| format!(" ({})", c))
            .unwrap_or_default();
        let subtitle = if t.is_active {
            format!("Active on {} • {}", t.device, t.kind)
        } else {
            format!("Type: {} • Standby", t.kind)
        };

        let action_btn = if t.is_active {
            button(text("Disconnect").size(12))
                .style(button::danger)
                .padding([5, 12])
                .on_press_maybe((!self.busy).then(|| Message::Disconnect(t.uuid.clone())))
        } else {
            button(text("Connect").size(12))
                .style(button::primary)
                .padding([5, 12])
                .on_press_maybe((!self.busy).then(|| Message::Connect(t.uuid.clone())))
        };

        container(
            row![
                text(icon).size(20),
                column![
                    text(format!("{}{}", t.name, country_tag)).size(14),
                    text(subtitle).size(11).style(text::secondary),
                ]
                .spacing(2),
                space().width(Length::Fill),
                action_btn,
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding(12)
        .style(default_subcard_style())
        .into()
    }
}
