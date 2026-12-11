use crate::modal_style::{default_modal_card_style, default_subcard_style};
use chrono::Local;
use iced::keyboard::key::Named;
use iced::keyboard::{Event as KeyboardEvent, Key};
use iced::widget::{button, column, container, row, space, text};
use iced::{Alignment, Element, Event, Font, Length, Task as Command, event};
use iced_exwlshell::actions::ExwlShellCustomActionWithId;
use iced_exwlshell::layershell::application;
use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer, LayerSize, Margin};
use iced_exwlshell::settings::LayerShellSettings;
use msui_core::{MsuiConfig, ThemeManager, WeatherManager, WeatherReport};
use std::time::Duration;

pub fn run_weather_menu() -> Result<(), iced_exwlshell::Error> {
    application(
        WeatherMenu::new,
        WeatherMenu::namespace,
        WeatherMenu::update,
        WeatherMenu::view,
    )
    .theme(ThemeManager::current_theme())
    .default_font(Font {
        family: iced::font::Family::Name("JetBrainsMono Nerd Font"),
        ..Font::DEFAULT
    })
    .layer_settings(LayerShellSettings {
        size: LayerSize::px(520, 460),
        anchor: Anchor::Top,
        margin: Margin { top: 44, right: 0, bottom: 0, left: 0 },
        layer: Layer::Overlay,
        keyboard_interactivity: KeyboardInteractivity::Exclusive,
        ..Default::default()
    })
    .subscription(WeatherMenu::subscription)
    .run()
}

pub struct WeatherMenu {
    config: MsuiConfig,
    report: Option<WeatherReport>,
    loading: bool,
    status_msg: Option<String>,
    is_standalone: bool,
    should_close: bool,
    open_control_requested: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    Loaded(Option<WeatherReport>),
    OpenControlCenter,
    Close,
    IcedEvent(Event),
}

impl TryInto<ExwlShellCustomActionWithId> for Message {
    type Error = Self;
    fn try_into(self) -> Result<ExwlShellCustomActionWithId, Self::Error> {
        Err(self)
    }
}

impl WeatherMenu {
    pub fn new() -> (Self, Command<Message>) {
        Self::new_internal(true)
    }

    pub fn new_embedded(config: MsuiConfig) -> (Self, Command<Message>) {
        let mut s = Self::new_internal(false).0;
        s.config = config;
        let cmd = s.reset();
        (s, cmd)
    }

    fn new_internal(is_standalone: bool) -> (Self, Command<Message>) {
        let config = MsuiConfig::load_or_default();
        let report = WeatherManager::read_cached();
        let loading = report.is_none();
        let state = Self {
            config,
            report,
            loading,
            status_msg: None,
            is_standalone,
            should_close: false,
            open_control_requested: false,
        };
        let cmd = if loading {
            Command::perform(
                tokio::task::spawn_blocking(WeatherManager::refresh_blocking),
                |r| Message::Loaded(r.ok().flatten()),
            )
        } else {
            Command::none()
        };
        (state, cmd)
    }

    pub fn should_close(&self) -> bool {
        self.should_close
    }

    pub fn reset_should_close(&mut self) {
        self.should_close = false;
    }

    pub fn take_open_control_requested(&mut self) -> bool {
        let v = self.open_control_requested;
        self.open_control_requested = false;
        v
    }

    pub fn reset(&mut self) -> Command<Message> {
        self.config = MsuiConfig::load_or_default();
        self.report = WeatherManager::read_cached();
        self.status_msg = None;
        self.should_close = false;
        self.open_control_requested = false;
        if self.report.is_none() {
            self.loading = true;
            Command::perform(
                tokio::task::spawn_blocking(WeatherManager::refresh_blocking),
                |r| Message::Loaded(r.ok().flatten()),
            )
        } else {
            self.loading = false;
            Command::none()
        }
    }

    pub fn namespace() -> String {
        String::from("msui-weather-menu")
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        let tick = iced::time::every(Duration::from_secs(60)).map(|_| Message::Refresh);
        let events = event::listen().map(Message::IcedEvent);
        iced::Subscription::batch([tick, events])
    }

