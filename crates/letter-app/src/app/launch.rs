use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use anyhow::bail;
use futures::channel::mpsc;
use gpui::{
    App, Bounds, Entity, GraphicalEnvironment, QuitMode, Task, TaskExt as _, TitlebarOptions,
    WindowBounds, WindowDecorations, WindowHandle, WindowOptions, WindowingRequest, point,
    prelude::*, px, size,
};
use letter_core::{AppPaths, Loaded, TomlFile};
use letter_language::{Language, system_language};
use letter_settings::{Settings, ThemeCatalog};

use super::{
    keys::bind_keys,
    memory,
    presence::{
        self, APP_ID, APP_NAME, FileTrouble, Wish,
        instance::{Claim, claim},
    },
    services::Services,
};
use crate::{
    session::Session,
    shared::{assets::Assets, palette::Palette, web_page::use_system_browser},
    workspace::Workspace,
};

/// Sample mail in one window, which nothing outlives.
pub fn run_demo(
    language: Option<Language>,
    theme: Option<String>,
    has_tour: bool,
    link: Option<String>,
) -> anyhow::Result<()> {
    let mut settings = Settings::default();
    if let Some(theme) = theme {
        settings.appearance.theme = theme;
    }
    set_language(language.map(Language::tag));
    let services = Arc::new(Services::demo(&settings)?);
    start(move |cx| {
        let session = cx.new(|cx| Session::new(services, settings, cx));
        if has_tour {
            session.update(cx, Session::begin_tour);
        }
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let opened = open_window(&session, cx);
        if let Some(link) = link {
            session.update(cx, |session, cx| session.write_from_link(&link, cx));
        }
        cx.spawn(async move |cx| {
            if let Err(error) = opened.await {
                tracing::error!(%error, "cannot open a window");
                fail();
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    })
}

/// The real program, once for each data folder. In the background it shows only
/// the icon beside the clock until somebody asks for the window. `link` is a
/// `mailto:` link that a browser wants to be written to.
pub fn run(in_background: bool, link: Option<String>) -> anyhow::Result<()> {
    let paths = AppPaths::discover()?;
    let (settings, fault) = settings_of(&paths);
    set_language(settings.appearance.language.as_deref());
    let (wishes, wished) = mpsc::unbounded();
    let wish = link.map_or(Wish::Open(None), Wish::Write);
    // Held until the end of the process.
    let owner = match claim(paths.data_dir(), &wish, &wishes)? {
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
    let services = Arc::new(Services::online(paths, &settings, &owner)?);
    start(move |cx| {
        let session = cx.new(|cx| {
            let mut session = Session::new(services, settings, cx);
            session.presence.wishes = Some(wishes.clone());
            if let Some(fault) = fault {
                session.tell_trouble(fault, cx);
            }
            session
        });
        let (watched, quits) = (session.clone(), wishes.clone());
        cx.on_window_closed(move |cx, _| {
            let is_watching = watched.read(cx).is_watching_on();
            if cx.windows().is_empty() && !is_watching {
                let _closed = quits.unbounded_send(Wish::Quit);
            } else if cx.windows().is_empty() {
                rest_without_window(cx);
            }
        })
        .detach();
        if matches!(wish, Wish::Write(_)) {
            let _closed = wishes.unbounded_send(wish);
        }
        presence::watch(session, (wishes, wished), in_background, cx);
    })
}

/// A mistake in the file must not end the watch, so Letter goes on with what
/// the file held before, or with what a new user gets.
fn settings_of(paths: &AppPaths) -> (Settings, Option<FileTrouble>) {
    let (settings, error, has_copy) =
        match TomlFile::new(paths.settings_file()).load_or_copy(|_| true) {
            Ok(Loaded::File(settings)) => return (settings, None),
            Ok(Loaded::Copy(settings, error)) => (settings, error, true),
            Err(error) => (Settings::default(), error, false),
        };
    tracing::error!(%error, has_copy, "the settings cannot be used");
    (settings, Some(FileTrouble::unreadable(&error, has_copy)))
}

/// Set when the interface could not start.
static HAS_FAILED: AtomicBool = AtomicBool::new(false);

/// Notes that the window did not open, which the exit code then tells.
pub fn fail() {
    HAS_FAILED.store(true, Ordering::Relaxed);
}

/// Runs the interface until something quits it.
fn start(open: impl FnOnce(&mut App) + 'static) -> anyhow::Result<()> {
    let application = gpui_platform::application()
        .with_assets(Assets)
        .with_quit_mode(QuitMode::Explicit);
    let is_hidden = std::env::args().any(|argument| argument == "--background");
    let application = if is_hidden && memory::tries("detach") {
        application.with_windowing(WindowingRequest::Headless)
    } else {
        application
    };
    application.run(move |cx| {
        cx.set_app_identity(APP_ID, APP_NAME);
        if let Err(error) = Assets::load_fonts(cx) {
            tracing::warn!(%error, "using the system font");
        }
        use_system_browser(cx);
        bind_keys(cx);
        open(cx);
    });
    if HAS_FAILED.load(Ordering::Relaxed) {
        bail!("the window did not open");
    }
    Ok(())
}

/// Measures for the time without a window, each only when it is tried.
fn rest_without_window(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_secs(1))
            .await;
        if memory::tries("detach") {
            let detached = cx.update(|cx| cx.request_windowing(WindowingRequest::Headless));
            let detached = detached.await;
            tracing::info!(?detached, "went without the graphics card");
        }
        memory::give_back();
    })
    .detach();
}

/// Opens the main window. The session goes on when it is closed.
pub fn open_window(
    session: &Entity<Session>,
    cx: &mut App,
) -> Task<anyhow::Result<WindowHandle<Workspace>>> {
    let session = session.clone();
    if cfg!(windows) && cx.graphical_environment().is_none() {
        // On Windows this is done when the call returns.
        let windowed = WindowingRequest::Windowed(GraphicalEnvironment::detect());
        cx.request_windowing(windowed).detach_and_log_err(cx);
    }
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
