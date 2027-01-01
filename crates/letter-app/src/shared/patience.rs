//! When a wait is worth a sign. Most waits end before anybody notices them,
//! and a sign that flashes disturbs more than none.

use std::time::{Duration, Instant};

use gpui::{App, BackgroundExecutor, Context, Task};

/// Nothing is shown before.
pub const PATIENCE: Duration = Duration::from_millis(300);
/// A sign that came stays so long, or nobody could read it.
const LEAST: Duration = Duration::from_millis(400);
/// A server that says nothing for so long may never answer.
pub const SILENCE: Duration = Duration::from_secs(20);

/// What a wait looks like now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    None,
    Shown,
    /// Nothing was heard for a long time, so nothing may turn any more.
    Silent,
}

#[derive(Debug, Clone, Copy)]
enum Stage {
    Waiting(Instant),
    Shown(Instant),
}

/// Draws once `at` is over. A timer of the system may be a little early, and
/// nobody would ask again.
fn wake_at<V: 'static>(at: Instant, cx: &Context<V>) -> Task<()> {
    let clock = cx.background_executor().clone();
    cx.spawn(async move |view, cx| {
        while let Some(rest) = at.checked_duration_since(clock.now()) {
            if rest.is_zero() {
                break;
            }
            clock.timer(rest).await;
        }
        view.update(cx, |_, cx| cx.notify()).ok();
    })
}

/// A wait that a state has to know of, and not only the view that draws it. It
/// ends with its work.
pub struct LongWait {
    since: Instant,
    clock: BackgroundExecutor,
    _waking: Task<()>,
}

impl LongWait {
    pub fn begin<V: 'static>(cx: &mut Context<V>) -> Self {
        let clock = cx.background_executor().clone();
        let since = clock.now();
        Self {
            since,
            clock,
            _waking: wake_at(since + PATIENCE, cx),
        }
    }

    /// Whether it is worth a sign by now.
    pub fn is_long(&self) -> bool {
        self.clock.now() >= self.since + PATIENCE
    }
}

/// Kept by the view that draws the sign. Dropping it drops its timer.
#[derive(Default)]
pub struct Patience {
    stage: Option<Stage>,
    heard: Option<Instant>,
    is_replaced: bool,
    is_of_a_server: bool,
    waking: Option<(Instant, Task<()>)>,
}

impl Patience {
    /// The content takes the place of the sign, so it never waits for it.
    pub fn replaced(mut self) -> Self {
        self.is_replaced = true;
        self
    }

    /// Only a server can fall silent.
    pub fn of_a_server(mut self) -> Self {
        self.is_of_a_server = true;
        self
    }

    /// The work said something.
    #[cfg_attr(not(test), expect(dead_code, reason = "no server tells how far it is"))]
    pub fn heard(&mut self, cx: &App) {
        self.heard = Some(cx.background_executor().now());
    }

