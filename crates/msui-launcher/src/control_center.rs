use iced::keyboard::key::Named;
use iced::keyboard::{Event as KeyboardEvent, Key};
use iced::widget::{button, column, container, row, slider, space, text};
use iced::{Alignment, Element, Event, Font, Length, Task as Command, event};
use iced_exwlshell::actions::ExwlShellCustomActionWithId;
use iced_exwlshell::layershell::application;
use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer, LayerSize, Margin};
use iced_exwlshell::settings::LayerShellSettings;
use msui_core::{
    AudioInfo, AudioMonitor, BarConfig, BatteryInfo, BatteryMonitor, BluetoothInfo, BluetoothManager,
    BrightnessInfo, BrightnessMonitor, DndManager, FocusModeManager, MsuiConfig, NetworkInfo,
    NetworkMonitor, NightLightManager, PowerProfile, PowerProfileManager, SystemControl,
    SystemMetrics, SystemMonitor, ThemeManager, VpnManager, VpnStatus, WeatherManager,
    WeatherReport,
};

use crate::modal_style::{modal_card_style, subcard_style};

fn toggle_tile_style(active: bool, is_frosted: bool) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    toggle_tile_custom_style(active, false, is_frosted)
}

fn toggle_tile_custom_style(active: bool, is_danger: bool, is_frosted: bool) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    move |theme, status| {
        let p = theme.palette();
        if active {
            let color = if is_danger { p.danger } else { p.primary };
            let bg = match status {
                iced::widget::button::Status::Hovered => iced::Color::from_rgba(color.r, color.g, color.b, 0.90),
                iced::widget::button::Status::Pressed => iced::Color::from_rgba(color.r, color.g, color.b, 0.70),
                _ => color,
            };
            let mut border = iced::border::rounded(10);
            border.width = 1.0;
            border.color = iced::Color::from_rgba(color.r, color.g, color.b, 0.50);
            iced::widget::button::Style {
                background: Some(bg.into()),
                text_color: iced::Color::WHITE,
                border,
                ..Default::default()
            }
        } else if is_frosted {
            let is_light = (0.2126 * p.background.r + 0.7152 * p.background.g + 0.0722 * p.background.b) > 0.45;
            let bg = match status {
                iced::widget::button::Status::Hovered => if is_light { iced::Color::from_rgba(0.0, 0.0, 0.0, 0.08) } else { iced::Color::from_rgba(1.0, 1.0, 1.0, 0.14) },
                iced::widget::button::Status::Pressed => if is_light { iced::Color::from_rgba(0.0, 0.0, 0.0, 0.12) } else { iced::Color::from_rgba(1.0, 1.0, 1.0, 0.20) },
                _ => if is_light { iced::Color::from_rgba(0.0, 0.0, 0.0, 0.04) } else { iced::Color::from_rgba(1.0, 1.0, 1.0, 0.08) },
            };
            let mut border = iced::border::rounded(10);
            border.width = 1.0;
            border.color = if is_light { iced::Color::from_rgba(0.0, 0.0, 0.0, 0.08) } else { iced::Color::from_rgba(1.0, 1.0, 1.0, 0.08) };
            iced::widget::button::Style {
                background: Some(bg.into()),
                text_color: if is_light { iced::Color::from_rgba(0.12, 0.12, 0.18, 0.90) } else { iced::Color::from_rgba(1.0, 1.0, 1.0, 0.90) },
                border,
                ..Default::default()
            }
        } else {
            let bg = match status {
                iced::widget::button::Status::Hovered => iced::Color::from_rgba(p.text.r, p.text.g, p.text.b, 0.10),
                iced::widget::button::Status::Pressed => iced::Color::from_rgba(p.text.r, p.text.g, p.text.b, 0.16),
                _ => iced::Color::from_rgba(p.text.r, p.text.g, p.text.b, 0.05),
            };
            let mut border = iced::border::rounded(10);
            border.width = 1.0;
            border.color = iced::Color::from_rgba(p.text.r, p.text.g, p.text.b, 0.10);
            iced::widget::button::Style {
                background: Some(bg.into()),
                text_color: p.text,
                border,
                ..Default::default()
            }
        }
    }
}

static INITIAL_TAB: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn run_control_center(config: MsuiConfig) -> Result<(), iced_exwlshell::Error> {
    INITIAL_TAB.store(false, std::sync::atomic::Ordering::Relaxed);
    run_control_center_internal(config)
}

pub fn run_control_center_topbar(config: MsuiConfig) -> Result<(), iced_exwlshell::Error> {
    crate::settings_panel::run_settings_panel(config)
}

