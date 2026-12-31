//! What is sent to leave a newsletter, before it is sent.

use gpui::{App, Context, Entity, FocusHandle, Focusable, Window, div, prelude::*};
use letter_mail::{UnsubscribeResult, UnsubscribeState};
use rust_i18n::t;

use super::{
    host::Sheet,
    parts::{foot, head},
};
use crate::{
    attention::sheet::Accept,
    session::{
        Session,
        writing::{LEAVING_TIME, LeavingOffer, wish_words},
    },
    shared::{
        palette::Palette,
        ui::{Button, IconName, TypeScale, dp, icon},
        web_page::open_page,
    },
};

pub struct LeavingSheet {
    session: Entity<Session>,
    focus: FocusHandle,
    offer: LeavingOffer,
}

impl LeavingSheet {
    pub fn new(session: Entity<Session>, offer: LeavingOffer, cx: &mut Context<Self>) -> Self {
        Self {
            session,
            focus: cx.focus_handle(),
            offer,
        }
    }

    fn lines(&self) -> Vec<(IconName, String)> {
        let ways = &self.offer.ways;
        let host = |url: &url::Url| url.host_str().unwrap_or_default().to_owned();
        let request = ways.one_click.as_ref().map(|url| {
            let words = t!("newsletters.request", host = host(url));
            (IconName::Send, words.into_owned())
        });
        let letter = ways.letter.as_ref().map(|letter| {
            let to = &letter.to.email;
            let words = match request {
                Some(_) => t!("newsletters.or_letter", to = to, subject = letter.subject),
                None => t!("newsletters.letter", to = to, subject = letter.subject),
            };
            (IconName::Mail, words.into_owned())
        });
        let page = ways.page.as_ref();
        let page = page.filter(|_| request.is_none() && letter.is_none());
        let page = page.map(|url| {
            let words = t!("newsletters.only_page", host = host(url));
            (IconName::ExternalLink, words.into_owned())
        });
        [request, letter, page].into_iter().flatten().collect()
    }

    /// `None` when Letter must not ask once more.
    fn action(&self) -> Option<(&'static str, Act)> {
        let Some(former) = &self.offer.former else {
            return Some(("newsletters.leave", Act::Leave));
        };
        match (former.state, &former.result) {
            (UnsubscribeState::Asking, _) => Some(("newsletters.leave", Act::Confirm)),
            (_, Some(UnsubscribeResult::Page(_))) => Some(("newsletters.open_page", Act::Open)),
            (_, Some(UnsubscribeResult::Refused { .. })) => Some(("newsletters.again", Act::Leave)),
            _ => None,
        }
    }

    fn act(&self, act: Act, cx: &mut App) {
        let former = self.offer.former.as_ref();
        if act == Act::Open
            && let Some(UnsubscribeResult::Page(page)) = former.and_then(|it| it.result.as_ref())
        {
            open_page(page.as_str(), cx);
        }
        let asking = former.map(|it| it.id);
        let offer = self.offer.clone();
        self.session.update(cx, |session, cx| {
            session.end_question(cx);
            match (act, asking) {
                (Act::Leave, _) => session.leave_newsletter(offer, cx),
                (Act::Confirm, Some(id)) => session.confirm_wish(id, cx),
                _ => {}
            }
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Leave,
    /// Letter was closed over it.
    Confirm,
    Open,
}

impl Sheet for LeavingSheet {
    const WIDTH: f32 = 560.;

    fn title(&self) -> String {
        if self.offer.former.is_some() {
            t!("newsletters.former_title").into_owned()
        } else {
            t!("newsletters.title").into_owned()
        }
    }

    fn frame_focus(&self) -> FocusHandle {
        self.focus.clone()
    }
}

impl Focusable for LeavingSheet {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for LeavingSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let action = self.action();
        let is_asked = matches!(action, Some((_, Act::Leave | Act::Confirm)));
        let text = div().px(dp(24.)).pb(dp(16.)).flex().flex_col().gap(dp(10.));
        let former = self.offer.former.as_ref().map(wish_words);
        let text = text.children(former.map(|words| div().child(words)));
        let text = if is_asked {
            let lines = self.lines();
            let what = if lines.len() > 1 {
                t!("newsletters.one_of")
            } else {
                t!("newsletters.what")
            };
            let can_undo = matches!(action, Some((_, Act::Leave)));
            let last = t!("newsletters.final", seconds = LEAVING_TIME.as_secs());
            let note = |words: String| div().text_color(palette.muted).child(words);
            text.child(note(what.into_owned()))
                .children(lines.into_iter().map(|(symbol, words)| {
                    div()
                        .flex()
                        .gap(dp(10.))
                        .child(div().pt(dp(2.)).flex_none().child(icon(
                            symbol,
                            dp(16.),
                            palette.muted,
                        )))
                        .child(div().flex_1().min_w_0().child(words))
                }))
                .child(note(t!("newsletters.quiet").into_owned()).pt(dp(4.)))
                .children(can_undo.then(|| note(last.into_owned()).type_note()))
        } else {
            text
        };
        let main = action.map(|(label, act)| {
            Button::new("leave-newsletter", t!(label))
                .key("Enter")
                .primary()
                .on_click(cx.listener(move |this, _, _, cx| this.act(act, cx)))
        });
        div()
            .track_focus(&self.focus)
            .key_context("LeavingSheet")
            .on_action(cx.listener(move |this, _: &Accept, _, cx| {
                if let Some((_, act)) = action {
                    this.act(act, cx);
                }
            }))
            .type_body()
            .child(head(self.title(), Some(self.offer.who.clone()), cx))
            .child(text)
            .child(foot(&self.session, None, main, cx))
    }
}
