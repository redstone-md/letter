//! "From …": the address a letter leaves from, why this one, and every other
//! own address one click away.

use gpui::{
    App, Context, Div, Entity, EventEmitter, FocusHandle, SharedString, Window, deferred, div,
    prelude::*, px,
};
use rust_i18n::t;

use crate::{
    accounts::account_stamp,
    session::Session,
    shared::{
        palette::Palette,
        ui::{IconName, TypeScale, dp, float_shadow, icon, inner_ring},
    },
    workspace::Dismiss,
};

/// The user took another address.
pub struct SenderChosen;

/// What decides while the user has not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Reason {
    /// A new letter: the first recipient decides.
    #[default]
    New,
    /// They wrote to this address of the user.
    WrittenTo(String),
    /// None of the user's addresses stands in the mail that is answered.
    Unknown,
}

impl Reason {
    /// They wrote to one of the user's addresses, or to none that is known.
    pub fn of_answer(written_to: Option<String>) -> Self {
        written_to.map_or(Self::Unknown, Self::WrittenTo)
    }
}

pub struct SenderPicker {
    session: Entity<Session>,
    chosen: Option<String>,
    reason: Reason,
    recipient: Option<String>,
    is_open: bool,
    focus: FocusHandle,
    /// Had the keyboard before the list was opened.
    before: Option<FocusHandle>,
    /// Its list opens upwards, for a place at the bottom of the window.
    opens_up: bool,
}

impl EventEmitter<SenderChosen> for SenderPicker {}

impl SenderPicker {
    pub fn new(session: Entity<Session>, opens_up: bool, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self {
            session,
            chosen: None,
            reason: Reason::New,
            recipient: None,
            is_open: false,
            focus: cx.focus_handle(),
            before: None,
            opens_up,
        }
    }

    /// Another letter is on screen, which leaves from `chosen` if that is set.
    pub fn reset(&mut self, chosen: Option<String>, cx: &mut Context<Self>) {
        self.chosen = chosen;
        self.reason = Reason::New;
        self.recipient = None;
        self.is_open = false;
        cx.notify();
    }

    pub fn explain(&mut self, reason: Reason, cx: &mut Context<Self>) {
        self.reason = reason;
        cx.notify();
    }

    pub fn follow_recipient(&mut self, recipient: Option<String>, cx: &mut Context<Self>) {
        if self.recipient != recipient {
            self.recipient = recipient;
            cx.notify();
        }
    }

    pub fn choose(&mut self, address: String, cx: &mut Context<Self>) {
        self.chosen = Some(address);
        self.is_open = false;
        cx.emit(SenderChosen);
        cx.notify();
    }

    /// The own address that the letter would leave from now.
    pub fn address(&self, cx: &App) -> String {
        let session = self.session.read(cx);
        let usual = match &self.reason {
            Reason::WrittenTo(address) => Some(address.clone()),
            Reason::New | Reason::Unknown => None,
        };
        let mut wished = self.chosen.iter().chain(&usual);
        let known = wished.find(|address| session.account_with(address).is_some());
        known.cloned().unwrap_or_else(|| {
            let recipient = self.recipient.as_deref();
            session.sender_for(recipient.filter(|_| self.reason == Reason::New))
        })
    }

