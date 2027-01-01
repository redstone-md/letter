//! Leaving a newsletter from one of its mails, and what became of it.

use gpui::{AnyElement, App, Context, Div, Entity, actions, div, prelude::*};
use letter_mail::{Message, UnsubscribeOffers, UnsubscribeResult, UnsubscribeState};
use rust_i18n::t;

use super::{Reader, dossier::Trust};
use crate::{
    areas::bind_letters,
    session::{Session, writing::wish_words},
    shared::{
        palette::Palette,
        ui::{Button, FaultLine, IconName, Working, dp, icon},
        web_page::open_page,
    },
    workspace::Workspace,
};

actions!(newsletters, [Unsubscribe]);

pub fn bind_keys(cx: &mut App) {
    bind_letters([("u", Box::new(Unsubscribe))], cx);
}

pub fn listen(root: Div, cx: &mut Context<Workspace>) -> Div {
    Workspace::on::<Unsubscribe>(root, Session::ask_to_leave_current, cx)
}

impl Reader {
    /// Only for a sender who is confirmed: an answer tells a stranger that
    /// somebody reads his mail.
    pub(super) fn leave_button(&self, index: usize, message: &Message, cx: &App) -> Option<Button> {
        let letter = self.letter_of(message.id)?;
        let is_offered = !message.outgoing
            && letter.trust() == Trust::Confirmed
            && !UnsubscribeOffers::of(&letter.content.bulk).is_empty();
        let session = self.session.read(cx);
        let is_asked = session.wish_about(&message.account, &letter.content);
        if !is_offered || is_asked.is_some() {
            return None;
        }
        let (session, id) = (self.session.clone(), message.id);
        let button = Button::new(("leave", index), t!("newsletters.leave")).small();
        Some(button.on_click(move |_, _, cx| {
            session.update(cx, |session, cx| session.ask_to_leave(id, cx));
        }))
    }

    pub(super) fn newsletter_note(&self, message: &Message, cx: &App) -> Option<AnyElement> {
        let letter = self.letter_of(message.id)?;
        let session = self.session.read(cx);
        let wish = session.wish_about(&message.account, &letter.content)?;
        let page = match &wish.result {
            Some(UnsubscribeResult::Page(page)) => Some(page.clone()),
            _ => None,
        };
        let open = page.map(|page| {
            let label = t!("newsletters.open_page");
            Button::new(("open-page", message.id.0.unsigned_abs()), label)
                .small()
                .icon(IconName::ExternalLink)
                .on_click(move |_, _, cx| open_page(page.as_str(), cx))
        });
        let palette = Palette::of(cx);
        let is_working = wish.state == UnsubscribeState::Working && wish.result.is_none();
        let id = ("leaving", message.id.0.unsigned_abs());
        let sign = Working::new(id, t!("newsletters.working")).silent_words();
        let paper = icon(IconName::Newspaper, dp(16.), palette.muted);
        let sign = sign.of_a_server().in_place_of(is_working, paper);
        let line = div()
            .flex()
            .items_center()
            .gap(dp(8.))
            .text_color(palette.muted)
            .child(sign)
            .child(div().min_w_0().child(wish_words(wish)))
            .children(open);
        Some(line.into_any_element())
    }
}

/// Asks about newsletters that Letter was closed over before it left them.
pub fn wishes_line(session: &Entity<Session>, cx: &App) -> Vec<AnyElement> {
    let wishes = session.read(cx).asking_wishes().into_iter().enumerate();
    let lines = wishes.map(|(index, wish)| {
        let id = wish.id;
        let answer = |name, label, act: fn(&mut Session, _, &mut Context<Session>)| {
            let session = session.clone();
            Button::new((name, index), t!(label))
                .small()
                .on_click(move |_, _, cx| session.update(cx, |session, cx| act(session, id, cx)))
        };
        let yes = answer("leave-now", "newsletters.leave", Session::ask_again);
        let no = answer("stay-with", "newsletters.no", Session::drop_wish);
        FaultLine::new(wish_words(&wish))
            .action(div().flex().gap(dp(6.)).child(yes).child(no))
            .into_any_element()
    });
    lines.collect()
}