fn run_control_center_internal(_config: MsuiConfig) -> Result<(), iced_exwlshell::Error> {
    let width = 400;
    let height = 750;

    application(
        ControlCenter::new,
        ControlCenter::namespace,
        ControlCenter::update,
        ControlCenter::view,
    )
    .theme(ThemeManager::current_theme())
    .default_font(Font {
        family: iced::font::Family::Name("JetBrainsMono Nerd Font"),
        ..Font::DEFAULT
    })
    .layer_settings(LayerShellSettings {
        size: LayerSize::px(width, height),
        anchor: Anchor::Top | Anchor::Right,
        margin: Margin {
            top: 36, // 36px from top (below 32px top bar)
            right: 12,
            bottom: 0,
            left: 0,
        },
        layer: Layer::Overlay,
        keyboard_interactivity: KeyboardInteractivity::Exclusive,
        ..Default::default()
    })
    .subscription(ControlCenter::subscription)
    .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlCenterTab {
    QuickSettings,
    TopBarSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarModule {
    Brand,
    Workspaces,
    Media,
    Clock,
    Weather,
    RemindersBadge,
    Network,
    Audio,
    Brightness,
    Cpu,
    Memory,
    Storage,
    Battery,
    Bluetooth,
    Wallpaper,
    RemindersBtn,
    Screenshot,
    Clipboard,
    Notifications,
    ControlCenter,
    Settings,
    Terminal,
    Power,
}

impl BarModule {
    pub fn details(&self) -> (&'static str, &'static str, &'static str) {
        match self {
            BarModule::Brand => ("msUI Launcher & Apps", "󰣇", "Leftmost logo button opening app drawer"),
            BarModule::Workspaces => ("Workspace Pager", "󰮯", "Active Hyprland workspace indicators (configurable count)"),
            BarModule::Clock => ("Clock & Calendar", "󰃭", "Current time and date display"),
            BarModule::Weather => ("Weather Chip", "󰖕", "Current temp & 3-day Open-Meteo forecast"),
            BarModule::RemindersBadge => ("Timer Countdown Badge", "󰥔", "Live ticking badge for active reminders"),
            BarModule::Network => ("Wi-Fi & Network Status", "󰤨", "Wi-Fi signal strength and SSID pill"),
            BarModule::Audio => ("Audio Volume Controls", "󰕾", "Volume percentage, mute, and steppers"),
            BarModule::Brightness => ("Backlight Brightness", "󰃠", "Display brightness percentage and steppers"),
            BarModule::Cpu => ("CPU Load Telemetry", "", "Real-time processor load percentage"),
            BarModule::Memory => ("RAM Memory Telemetry", "󰍛", "Active and total RAM consumption"),
            BarModule::Storage => ("Removable USB Indicator", "󱊞", "Shows up when USB flash drive is attached"),
            BarModule::Battery => ("Battery & Power Status", "󰁹", "Battery percentage and charging state"),
            BarModule::Bluetooth => ("Bluetooth Status", "󰂯", "Bluetooth power state and active devices"),
            BarModule::Media => ("Media Player Widget", "󰝚", "Now Playing music title & play/pause"),
            BarModule::Wallpaper => ("Wallpaper Picker", "󰸉", "Quick wallpaper cycle and selector button"),
            BarModule::RemindersBtn => ("Reminders & Timers", "󰥔", "Quick countdown timer manager button"),
            BarModule::Screenshot => ("Screenshot Tool", "󰄀", "One-click screen capture button"),
            BarModule::Clipboard => ("Clipboard History", "󰅍", "Clipboard manager with search"),
            BarModule::Notifications => ("Notification Bell", "󰂚", "Notification center and unread counter"),
            BarModule::ControlCenter => ("Quick Settings Trigger", "󰅐", "Status bar shortcut to open Quick Settings"),
            BarModule::Settings => ("System Settings Panel", "⚙", "Status bar shortcut to open System Settings"),
            BarModule::Terminal => ("Terminal Launcher", "󰞷", "Quick terminal emulator shortcut"),
            BarModule::Power => ("Session / Power Menu", "󰐥", "System lock, sleep, reboot, and poweroff"),
        }
    }

    pub fn is_enabled(&self, cfg: &BarConfig) -> bool {
        match self {
            BarModule::Brand => cfg.show_brand,
            BarModule::Workspaces => cfg.show_workspaces,
            BarModule::Media => cfg.show_media,
            BarModule::Clock => cfg.show_clock,
            BarModule::Weather => cfg.show_weather,
            BarModule::RemindersBadge => cfg.show_reminders_badge,
            BarModule::Network => cfg.show_network,
            BarModule::Audio => cfg.show_audio,
            BarModule::Brightness => cfg.show_brightness,
            BarModule::Cpu => cfg.show_cpu,
            BarModule::Memory => cfg.show_memory,
            BarModule::Storage => cfg.show_storage,
            BarModule::Battery => cfg.show_battery,
            BarModule::Bluetooth => cfg.show_bluetooth,
            BarModule::Wallpaper => cfg.show_wallpaper,
            BarModule::RemindersBtn => cfg.show_reminders_btn,
            BarModule::Screenshot => cfg.show_screenshot,
            BarModule::Clipboard => cfg.show_clipboard,
            BarModule::Notifications => cfg.show_notifications,
            BarModule::ControlCenter => cfg.show_control_center,
            BarModule::Settings => cfg.show_settings,
            BarModule::Terminal => cfg.show_terminal,
            BarModule::Power => cfg.show_power,
        }
    }

    pub fn toggle(&self, cfg: &mut BarConfig) {
        match self {
            BarModule::Brand => cfg.show_brand = !cfg.show_brand,
            BarModule::Workspaces => cfg.show_workspaces = !cfg.show_workspaces,
            BarModule::Media => cfg.show_media = !cfg.show_media,
            BarModule::Clock => cfg.show_clock = !cfg.show_clock,
            BarModule::Weather => cfg.show_weather = !cfg.show_weather,
            BarModule::RemindersBadge => cfg.show_reminders_badge = !cfg.show_reminders_badge,
            BarModule::Network => cfg.show_network = !cfg.show_network,
            BarModule::Audio => cfg.show_audio = !cfg.show_audio,
            BarModule::Brightness => cfg.show_brightness = !cfg.show_brightness,
            BarModule::Cpu => cfg.show_cpu = !cfg.show_cpu,
            BarModule::Memory => cfg.show_memory = !cfg.show_memory,
            BarModule::Storage => cfg.show_storage = !cfg.show_storage,
            BarModule::Battery => cfg.show_battery = !cfg.show_battery,
            BarModule::Bluetooth => cfg.show_bluetooth = !cfg.show_bluetooth,
            BarModule::Wallpaper => cfg.show_wallpaper = !cfg.show_wallpaper,
            BarModule::RemindersBtn => cfg.show_reminders_btn = !cfg.show_reminders_btn,
            BarModule::Screenshot => cfg.show_screenshot = !cfg.show_screenshot,
            BarModule::Clipboard => cfg.show_clipboard = !cfg.show_clipboard,
            BarModule::Notifications => cfg.show_notifications = !cfg.show_notifications,
            BarModule::ControlCenter => cfg.show_control_center = !cfg.show_control_center,
            BarModule::Settings => cfg.show_settings = !cfg.show_settings,
            BarModule::Terminal => cfg.show_terminal = !cfg.show_terminal,
            BarModule::Power => cfg.show_power = !cfg.show_power,
        }
    }
}

pub struct ControlCenter {
    active_tab: ControlCenterTab,
    pub config: MsuiConfig,
    battery_info: Option<BatteryInfo>,
    system_metrics: SystemMetrics,
    audio_info: AudioInfo,
    brightness_info: Option<BrightnessInfo>,
    brightness_monitor: BrightnessMonitor,
    network_info: NetworkInfo,
    bluetooth_info: BluetoothInfo,
    is_dnd: bool,
    is_night_light: bool,
    night_light_temp: u32,
    active_profile: PowerProfile,
    vpn_status: VpnStatus,
    focus_mode: bool,
    weather: Option<WeatherReport>,
    is_standalone: bool,
    should_close: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    SwitchTab(ControlCenterTab),
    SetBarStyle(String),
    SetBarTransparency(String),
    SetWorkspaceCount(usize),
    ToggleBarModule(BarModule),
    EnableAllBarModules,
    MinimalBarPreset,
    ToggleWifi,
    OpenWifiManager,
    ToggleBluetooth,
    OpenBluetoothManager,
    ToggleVpn,
    OpenVpnManager,
    ToggleFocusMode,
    OpenWeatherMenu,
    ToggleNightLight,
    OpenDisplayManager,
    OpenStorageManager,
    OpenMediaManager,
    OpenReminderManager,
    OpenAppDrawer,
    OpenClipboardManager,
    OpenFShare,
    OpenBtop,
    OpenSettingsPanel,
    ToggleDnd,
    ToggleMute,
    VolumeChanged(u8),
    VolumeStep(i8),
    BrightnessChanged(u8),
    BrightnessStep(i8),
    SetPowerProfile(PowerProfile),
    LockScreen,
    SuspendSystem,
    RebootSystem,
    PowerOffSystem,
    Refresh,
    Close,
    IcedEvent(Event),
}

impl TryInto<ExwlShellCustomActionWithId> for Message {
    type Error = Self;
    fn try_into(self) -> Result<ExwlShellCustomActionWithId, Self::Error> {
        Err(self)
    }
}

impl ControlCenter {
    pub fn new() -> (Self, Command<Message>) {
        Self::new_internal(true)
    }

    pub fn new_embedded(_config: MsuiConfig) -> (Self, Command<Message>) {
        Self::new_internal(false)
    }

    fn new_internal(is_standalone: bool) -> (Self, Command<Message>) {
        let config = MsuiConfig::load_or_default();
        let battery_info = BatteryMonitor::new().read();
        let mut sys_mon = SystemMonitor::new();
        let system_metrics = sys_mon.sample();
        let audio_info = AudioMonitor::read();
        let brightness_monitor = BrightnessMonitor::new();
        let brightness_info = brightness_monitor.read();
        let network_info = NetworkMonitor::read();
        let bluetooth_info = BluetoothManager::read();
        let is_dnd = DndManager::is_dnd_enabled();
        let is_night_light = NightLightManager::is_active();
        let night_light_temp = NightLightManager::get_temperature();
        let active_profile = PowerProfileManager::get_profile();
        let vpn_status = VpnManager::status();
        let focus_mode = FocusModeManager::is_active();
        let weather = WeatherManager::read_or_trigger_refresh();

        let active_tab = if INITIAL_TAB.load(std::sync::atomic::Ordering::Relaxed) {
            ControlCenterTab::TopBarSettings
        } else {
            ControlCenterTab::QuickSettings
        };

        let state = Self {
            active_tab,
            config,
            battery_info,
            system_metrics,
            audio_info,
            brightness_info,
            brightness_monitor,
            network_info,
            bluetooth_info,
            is_dnd,
            is_night_light,
            night_light_temp,
            active_profile,
            vpn_status,
            focus_mode,
            weather,
            is_standalone,
            should_close: false,
        };

        (state, Command::none())
    }

    pub fn should_close(&self) -> bool {
        self.should_close
    }

    pub fn reset_should_close(&mut self) {
        self.should_close = false;
    }

    pub fn reset(&mut self) -> Command<Message> {
        self.should_close = false;
        Command::done(Message::Refresh)
    }

    pub fn set_tab(&mut self, tab: ControlCenterTab) {
        self.active_tab = tab;
    }

    pub fn namespace() -> String {
        "msui-control-center".to_string()
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        event::listen().map(Message::IcedEvent)
    }

    pub fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::SwitchTab(tab) => {
                self.active_tab = tab;
            }
            Message::SetBarStyle(style) => {
                self.config.bar.style = style;
                let _ = self.config.save_to_default_path();
            }
            Message::SetBarTransparency(transparency) => {
                self.config.bar.transparency = transparency;
                let _ = self.config.save_to_default_path();
            }
            Message::SetWorkspaceCount(count) => {
                self.config.bar.workspace_count = count.clamp(1, 10);
                let _ = self.config.save_to_default_path();
            }
            Message::ToggleBarModule(module) => {
                module.toggle(&mut self.config.bar);
                let _ = self.config.save_to_default_path();
            }
            Message::EnableAllBarModules => {
                let b = &mut self.config.bar;
                b.show_brand = true;
                b.show_workspaces = true;
                b.show_media = true;
                b.show_clock = true;
                b.show_weather = true;
                b.show_reminders_badge = true;
                b.show_network = true;
                b.show_audio = true;
                b.show_brightness = true;
                b.show_cpu = true;
                b.show_memory = true;
                b.show_storage = true;
                b.show_battery = true;
                b.show_bluetooth = true;
                b.show_wallpaper = true;
                b.show_theme = false;
                b.show_reminders_btn = true;
                b.show_screenshot = true;
                b.show_clipboard = true;
                b.show_notifications = true;
                b.show_control_center = true;
                b.show_settings = true;
                b.show_terminal = true;
                b.show_power = true;
                let _ = self.config.save_to_default_path();
            }
            Message::MinimalBarPreset => {
                let b = &mut self.config.bar;
                b.show_brand = true;
                b.show_workspaces = true;
                b.show_media = false;
                b.show_clock = true;
                b.show_weather = false;
                b.show_reminders_badge = true;
                b.show_network = true;
                b.show_audio = true;
                b.show_brightness = false;
                b.show_cpu = false;
                b.show_memory = false;
                b.show_storage = false;
                b.show_battery = true;
                b.show_bluetooth = false;
                b.show_wallpaper = false;
                b.show_theme = false;
                b.show_reminders_btn = false;
                b.show_screenshot = false;
                b.show_clipboard = false;
                b.show_notifications = true;
                b.show_control_center = true;
                b.show_settings = true;
                b.show_terminal = false;
                b.show_power = true;
                let _ = self.config.save_to_default_path();
            }
            Message::ToggleWifi => {
                let turn_on = !self.network_info.wifi_enabled;
                self.network_info.wifi_enabled = turn_on;
                if !turn_on {
                    self.network_info.is_connected = false;
                    self.network_info.ssid = None;
                }
                return Command::perform(
                    async move {
                        let _ = msui_core::network::WifiManager::set_radio_enabled(turn_on).await;
                    },
                    |_| Message::Refresh,
                );
            }
            Message::OpenWifiManager => {
                spawn_detached("wifi");
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::ToggleBluetooth => {
                self.bluetooth_info.is_powered = !self.bluetooth_info.is_powered;
                return Command::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            BluetoothManager::toggle_power();
                            std::thread::sleep(std::time::Duration::from_millis(250));
                        })
                        .await
                        .ok();
                    },
                    |_| Message::Refresh,
                );
            }
            Message::OpenBluetoothManager => {
                spawn_detached("bluetooth");
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::ToggleVpn => {
                return Command::perform(
                    tokio::task::spawn_blocking(VpnManager::toggle_default),
                    |_| Message::Refresh,
                );
            }
            Message::OpenVpnManager => {
                spawn_detached("vpn");
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::ToggleFocusMode => {
                self.focus_mode = FocusModeManager::toggle();
                self.is_dnd = DndManager::is_dnd_enabled();
                self.active_profile = PowerProfileManager::get_profile();
            }
            Message::OpenWeatherMenu => {
                spawn_detached("weather");
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::ToggleNightLight => {
                let new_state = NightLightManager::toggle();
                self.is_night_light = new_state;
            }
            Message::OpenDisplayManager => {
                spawn_detached("display");
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::OpenStorageManager => {
                spawn_detached("storage");
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::OpenMediaManager => {
                spawn_detached("media");
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::OpenReminderManager => {
                spawn_detached("reminder");
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::OpenAppDrawer => {
                spawn_detached("drawer");
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::OpenClipboardManager => {
                spawn_detached("clipboard");
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::OpenFShare => {
                let _ = std::process::Command::new("localsend").spawn();
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::OpenBtop => {
                let term = &self.config.launcher.terminal;
                SystemControl::launch_btop(term);
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::OpenSettingsPanel => {
                spawn_detached("settings");
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::ToggleDnd => {
                self.is_dnd = DndManager::toggle_dnd();
            }
            Message::ToggleMute => {
                AudioMonitor::toggle_mute();
                self.audio_info.is_muted = !self.audio_info.is_muted;
            }
            Message::VolumeChanged(vol) => {
                AudioMonitor::set_volume(vol);
                self.audio_info.volume_percent = vol;
                self.audio_info.is_muted = false;
            }
            Message::VolumeStep(delta) => {
                if delta > 0 {
                    AudioMonitor::increase_volume(delta as u8);
                } else {
                    AudioMonitor::decrease_volume((-delta) as u8);
                }
                self.audio_info = AudioMonitor::read();
            }
            Message::BrightnessChanged(val) => {
                BrightnessMonitor::set(val);
                self.brightness_info = self.brightness_monitor.read();
            }
            Message::BrightnessStep(delta) => {
                if delta > 0 {
                    BrightnessMonitor::increase(delta as u8);
                } else {
                    BrightnessMonitor::decrease((-delta) as u8);
                }
                self.brightness_info = self.brightness_monitor.read();
            }
            Message::SetPowerProfile(prof) => {
                PowerProfileManager::set_profile(prof);
                self.active_profile = prof;
            }
            Message::LockScreen => {
                SystemControl::lock();
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::SuspendSystem => {
                SystemControl::suspend();
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::RebootSystem => {
                SystemControl::reboot();
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::PowerOffSystem => {
                SystemControl::poweroff();
                if self.is_standalone {
                    std::process::exit(0);
                } else {
                    self.should_close = true;
                }
            }
            Message::Refresh => {
                self.battery_info = BatteryMonitor::new().read();
                let mut sys_mon = SystemMonitor::new();
                self.system_metrics = sys_mon.sample();
                self.audio_info = AudioMonitor::read();
                self.brightness_info = self.brightness_monitor.read();
                self.network_info = NetworkMonitor::read();
                self.bluetooth_info = BluetoothManager::read();
                self.is_dnd = DndManager::is_dnd_enabled();
                self.is_night_light = NightLightManager::is_active();
                self.night_light_temp = NightLightManager::get_temperature();
                self.active_profile = PowerProfileManager::get_profile();
                self.vpn_status = VpnManager::status();
                self.focus_mode = FocusModeManager::is_active();
                self.weather = WeatherManager::read_or_trigger_refresh();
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
        let is_frosted = self.config.bar.is_frosted();

        // --- 1. Header: Quick Settings Title, Settings & Close ---
        let title_icon = text("󰒓").size(18);
        let title_label = text("Quick Settings").size(15);
        let header_left = row![title_icon, title_label].spacing(8).align_y(Alignment::Center);

        let settings_btn = button(
            row![text("⚙").size(12), text("Settings").size(11)]
                .spacing(4)
                .align_y(Alignment::Center),
        )
        .style(button::secondary)
        .padding([3, 8])
        .on_press(Message::OpenSettingsPanel);

        let close_btn = button(text("✕").size(12))
            .style(button::danger)
            .padding([3, 8])
            .on_press(Message::Close);

        let header = row![header_left, space().width(Length::Fill), settings_btn, close_btn]
            .spacing(6)
            .align_y(Alignment::Center);

        // --- 2. Quick Toggles Grid (2 columns x 3 rows) ---
        // Pill 1: Wi-Fi
        let wifi_active = self.network_info.is_connected;
        let wifi_name = self.network_info.ssid.clone().unwrap_or_else(|| "Off".into());
        let wifi_btn = button(
            row![
                text(if wifi_active { "󰖩" } else { "󰖪" }).size(16),
                column![
                    text("Wi-Fi").size(12),
                    text(if wifi_active { wifi_name } else { "Disconnected".into() }).size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_style(wifi_active, is_frosted))
        .padding([8, 10])
        .on_press(Message::ToggleWifi);

        let wifi_detail = button(text("󰅂").size(12))
            .style(toggle_tile_style(false, is_frosted))
            .padding([8, 6])
            .on_press(Message::OpenWifiManager);

        let wifi_group = row![wifi_btn, wifi_detail].spacing(2);

        // Pill 2: Bluetooth
        let bt_active = self.bluetooth_info.is_powered;
        let bt_sub = if !bt_active {
            "Off".to_string()
        } else if let Some(d) = self.bluetooth_info.connected_devices.first() {
            d.name.clone()
        } else {
            "No devices".to_string()
        };
        let bt_btn = button(
            row![
                text(if bt_active { "󰂯" } else { "󰂲" }).size(16),
                column![
                    text("Bluetooth").size(12),
                    text(bt_sub).size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_style(bt_active, is_frosted))
        .padding([8, 10])
        .on_press(Message::ToggleBluetooth);

        let bt_detail = button(text("󰅂").size(12))
            .style(toggle_tile_style(false, is_frosted))
            .padding([8, 6])
            .on_press(Message::OpenBluetoothManager);

        let bt_group = row![bt_btn, bt_detail].spacing(2);

        let row_toggles_1 = row![wifi_group, bt_group].spacing(8);

        // Pill 3: Night Light
        let nl_btn = button(
            row![
                text("󰌵").size(16),
                column![
                    text("Night Light").size(12),
                    text(if self.is_night_light { format!("{}K Active", self.night_light_temp) } else { "Off".into() }).size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_style(self.is_night_light, is_frosted))
        .padding([8, 10])
        .on_press(Message::ToggleNightLight);

        // Pill 4: Do Not Disturb
        let dnd_btn = button(
            row![
                text(if self.is_dnd { "󰂛" } else { "󰂚" }).size(16),
                column![
                    text("Do Not Disturb").size(12),
                    text(if self.is_dnd { "Muted" } else { "Alerts On" }).size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_custom_style(self.is_dnd, true, is_frosted))
        .padding([8, 10])
        .on_press(Message::ToggleDnd);

        let row_toggles_2 = row![nl_btn, dnd_btn].spacing(8);

        // Pill 5: Audio Mute
        let is_muted = self.audio_info.is_muted;
        let mute_sub = if is_muted {
            "Muted".to_string()
        } else {
            format!("{}%", self.audio_info.volume_percent)
        };
        let mute_btn = button(
            row![
                text(if is_muted { "󰝟" } else { "󰕾" }).size(16),
                column![
                    text("Audio Mute").size(12),
                    text(mute_sub).size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_custom_style(is_muted, true, is_frosted))
        .padding([8, 10])
        .on_press(Message::ToggleMute);

        // Pill 6: Displays Manager Shortcut
        let disp_btn = button(
            row![
                text("󰍹").size(16),
                column![
                    text("Displays").size(12),
                    text("Modes & Scale").size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_style(false, is_frosted))
        .padding([8, 10])
        .on_press(Message::OpenDisplayManager);

        let row_toggles_3 = row![mute_btn, disp_btn].spacing(8);

        // Pill 7: Storage & Removable Drives Shortcut
        let storage_btn = button(
            row![
                text("󰋊").size(16),
                column![
                    text("Storage").size(12),
                    text("Drives & USB").size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_style(false, is_frosted))
        .padding([8, 10])
        .on_press(Message::OpenStorageManager);

        // Pill 8: Media Player Shortcut
        let media_btn = button(
            row![
                text("󰝚").size(16),
                column![
                    text("Media").size(12),
                    text("MPRIS Player").size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_style(false, is_frosted))
        .padding([8, 10])
        .on_press(Message::OpenMediaManager);

        let row_toggles_4 = row![storage_btn, media_btn].spacing(8);

        // Pill 9: Reminders & Countdown Timers Shortcut
        let reminder_btn = button(
            row![
                text("󰥔").size(16),
                column![
                    text("Timers").size(12),
                    text("Reminders & Alarms").size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_style(false, is_frosted))
        .padding([8, 10])
        .on_press(Message::OpenReminderManager);

        // Pill 10: App Drawer & Window Switcher Shortcut
        let apps_btn = button(
            row![
                text("󱓞").size(16),
                column![
                    text("Apps & Tasks").size(12),
                    text("Window Switcher").size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_style(false, is_frosted))
        .padding([8, 10])
        .on_press(Message::OpenAppDrawer);

        let row_toggles_5 = row![reminder_btn, apps_btn].spacing(8);

        // Pill 11: Clipboard History Shortcut
        let clip_btn = button(
            row![
                text("󰅌").size(16),
                column![
                    text("Clipboard").size(12),
                    text("History & Pins").size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_style(false, is_frosted))
        .padding([8, 10])
        .on_press(Message::OpenClipboardManager);

        // Pill 12: LocalSend Direct Nearby Sharing Shortcut
        let fshare_btn = button(
            row![
                text("󰅟").size(16),
                column![
                    text("LocalSend").size(12),
                    text("Nearby Share").size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_style(false, is_frosted))
        .padding([8, 10])
        .on_press(Message::OpenFShare);

        let row_toggles_6 = row![clip_btn, fshare_btn].spacing(8);

        // Pill 13: WireGuard / ProtonVPN Toggle + Detail
        let vpn_active = self.vpn_status.active_tunnel.is_some();
        let vpn_sub = if let Some(t) = &self.vpn_status.active_tunnel {
            let country = t.country.as_deref().map(|c| format!(" ({})", c)).unwrap_or_default();
            msui_core::safe_truncate_chars(&format!("{}{}", t.name, country), 18)
        } else if self.vpn_status.tunnels.is_empty() {
            "No Profiles".to_string()
        } else {
            "Disconnected".to_string()
        };
        let vpn_btn = button(
            row![
                text(if vpn_active { "󰦝" } else { "󰒃" }).size(16),
                column![
                    text("VPN").size(12),
                    text(vpn_sub).size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_style(vpn_active, is_frosted))
        .padding([8, 10])
        .on_press(Message::ToggleVpn);

        let vpn_detail = button(text("󰅂").size(12))
            .style(toggle_tile_style(false, is_frosted))
            .padding([8, 6])
            .on_press(Message::OpenVpnManager);

        let vpn_group = row![vpn_btn, vpn_detail].spacing(2);

        // Pill 14: Game / Focus Mode Toggle
        let focus_btn = button(
            row![
                text(if self.focus_mode { "󰊗" } else { "󰮂" }).size(16),
                column![
                    text("Game / Focus").size(12),
                    text(if self.focus_mode { "Perf · DND · No FX" } else { "Normal" }).size(10),
                ].spacing(1),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .width(Length::FillPortion(1))
        .style(toggle_tile_style(self.focus_mode, is_frosted))
        .padding([8, 10])
        .on_press(Message::ToggleFocusMode);

        let row_toggles_7 = row![vpn_group, focus_btn].spacing(8);

        let toggles_box = column![row_toggles_1, row_toggles_7, row_toggles_2, row_toggles_3, row_toggles_4, row_toggles_5, row_toggles_6].spacing(8);

        // --- 3. Sliders Section: Volume & Brightness ---
        let vol_val = self.audio_info.volume_percent.min(100);
        let vol_down = button(text("-").size(12)).style(button::secondary).padding([3, 7]).on_press(Message::VolumeStep(-5));
        let vol_up = button(text("+").size(12)).style(button::secondary).padding([3, 7]).on_press(Message::VolumeStep(5));
        let vol_slider = slider(0..=100, vol_val, Message::VolumeChanged).width(Length::Fill);
        let vol_row = row![
            text("󰕾").size(14),
            vol_down,
            vol_slider,
            vol_up,
            text(format!("{}%", vol_val)).size(11).width(Length::Fixed(36.0)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let bright_val = self.brightness_info.as_ref().map(|b| b.percent).unwrap_or(50);
        let bright_down = button(text("-").size(12)).style(button::secondary).padding([3, 7]).on_press(Message::BrightnessStep(-5));
        let bright_up = button(text("+").size(12)).style(button::secondary).padding([3, 7]).on_press(Message::BrightnessStep(5));
        let bright_slider = slider(1..=100, bright_val, Message::BrightnessChanged).width(Length::Fill);
        let bright_row = row![
            text("󰃠").size(14),
            bright_down,
            bright_slider,
            bright_up,
            text(format!("{}%", bright_val)).size(11).width(Length::Fixed(36.0)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let sliders_card = container(
            column![
                text("Volume & Brightness").size(12),
                vol_row,
                bright_row,
            ].spacing(10)
        )
        .padding(12)
        .style(subcard_style(is_frosted));

        // --- 4. Power Profiles Segmented Control ---
        let prof_saver = button(text("🍃 Saver").size(11))
            .width(Length::FillPortion(1))
            .style(if self.active_profile == PowerProfile::PowerSaver { button::primary } else { button::secondary })
            .padding([4, 6])
            .on_press(Message::SetPowerProfile(PowerProfile::PowerSaver));

        let prof_balanced = button(text("⚖ Balanced").size(11))
            .width(Length::FillPortion(1))
            .style(if self.active_profile == PowerProfile::Balanced { button::primary } else { button::secondary })
            .padding([4, 6])
            .on_press(Message::SetPowerProfile(PowerProfile::Balanced));

        let prof_perf = button(text("⚡ Performance").size(11))
            .width(Length::FillPortion(1))
            .style(if self.active_profile == PowerProfile::Performance { button::primary } else { button::secondary })
            .padding([4, 6])
            .on_press(Message::SetPowerProfile(PowerProfile::Performance));

        let profiles_card = container(
            column![
                text("Power Mode Profile").size(12),
                row![prof_saver, prof_balanced, prof_perf].spacing(6),
            ].spacing(6)
        )
        .padding(10)
        .style(subcard_style(is_frosted));

        // --- 5. Battery & Telemetry Status Card ---
        let (bat_icon, bat_label) = if let Some(bat) = &self.battery_info {
            let icon = if bat.is_charging { "󰂄" } else { "󰁹" };
            let time_str = if let Some(m) = bat.time_remaining_mins {
                format!(" ({}h {}m)", m / 60, m % 60)
            } else {
                "".to_string()
            };
            (icon, format!("{}% {}{}", bat.percentage, if bat.is_charging { "Charging" } else { "" }, time_str))
        } else {
            ("󰚥", "AC Connected".to_string())
        };

        let cpu_str = format!(" CPU: {:.0}%", self.system_metrics.cpu_usage_percent);
        let ram_str = format!("󰍛 RAM: {:.1}G", self.system_metrics.ram_used_mb as f32 / 1024.0);

        let cpu_btn = button(text(cpu_str).size(11))
            .style(button::text)
            .padding([0, 2])
            .on_press(Message::OpenBtop);

        let ram_btn = button(text(ram_str).size(11))
            .style(button::text)
            .padding([0, 2])
            .on_press(Message::OpenBtop);

        let telemetry_card = container(
            row![
                text(bat_icon).size(16),
                text(bat_label).size(11),
                space().width(Length::Fill),
                cpu_btn,
                text("•").size(11),
                ram_btn,
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([8, 12])
        .style(subcard_style(is_frosted));

        // --- 6. Footer Session Actions ---
        let btn_lock = button(text("󰌾 Lock").size(11))
            .width(Length::FillPortion(1))
            .style(button::secondary)
            .padding([5, 6])
            .on_press(Message::LockScreen);

        let btn_suspend = button(text("󰤄 Sleep").size(11))
            .width(Length::FillPortion(1))
            .style(button::secondary)
            .padding([5, 6])
            .on_press(Message::SuspendSystem);

        let btn_reboot = button(text("󰜉 Reboot").size(11))
            .width(Length::FillPortion(1))
            .style(button::secondary)
            .padding([5, 6])
            .on_press(Message::RebootSystem);

        let btn_power = button(text("󰐥 Off").size(11))
            .width(Length::FillPortion(1))
            .style(button::danger)
            .padding([5, 6])
            .on_press(Message::PowerOffSystem);

        let session_row = row![btn_lock, btn_suspend, btn_reboot, btn_power].spacing(6);

        // Weather Forecast Strip
        let weather_strip: Element<'_, Message> = if let Some(w) = &self.weather {
            let t_str = WeatherManager::format_temp(w.temp_c, &self.config.gui.weather_unit);
            button(
                row![
                    text(&w.icon).size(15),
                    text(format!("{}  {}", t_str, w.condition)).size(11),
                    text(format!("• {}", w.location)).size(10),
                    space().width(Length::Fill),
                    text("3-Day 󰅂").size(10),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .style(toggle_tile_style(false, is_frosted))
            .padding([7, 12])
            .on_press(Message::OpenWeatherMenu)
            .into()
        } else {
            button(
                row![
                    text("󰖕").size(15),
                    text("Weather & 3-Day Forecast").size(11),
                    space().width(Length::Fill),
                    text("Open 󰅂").size(10),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .style(toggle_tile_style(false, is_frosted))
            .padding([7, 12])
            .on_press(Message::OpenWeatherMenu)
            .into()
        };

        let content = column![
            header,
            toggles_box,
            sliders_card,
            profiles_card,
            weather_strip,
            telemetry_card,
            session_row,
        ]
        .spacing(10)
        .padding(14);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(modal_card_style(is_frosted))
            .into()
    }
}

fn spawn_detached(cmd: &str) {
    if let Ok(exe) = std::env::current_exe()
        && let Ok(mut child) = std::process::Command::new(exe).arg(cmd).spawn() {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
}