    /// Why it is this address, and whether that needs a look.
    fn words(&self, sender: &str, cx: &App) -> Option<(String, bool)> {
        let is_it = |address: &str| address.eq_ignore_ascii_case(sender);
        match &self.reason {
            Reason::WrittenTo(address) if is_it(address) => {
                Some((t!("compose.why.written_to").into_owned(), false))
            }
            Reason::Unknown if self.chosen.is_none() => {
                Some((t!("compose.why.unknown").into_owned(), true))
            }
            Reason::New if self.chosen.is_none() => {
                let recipient = self.recipient.as_deref()?;
                let used = self.session.read(cx).used_with(recipient)?;
                is_it(&used).then(|| (t!("compose.why.used").into_owned(), false))
            }
            _ => None,
        }
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_open = true;
        self.before = window.focused(cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_open = false;
        if let Some(before) = self.before.take() {
            window.focus(&before, cx);
        }
        cx.notify();
    }

    fn choices(&self, current: &str, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let mut own = session.own_senders();
        if let Reason::WrittenTo(address) = &self.reason
            && own
                .iter()
                .all(|(_, known)| !known.eq_ignore_ascii_case(address))
            && let Some(account) = session.account_with(address)
            && let Some(account) = session.account(&account)
        {
            own.push((account, address.clone()));
        }
        let rows = own
            .into_iter()
            .enumerate()
            .map(|(index, (account, address))| {
                let is_chosen = address.eq_ignore_ascii_case(current);
                let chosen = address.clone();
                div()
                    .id(("own-address", index))
                    .role(gpui::Role::MenuItemRadio)
                    .aria_selected(is_chosen)
                    .aria_label(address.clone())
                    .h(dp(32.))
                    .px(dp(10.))
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .cursor_pointer()
                    .tab_index(0)
                    .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
                    .hover(|style| style.bg(palette.hover))
                    .when(is_chosen, |row| row.bg(palette.selected))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.choose(chosen.clone(), cx);
                        this.close(window, cx);
                    }))
                    .children(account_stamp(session, &account.id, 22.))
                    .child(div().truncate().child(SharedString::from(address)))
            });
        let rows: Vec<_> = rows.collect();
        div()
            .id("own-addresses")
            .absolute()
            .map(|list| {
                if self.opens_up {
                    list.bottom(dp(32.))
                } else {
                    list.top(dp(36.))
                }
            })
            .left_0()
            .w(dp(320.))
            .max_h(dp(360.))
            .overflow_y_scroll()
            .occlude()
            .py(dp(4.))
            .rounded(px(7.))
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.close(window, cx)))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .children(rows)
    }
}

impl Render for SenderPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let sender = self.address(cx);
        let session = self.session.read(cx);
        let has_choice = session.own_senders().len() > 1;
        let account = session.account_with(&sender);
        let stamp = account.and_then(|account| account_stamp(session, &account, 20.));
        let words = self.words(&sender, cx);
        let is_doubtful = words.as_ref().is_some_and(|(_, is_doubtful)| *is_doubtful);
        let line = div()
            .id("sender")
            .role(gpui::Role::Button)
            .aria_label(t!("compose.from", address = sender).into_owned())
            .h(dp(28.))
            .px(dp(6.))
            .max_w_full()
            .flex_none()
            .flex()
            .items_center()
            .gap(dp(8.))
            .rounded(px(7.))
            .children(stamp)
            .child(
                div()
                    .truncate()
                    .when(is_doubtful, |this| this.text_color(palette.signal))
                    .child(sender.clone()),
            )
            .when(has_choice, |line| {
                line.cursor_pointer()
                    .hover(|style| style.bg(palette.hover))
                    .tab_index(0)
                    .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
                    .on_click(cx.listener(|this, _, window, cx| this.open(window, cx)))
                    .child(icon(IconName::ChevronDown, dp(14.), palette.muted))
            });
        let why = words.map(|(words, _)| why(words, palette));
        // Half a reason says nothing: without room it goes to a second line,
        // which is out of sight.
        let in_sight = div()
            .h(dp(28.))
            .overflow_hidden()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(dp(8.))
            .child(line)
            .children(why);
        div()
            .relative()
            .min_w_0()
            .type_body()
            .child(in_sight)
            .when(self.is_open, |this| {
                this.child(deferred(self.choices(&sender, cx)).with_priority(1))
            })
    }
}

fn why(words: String, palette: Palette) -> Div {
    div()
        .min_w_0()
        .truncate()
        .type_note()
        .text_color(palette.muted)
        .child(words)
}
