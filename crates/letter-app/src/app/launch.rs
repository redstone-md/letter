use std::sync::Arc;

use futures::channel::mpsc;
use gpui::{
    App, Bounds, Entity, QuitMode, Task, TitlebarOptions, WindowBounds, WindowDecorations,
    WindowHandle, WindowOptions, point, prelude::*, px, size,
};
use letter_core::{AppPaths, TomlFile};
use letter_language::{Language, system_language};
use letter_settings::{Settings, ThemeCatalog};

use super::{
    keys::bind_keys,
    presence::{
        self, APP_ID, APP_NAME, Wish,
        instance::{Claim, claim},
    },
    services::Services,
};
use crate::{
    session::Session,
    shared::{assets::Assets, palette::Palette},
    workspace::Workspace,
};

/// Sample mail in one window, which nothing outlives.
pub fn run_demo(language: Option<Language>) -> anyhow::Result<()> {
    let settings = Settings::default();
    set_language(language.map(Language::tag));
    let services = Arc::new(Services::demo(&settings)?);
    start(move |cx| {
        let session = cx.new(|cx| Session::new(services, settings, cx));
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let opened = open_window(&session, cx);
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

/// The real program, once for each data folder. In the background it shows only
/// the icon beside the clock until somebody asks for the window.
pub fn run(in_background: bool) -> anyhow::Result<()> {
    let paths = AppPaths::discover()?;
    let settings = TomlFile::<Settings>::new(paths.settings_file()).load()?;
    set_language(settings.appearance.language.as_deref());
    let (wishes, wished) = mpsc::unbounded();
    // Held until the end of the process.
    let _owner = match claim(paths.data_dir(), &wishes)? {
        Claim::First(owner) => owner,
        Claim::Passed => return Ok(()),
        Claim::Unheard(error) => {
            tracing::error!(%error, "Letter is running but does not answer");
            if !in_background {
                let themes = ThemeCatalog::load(&paths.themes_dir());
                let theme = themes.get(&settings.appearance.theme);
                if let Some(theme) = theme.or(themes.all().first()) {
                    presence::tell_unheard(Palette::from(theme));
                }
            }
            return Ok(());
        }
    };
    let services = Arc::new(Services::online(paths, &settings)?);
    start(move |cx| {
        let session = cx.new(|cx| {
            let mut session = Session::new(services, settings, cx);
            session.presence.wishes = Some(wishes.clone());
            session
        });
        let (watched, quits) = (session.clone(), wishes.clone());
        cx.on_window_closed(move |cx, _| {
            let is_watching = watched.read(cx).is_watching_on();
            if cx.windows().is_empty() && !is_watching {
                let _closed = quits.unbounded_send(Wish::Quit);
            }
        })
        .detach();
        presence::watch(session, (wishes, wished), in_background, cx);
    });
    Ok(())
}

/// Runs the interface until something quits it.
fn start(open: impl FnOnce(&mut App) + 'static) {
    let application = gpui_platform::application()
        .with_assets(Assets)
        .with_quit_mode(QuitMode::Explicit);
    application.run(move |cx| {
        cx.set_app_identity(APP_ID, APP_NAME);
        if let Err(error) = Assets::load_fonts(cx) {
            tracing::warn!(%error, "using the system font");
        }
        bind_keys(cx);
        open(cx);
    });
}

/// Opens the main window. The session goes on when it is closed.
pub fn open_window(
    session: &Entity<Session>,
    cx: &mut App,
) -> Task<anyhow::Result<WindowHandle<Workspace>>> {
    let session = session.clone();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1240.), px(800.)),
            cx,
        ))),
        window_min_size: Some(size(px(860.), px(520.))),
        titlebar: Some(TitlebarOptions {
            title: Some(APP_NAME.into()),
            // The desk reaches to the top edge of the window.
            appears_transparent: true,
            traffic_light_position: Some(point(px(12.), px(13.))),
        }),
        window_decorations: Some(WindowDecorations::Client),
        app_id: Some(APP_ID.into()),
        ..WindowOptions::default()
    };
    cx.open_window(options, |window, cx| {
        let closing = session.clone();
        window.on_window_should_close(cx, move |_, cx| {
            closing.update(cx, |session, cx| session.may_close(cx))
        });
        cx.new(|cx| Workspace::new(session, window, cx))
    })
}

/// Uses the chosen language, or the system's when none is chosen.
pub fn set_language(chosen: Option<&str>) {
    let language = chosen.and_then(Language::from_tag);
    let language = language.filter(|language| language.has_texts());
    let language = language.unwrap_or_else(system_language);
    rust_i18n::set_locale(language.tag());
}
