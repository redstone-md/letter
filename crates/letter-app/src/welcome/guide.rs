//! The way to a mailbox: the steps of its service at the left, the form at the
//! right.

use std::ops::Range;

use gpui::{
    App, Context, Div, FontWeight, HighlightStyle, StyledText, Window, div, prelude::*, px,
    relative,
};
use letter_accounts::MailProvider;
use rust_i18n::t;

use super::{
    Welcome,
    frame::{Page, heading, size},
    ways::NARROW,
};
use crate::{
    accounts::ProviderChoice,
    shared::{
        palette::Palette,
        ui::{Button, IconName, TallStamp, TypeScale, dp, icon},
        web_page::open_page,
    },
};

/// What comes on Google's pages, up to the way back.
const GOOGLE_STEPS: [&str; 5] = [
    "service.gmail.browser.open",
    "service.gmail.browser.choose",
    "service.gmail.browser.unverified",
    "service.gmail.browser.access",
    "service.gmail.browser.back",
];

/// Words in quotation marks are what stands on the page of a service.
fn quoted(text: &str) -> Vec<(Range<usize>, HighlightStyle)> {
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        ..HighlightStyle::default()
    };
    let mut parts = Vec::new();
    let mut open = None;
    for (at, sign) in text.char_indices() {
        let next = at + sign.len_utf8();
        match open {
            Some((from, mark)) if closes(mark, sign, &text[next..]) => {
                parts.push((from..at, bold));
                open = None;
            }
            None if matches!(sign, '«' | '“' | '„' | '”' | '‘') => {
                open = Some((next, sign))
            }
            _ => {}
        }
    }
    parts
}

/// Languages pair their quotation marks differently, and ’ is also an apostrophe.
fn closes(open: char, sign: char, rest: &str) -> bool {
    match open {
        '«' => sign == '»',
        '„' => matches!(sign, '“' | '”'),
        '‘' => sign == '’' && !rest.starts_with(char::is_alphanumeric),
        _ => sign == '”',
    }
}

/// A text of a service with the names of its buttons set apart.
pub fn instruction(text: String) -> StyledText {
    let highlights = quoted(&text);
    StyledText::new(text).with_highlights(highlights)
}

impl Welcome {
    fn chosen(&self, cx: &App) -> Option<ProviderChoice> {
        self.form.read(cx).chosen()
    }

    /// The name of the service in a heading.
    pub(super) fn guide_title(&self, cx: &App) -> String {
        let choice = self.chosen(cx);
        let is_other = choice.is_none_or(|it| !it.letters.starts_with('@'));
        let name = match choice {
            Some(choice) if !choice.is_open() => choice.label(),
            _ if is_other => t!("welcome.own.other_name").into_owned(),
            _ => t!("welcome.own.name").into_owned(),
        };
        t!("welcome.guide.title", service = name).into_owned()
    }

