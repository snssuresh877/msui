use iced::widget::{container, image, space, stack};
use iced::{ContentFit, Element, Length, Task as Command};
use iced_exwlshell::actions::ExwlShellCustomActionWithId;
use iced_exwlshell::layershell::application;
use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer, LayerSize};
use iced_exwlshell::settings::{LayerShellSettings, StartMode};
use msui_core::{ThemeManager, WallpaperManager};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const CROSSFADE_DURATION: Duration = Duration::from_millis(320);

pub fn run_wallpaper_daemon() -> Result<(), iced_exwlshell::Error> {
    let start_mode = if let Some(target) = msui_core::DisplayManager::get_primary_monitor_name() {
        StartMode::TargetScreen(target)
    } else {
        StartMode::Active
    };

    application(
        WallpaperDaemon::new,
        WallpaperDaemon::namespace,
        WallpaperDaemon::update,
        WallpaperDaemon::view,
    )
    .theme(ThemeManager::current_theme())
    .layer_settings(LayerShellSettings {
        size: LayerSize::FILL,
        anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
        layer: Layer::Background,
        keyboard_interactivity: KeyboardInteractivity::None,
        exclusive_zone: -1,
        start_mode,
        ..Default::default()
    })
    .subscription(WallpaperDaemon::subscription)
    .run()
}

async fn load_wallpaper_handle(path: PathBuf) -> (PathBuf, image::Handle) {
    let p = path.clone();
    let handle = tokio::task::spawn_blocking(move || {
        if let Some((w, h, pixels)) = WallpaperManager::decode_rgba(&p) {
            image::Handle::from_rgba(w, h, pixels)
        } else {
            image::Handle::from_path(&p)
        }
    })
    .await
    .unwrap_or_else(|_| image::Handle::from_path(&path));

    (path, handle)
}

pub struct WallpaperDaemon {
    current_path: Option<PathBuf>,
    pending_path: Option<PathBuf>,
    previous_handle: Option<image::Handle>,
    current_handle: Option<image::Handle>,
    transition_start: Option<Instant>,
}

#[derive(Debug, Clone)]
pub enum Message {
    CheckFile,
    ImageLoaded(PathBuf, image::Handle),
    AnimateStep,
}

impl TryInto<ExwlShellCustomActionWithId> for Message {
    type Error = Self;
    fn try_into(self) -> Result<ExwlShellCustomActionWithId, Self::Error> {
        Err(self)
    }
}

impl WallpaperDaemon {
    pub fn new() -> (Self, Command<Message>) {
        let current_path = WallpaperManager::get_current();
        let initial = current_path.as_ref().map(|p| {
            if let Some((w, h, pixels)) = WallpaperManager::decode_rgba(p) {
                image::Handle::from_rgba(w, h, pixels)
            } else {
                image::Handle::from_path(p)
            }
        });

        (
            Self {
                current_path,
                pending_path: None,
                previous_handle: None,
                current_handle: initial,
                transition_start: None,
            },
            Command::none(),
        )
    }

    pub fn namespace() -> String {
        String::from("msui-wallpaper-daemon")
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        let watch = iced::time::every(Duration::from_secs(5)).map(|_| Message::CheckFile);
        if self.transition_start.is_some() {
            let anim = iced::time::every(Duration::from_millis(16)).map(|_| Message::AnimateStep);
            iced::Subscription::batch([watch, anim])
        } else {
            watch
        }
    }

    pub fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::CheckFile => {
                if let Some(latest) = WallpaperManager::get_current()
                    && self.current_path.as_ref() != Some(&latest)
                    && self.pending_path.as_ref() != Some(&latest)
                {
                    self.pending_path = Some(latest.clone());
                    return Command::perform(load_wallpaper_handle(latest), |(path, handle)| {
                        Message::ImageLoaded(path, handle)
                    });
                }
            }
            Message::ImageLoaded(path, handle) => {
                // Ignore stale loads if a newer switch was requested
                if self.pending_path.as_ref() != Some(&path) {
                    return Command::none();
                }
                self.pending_path = None;
                self.current_path = Some(path);

                if let Some(old) = self.current_handle.take() {
                    self.previous_handle = Some(old);
                    self.transition_start = Some(Instant::now());
                } else {
                    self.previous_handle = None;
                    self.transition_start = None;
                }
                self.current_handle = Some(handle);
            }
            Message::AnimateStep => {
                if let Some(start) = self.transition_start
                    && start.elapsed() >= CROSSFADE_DURATION
                {
                    self.transition_start = None;
                    self.previous_handle = None;
                }
            }
        }
        Command::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        match (&self.previous_handle, &self.current_handle, self.transition_start) {
            (Some(prev), Some(curr), Some(start)) => {
                let raw_t = (start.elapsed().as_secs_f32() / CROSSFADE_DURATION.as_secs_f32())
                    .clamp(0.0, 1.0);
                // Smooth ease-out cubic fade on top layer over opaque previous wallpaper
                let alpha = 1.0 - (1.0 - raw_t).powi(3);

                let prev_img = image(prev.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover);
                let next_img = image(curr.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover)
                    .opacity(alpha);

                stack![prev_img, next_img]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            }
            (_, Some(handle), _) => image(handle.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Cover)
                .into(),
            _ => container(space())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(container::transparent)
                .into(),
        }
    }
}