    /// Called in `render` with whether the work goes on. It draws the view
    /// again when the answer changes by itself, with one timer at a time.
    pub fn sign<V: 'static>(&mut self, waits: bool, cx: &mut Context<V>) -> Sign {
        let now = cx.background_executor().now();
        let (sign, until) = self.look(waits, now);
        match until {
            None => self.waking = None,
            Some(at) if self.waking.as_ref().is_some_and(|(due, _)| *due == at) => {}
            Some(at) => self.waking = Some((at, wake_at(at, cx))),
        }
        sign
    }

    /// The sign, and when it may be another one.
    fn look(&mut self, waits: bool, now: Instant) -> (Sign, Option<Instant>) {
        let stage = *self.stage.get_or_insert(Stage::Waiting(now));
        match stage {
            Stage::Waiting(since) if waits && now < since + PATIENCE => {
                return (Sign::None, Some(since + PATIENCE));
            }
            Stage::Waiting(since) if waits => {
                self.stage = Some(Stage::Shown(now));
                self.heard.get_or_insert(since);
            }
            Stage::Shown(since) if !waits && !self.is_replaced && now < since + LEAST => {
                return (Sign::Shown, Some(since + LEAST));
            }
            Stage::Shown(_) if waits => {}
            _ => {
                (self.stage, self.heard) = (None, None);
                return (Sign::None, None);
            }
        }
        let silent_at = self.heard.filter(|_| self.is_of_a_server);
        match silent_at.map(|heard| heard + SILENCE) {
            Some(at) if now >= at => (Sign::Silent, None),
            at => (Sign::Shown, at),
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Entity, IntoElement, Render, TestAppContext, VisualTestContext, Window, div};

    use super::*;

    struct View {
        patience: Patience,
        waits: bool,
        shown: Sign,
        frames: usize,
    }

    impl Render for View {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.shown = self.patience.sign(self.waits, cx);
            self.frames += 1;
            div()
        }
    }

    fn view(patience: Patience, cx: &mut TestAppContext) -> (Entity<View>, &mut VisualTestContext) {
        cx.add_window_view(|_, _| View {
            patience,
            waits: true,
            shown: Sign::None,
            frames: 0,
        })
    }

    fn after(view: &Entity<View>, millis: u64, cx: &mut VisualTestContext) -> Sign {
        cx.executor().advance_clock(Duration::from_millis(millis));
        cx.run_until_parked();
        view.read_with(cx, |view, _| view.shown)
    }

    fn end(view: &Entity<View>, cx: &mut VisualTestContext) -> Sign {
        view.update(cx, |view, cx| {
            view.waits = false;
            cx.notify();
        });
        after(view, 0, cx)
    }

    /// Nothing may draw the window once the wait is over.
    fn rests(view: &Entity<View>, cx: &mut VisualTestContext) {
        let frames = view.read_with(cx, |view, _| view.frames);
        after(view, 60_000, cx);
        assert_eq!(view.read_with(cx, |view, _| view.frames), frames);
    }

    #[gpui::test]
    fn a_sign_comes_late_and_stays_long_enough_to_be_read(cx: &mut TestAppContext) {
        let (view, cx) = view(Patience::default(), cx);
        assert_eq!(after(&view, 299, cx), Sign::None);
        assert_eq!(after(&view, 1, cx), Sign::Shown);
        assert_eq!(after(&view, 100, cx), Sign::Shown);
        assert_eq!(end(&view, cx), Sign::Shown);
        assert_eq!(after(&view, 299, cx), Sign::Shown);
        assert_eq!(after(&view, 1, cx), Sign::None);
        rests(&view, cx);
    }

    #[gpui::test]
    fn a_short_wait_has_no_sign_and_content_never_waits_for_one(cx: &mut TestAppContext) {
        let (short, cx) = view(Patience::default(), cx);
        after(&short, 200, cx);
        assert_eq!(end(&short, cx), Sign::None);
        rests(&short, cx);

        let (long, cx) = view(Patience::default().replaced(), cx);
        assert_eq!(after(&long, 300, cx), Sign::Shown);
        assert_eq!(end(&long, cx), Sign::None);
        rests(&long, cx);
    }

    #[gpui::test]
    fn only_a_server_falls_silent_and_comes_back(cx: &mut TestAppContext) {
        let (local, cx) = view(Patience::default(), cx);
        after(&local, 300, cx);
        assert_eq!(after(&local, 60_000, cx), Sign::Shown);
        rests(&local, cx);

        let (remote, cx) = view(Patience::default().of_a_server(), cx);
        after(&remote, 300, cx);
        assert_eq!(after(&remote, 19_699, cx), Sign::Shown);
        assert_eq!(after(&remote, 1, cx), Sign::Silent);
        rests(&remote, cx);
        remote.update(cx, |view, cx| {
            view.patience.heard(cx);
            cx.notify();
        });
        assert_eq!(after(&remote, 0, cx), Sign::Shown);
        assert_eq!(after(&remote, 20_000, cx), Sign::Silent);
    }
}