    pub(super) fn guide(&self, window: &Window, cx: &Context<Self>) -> Page {
        let palette = Palette::of(cx);
        let form = self.form.read(cx);
        let provider = form.standing(cx).provider;
        let choice = form.chosen();
        let why = if form.has_one_way(cx) {
            "welcome.why.google"
        } else {
            choice.and_then(|it| it.why).unwrap_or("welcome.own.why")
        };
        let title = self.guide_title(cx);
        let head = div()
            .flex()
            .gap(dp(16.))
            .children(choice.map(|it| TallStamp::new(it.letters, it.color(), 44., 54.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(heading(title, None, cx))
                    .child(
                        div()
                            .mt(dp(4.))
                            .text_color(palette.muted)
                            .child(t!(why).into_owned()),
                    ),
            );
        let explained = if form.is_outlook_unready(cx) {
            div().child(t!("welcome.own.outlook").into_owned())
        } else if self.hides_steps(cx) {
            self.trouble(cx)
        } else {
            self.steps(provider, cx)
        };
        let is_wide = size(window).0 >= NARROW;
        let columns = div()
            .mt(dp(28.))
            .flex()
            .map(|columns| {
                if is_wide {
                    columns.items_start().gap(dp(32.))
                } else {
                    columns.flex_col().gap(dp(24.))
                }
            })
            .child(
                div()
                    .min_w_0()
                    .when(is_wide, |left| left.flex_1().flex_basis(px(0.)))
                    .child(explained),
            )
            .child(
                div()
                    .flex_none()
                    .map(|right| {
                        if is_wide {
                            right.w(relative(0.42)).min_w(dp(280.)).max_w(dp(340.))
                        } else {
                            right.w_full().max_w(dp(440.))
                        }
                    })
                    .child(self.form.clone()),
            );
        let content = div().child(head).child(columns);
        Page::new(content)
            .wide()
            .out(self.out_words(cx), |this, _, cx| this.put_off(cx))
    }

    /// What to do, in order. A domain whose keeper is known gets the steps of
    /// that service.
    fn steps(&self, provider: Option<&'static MailProvider>, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let form = self.form.read(cx);
        let guide = provider.and_then(|it| it.guide);
        let own = ["welcome.own.address", "welcome.own.password"];
        let steps: Vec<_> = match guide {
            _ if form.has_one_way(cx) => GOOGLE_STEPS.map(|key| (key, None)).to_vec(),
            Some(guide) => guide.steps.iter().map(|it| (it.text, it.link)).collect(),
            None => own.map(|key| (key, None)).to_vec(),
        };
        let rows = steps.into_iter().enumerate().map(|(index, (text, link))| {
            let open = link.map(|link| {
                Button::new(("open-page", index), t!("welcome.guide.open"))
                    .small()
                    .icon(IconName::ExternalLink)
                    .on_click(move |_, _, cx| open_page(link, cx))
            });
            div()
                .flex()
                .items_start()
                .gap(dp(12.))
                .child(number(index + 1, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(instruction(t!(text).into_owned()))
                        .children(open.map(|open| div().mt(dp(8.)).flex().child(open))),
                )
        });
        let browser = form.offers_browser(cx).then(|| {
            let busy = form.standing(cx).is_checking || !self.session.read(cx).services.is_online;
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(dp(16.))
                .child(
                    Button::new("browser", t!("welcome.guide.browser"))
                        .large()
                        .icon(IconName::ExternalLink)
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.form.update(cx, |form, cx| form.use_browser(cx));
                        })),
                )
                .child(
                    div()
                        .text_color(palette.muted)
                        .child(t!("welcome.guide.or_password").into_owned()),
                )
        });
        let stuck = guide.is_none().then(|| {
            div()
                .pt(dp(16.))
                .mt(dp(6.))
                .flex()
                .gap(dp(10.))
                .border_t_1()
                .border_color(palette.border)
                .text_color(palette.muted)
                .child(
                    div()
                        .pt(dp(2.))
                        .child(icon(IconName::Question, dp(16.), palette.muted)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(t!("welcome.own.stuck").into_owned()),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap(dp(14.))
            .children(browser)
            .children(rows)
            .children(stuck)
    }
}

fn number(number: usize, cx: &App) -> Div {
    let palette = Palette::of(cx);
    div()
        .size(dp(24.))
        .mt(dp(-2.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(palette.selected)
        .type_note()
        .font_weight(FontWeight::SEMIBOLD)
        .child(number.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_buttons_stand_out_in_every_language() {
        let words = |text: &'static str| {
            let parts = quoted(text).into_iter();
            parts.map(|(range, _)| &text[range]).collect::<Vec<_>>()
        };
        assert_eq!(words("Откройте «Пароли» и «Вход»."), ["Пароли", "Вход"]);
        assert_eq!(words("Open “App passwords”."), ["App passwords"]);
        assert_eq!(
            words("„Sicherheit“ und „Weiter“."),
            ["Sicherheit", "Weiter"]
        );
        assert_eq!(words("Kliknij „Hasła”."), ["Hasła"]);
        assert_eq!(words("Valitse ”Tuo” ja ”Avaa”."), ["Tuo", "Avaa"]);
        assert_eq!(words("Kies ‘Foto’s’ in Google’s menu."), ["Foto’s"]);
        assert!(words("Nothing “open").is_empty());
    }
}
