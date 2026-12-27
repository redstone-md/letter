use std::sync::Arc;

use gpui::{
    App, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};
use letter_core::{AppPaths, TomlFile};
use letter_settings::Settings;

use super::services::Services;
use crate::{
    mail::designed,
    session::Session,
    shared::{assets::Assets, keys::main_key, ui::text_field},
    workspace::{self, Workspace},
};

const APP_ID: &str = "md.redstone.letter";

pub fn run(demo: bool) -> anyhow::Result<()> {
    let settings = if demo {
        Settings::default()
    } else {
        let paths = AppPaths::discover()?;
        TomlFile::<Settings>::new(paths.settings_file()).load()?
    };
    set_language(settings.appearance.language.as_deref());
    let services = Arc::new(if demo {
        Services::demo(&settings)?
    } else {
        Services::online(AppPaths::discover()?, &settings)?
    });

    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| {
            if let Err(error) = Assets::load_fonts(cx) {
                tracing::warn!(%error, "using the system font");
            }
            bind_keys(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let session = cx.new(|cx| Session::new(services, settings, cx));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1240.), px(800.)),
                    cx,
                ))),
                window_min_size: Some(size(px(860.), px(520.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Letter".into()),
                    ..TitlebarOptions::default()
                }),
                app_id: Some(APP_ID.into()),
                ..WindowOptions::default()
            };
            let opened = cx.open_window(options, |window, cx| {
                cx.new(|cx| Workspace::new(session, window, cx))
            });
            cx.spawn(async move |cx| {
                if let Err(error) = opened.await {
                    tracing::error!(%error, "cannot open a window");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.activate(true);
        });
    Ok(())
}

/// Uses the chosen language, or the system's when none is chosen.
pub fn set_language(chosen: Option<&str>) {
    let locale = chosen
        .map(str::to_owned)
        .or_else(sys_locale::get_locale)
        .unwrap_or_default();
    let language = if locale.starts_with("ru") { "ru" } else { "en" };
    rust_i18n::set_locale(language);
}

fn bind_keys(cx: &mut App) {
    text_field::bind_keys(cx);
    designed::bind_keys(cx);
    let context = Some(workspace::KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new(main_key!("n"), workspace::Compose, context),
        KeyBinding::new(main_key!("r"), workspace::Synchronize, context),
        KeyBinding::new("f5", workspace::Synchronize, context),
        KeyBinding::new(main_key!("f"), workspace::Search, context),
        KeyBinding::new(main_key!("1"), workspace::ShowMail, context),
        KeyBinding::new(main_key!("2"), workspace::ShowMessenger, context),
        KeyBinding::new(main_key!(","), workspace::ShowSettings, context),
        KeyBinding::new(main_key!("b"), workspace::ToggleSidebar, context),
        KeyBinding::new(
            "enter",
            workspace::OpenCurrent,
            Some("Workspace && !TextField"),
        ),
        KeyBinding::new("escape", workspace::Dismiss, context),
        KeyBinding::new("down", workspace::Next, Some("Workspace && !TextField")),
        KeyBinding::new("up", workspace::Previous, Some("Workspace && !TextField")),
        KeyBinding::new("e", workspace::Archive, Some("Workspace && !TextField")),
        KeyBinding::new("delete", workspace::Delete, Some("Workspace && !TextField")),
        KeyBinding::new("tab", workspace::FocusNext, context),
        KeyBinding::new("shift-tab", workspace::FocusPrevious, context),
    ]);
}
