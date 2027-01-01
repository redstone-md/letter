use std::sync::{Arc, Mutex, PoisonError};

use anyhow::anyhow;
use futures::channel::mpsc;
use gpui::{
    AnyWindowHandle, App, Bounds, Entity, QuitMode, Task, TitlebarOptions, WindowBounds,
    WindowDecorations, WindowHandle, WindowOptions, WindowingRequest, point, prelude::*, px, size,
};
use letter_core::{AppPaths, Loaded, TomlFile};
use letter_language::{Language, system_language};
use letter_settings::{Settings, ThemeCatalog};

use super::{
    keys::bind_keys,
    opening,
    presence::{
        self, APP_ID, APP_NAME, FileTrouble, FirstWindow, Wish, Wishes,
        instance::{Claim, claim},
    },
    screenless,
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
    start(false, move |cx| {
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
                fail(no_window());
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
    let owner = match claim(paths.data_dir(), &wish, &wishes)? {
        Claim::First(owner) => Arc::new(owner),
        Claim::Passed => return Ok(()),
        Claim::Unheard(error) => {
            tracing::error!(%error, "Letter is running but does not answer");
            if !in_background && let Some(palette) = palette_of(&paths, &settings) {
                presence::tell_unheard(palette);
            }
            return Ok(());
        }
    };
    // It holds the data folder until the end of the process.
    let held = owner.clone();
    let ended = start(in_background, move |cx| {
        let palette = (!in_background).then(|| {
            let (paths, settings) = (paths.clone(), settings.clone());
            move || palette_of(&paths, &settings)
        });
        let wanted = settings.clone();
        // A new version may have to change the files first, which takes long.
        let services = cx.background_spawn(async move { Services::online(paths, &wanted, &held) });
        opening::prepare(services, palette, cx, move |services, small, cx| {
            let session = cx.new(|cx| {
                let mut session = Session::new(Arc::new(services), settings, cx);
                session.presence.wishes = Some(wishes.clone());
                if let Some(fault) = fault {
                    session.tell_trouble(fault, cx);
                }
                if in_background {
                    session.lose_window();
                }
                session
            });
            end_with_window(&session, &wishes, small, cx);
            if matches!(wish, Wish::Write(_)) {
                let _closed = wishes.unbounded_send(wish);
            }
            let first = if in_background {
                FirstWindow::Unwanted
            } else {
                FirstWindow::Wanted(small)
            };
            presence::watch(session, (wishes, wished), first, cx);
        });
    });
    drop(owner);
    ended
}

/// Letter ends with its last window, or goes on without one.
/// The small window of the start is none that counts: the main one may be just
/// opening when the user closes it.
fn end_with_window(
    session: &Entity<Session>,
    wishes: &Wishes,
    small: Option<AnyWindowHandle>,
    cx: &mut App,
) {
    let small = small.map(|window| window.window_id());
    let (watched, quits) = (session.clone(), wishes.clone());
    cx.on_window_closed(move |cx, closed| {
        if Some(closed) == small || !cx.windows().is_empty() {
            return;
        }
        if watched.read(cx).is_watching_on() {
            screenless::rest(&watched, cx);
        } else {
            let _closed = quits.unbounded_send(Wish::Quit);
        }
    })
    .detach();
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

/// The colours that the user has chosen.
fn palette_of(paths: &AppPaths, settings: &Settings) -> Option<Palette> {
    let themes = ThemeCatalog::load(&paths.themes_dir());
    let theme = themes.get(&settings.appearance.theme);
    theme.or(themes.all().first()).map(Palette::from)
}

/// Why the interface could not start.
static FAULT: Mutex<Option<anyhow::Error>> = Mutex::new(None);

/// Keeps what the exit code and the last words of the program tell.
pub fn fail(fault: anyhow::Error) {
    *FAULT.lock().unwrap_or_else(PoisonError::into_inner) = Some(fault);
}

pub fn no_window() -> anyhow::Error {
    anyhow!("the window did not open")
}

/// How the interface ended.
pub(super) fn outcome() -> anyhow::Result<()> {
    let fault = FAULT.lock().unwrap_or_else(PoisonError::into_inner).take();
    fault.map_or(Ok(()), Err)
}

/// Runs the interface until something quits it.
fn start(in_background: bool, open: impl FnOnce(&mut App) + 'static) -> anyhow::Result<()> {
    let mut application = gpui_platform::application()
        .with_assets(Assets)
        .with_quit_mode(QuitMode::Explicit);
    if in_background && screenless::LETS_GO {
        application = application.with_windowing(WindowingRequest::Headless);
    }
    application.run(move |cx| {
        cx.set_app_identity(APP_ID, APP_NAME);
        if let Err(error) = Assets::load_fonts(cx) {
            tracing::warn!(%error, "using the system font");
        }
        use_system_browser(cx);
        bind_keys(cx);
        open(cx);
    });
    outcome()
}

/// Opens the main window. The session goes on when it is closed.
pub fn open_window(
    session: &Entity<Session>,
    cx: &mut App,
) -> Task<anyhow::Result<WindowHandle<Workspace>>> {
    screenless::wake(session, cx);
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
        session.update(cx, Session::look_anew);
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