    pub fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::Refresh => {
                self.loading = true;
                self.status_msg = Some("Fetching Open-Meteo forecast...".into());
                return Command::perform(
                    tokio::task::spawn_blocking(WeatherManager::refresh_blocking),
                    |r| Message::Loaded(r.ok().flatten()),
                );
            }
            Message::Loaded(report) => {
                self.loading = false;
                if let Some(r) = report {
                    self.report = Some(r);
                    self.status_msg = None;
                } else if self.report.is_none() {
                    self.status_msg = Some("Offline or Open-Meteo unreachable".into());
                } else {
                    self.status_msg = Some("Using cached forecast".into());
                }
            }
            Message::OpenControlCenter => {
                if self.is_standalone {
                    let bin = std::env::current_exe()
                        .unwrap_or_else(|_| std::path::PathBuf::from("msui"));
                    let _ = std::process::Command::new(bin).arg("control").spawn();
                    std::process::exit(0);
                } else {
                    self.open_control_requested = true;
                }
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
        let now = Local::now();
        let time_str = now.format("%I:%M %p").to_string();
        let date_str = now.format("%A, %d %B %Y").to_string();

        let cc_btn = button(text("󰒓 Quick Settings").size(12))
            .style(button::secondary)
            .padding([5, 10])
            .on_press(Message::OpenControlCenter);

        let refresh_btn = button(text(if self.loading { "󰑐 ..." } else { "󰑐" }).size(13))
            .style(button::secondary)
            .padding([5, 10])
            .on_press(Message::Refresh);

        let close_btn = button(text("✕").size(12))
            .style(button::danger)
            .padding([5, 10])
            .on_press(Message::Close);

        let header = row![
            column![
                text(time_str).size(24),
                text(date_str).size(12).style(text::secondary),
            ]
            .spacing(2),
            space().width(Length::Fill),
            cc_btn,
            refresh_btn,
            close_btn,
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let unit = &self.config.gui.weather_unit;
        let weather_body: Element<'_, Message> = if let Some(w) = &self.report {
            let temp_str = WeatherManager::format_temp(w.temp_c, unit);
            let feels_str = WeatherManager::format_temp(w.apparent_c, unit);

            let current_card = container(
                row![
                    text(&w.icon).size(36),
                    column![
                        text(format!("{}  {}", temp_str, w.condition)).size(18),
                        text(format!(
                            "{} • Feels {} • Humidity {}% • Wind {:.0} km/h",
                            w.location, feels_str, w.humidity_pct, w.wind_kmh
                        ))
                        .size(11)
                        .style(text::secondary),
                    ]
                    .spacing(4),
                ]
                .spacing(14)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(14)
            .style(default_subcard_style());

            // 3-day forecast (skip index 0 if >3 days or show next 3 days)
            let forecast_days: Vec<_> = if w.daily.len() > 3 {
                w.daily.iter().skip(1).take(3).collect()
            } else {
                w.daily.iter().take(3).collect()
            };

            let mut forecast_col = column![
                text("3-Day Forecast").size(13).style(text::secondary),
            ]
            .spacing(8);

            for day in forecast_days {
                let hi = WeatherManager::format_temp(day.temp_max_c, unit);
                let lo = WeatherManager::format_temp(day.temp_min_c, unit);
                let row_el = container(
                    row![
                        text(&day.day_label).size(13).width(Length::Fixed(90.0)),
                        text(&day.icon).size(18),
                        text(&day.condition).size(13).width(Length::Fill),
                        text(format!("󰖗 {}%", day.precip_prob))
                            .size(11)
                            .style(text::secondary)
                            .width(Length::Fixed(52.0)),
                        text(format!("{} / {}", hi, lo)).size(13),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([10, 12])
                .style(default_subcard_style());

                forecast_col = forecast_col.push(row_el);
            }

            column![current_card, forecast_col].spacing(14).into()
        } else {
            container(
                text(if self.loading {
                    "Fetching current weather & 3-day forecast..."
                } else {
                    "Weather unavailable (click 󰑐 to retry)"
                })
                .size(13)
                .style(text::secondary),
            )
            .center(Length::Fill)
            .padding(32)
            .into()
        };

        let footer = text(
            self.status_msg
                .as_deref()
                .unwrap_or("Open-Meteo • Esc: Close"),
        )
        .size(11)
        .style(text::secondary);

        let main_layout = column![
            header,
            container(weather_body).height(Length::Fill),
            footer,
        ]
        .spacing(14)
        .padding(18);

        container(main_layout)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(default_modal_card_style())
            .into()
    }
}
