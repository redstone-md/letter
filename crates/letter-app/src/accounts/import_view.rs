//! How mailboxes of other programs look: those with a password first, those of
//! the browser in one block.

use gpui::{Context, Div, Focusable, FontWeight, Window, div, prelude::*};
use letter_accounts::{AppPassword, MailProvider, SignIn};
use rust_i18n::t;

use super::{
    import_list::{Candidate, EditByHand, ImportList, Search, Secrets},
    import_words::{note, plain, state_words},
};
use crate::{
    attention::TextLink,
    session::Session,
    shared::{
        palette::Palette,
        plural::plural,
        ui::{Button, IconName, Tick, TypeScale, dp, icon, section_title},
    },
};

impl ImportList {
    fn row(&self, index: usize, cx: &Context<Self>) -> Option<Div> {
        let palette = Palette::of(cx);
        let known = self.candidates.get(index)?;
        let address = known.account.address.clone();
        let is_connected = self.is_connected(known, cx);
        let is_open = known.is_chosen && !is_connected;
        let tick = Tick::new(
            ("bring-over", index),
            address.clone(),
            known.is_chosen,
            cx.listener(move |this, on: &bool, _, cx| {
                if let Some(known) = this.candidates.get_mut(index) {
                    known.is_chosen = *on;
                }
                cx.notify();
            }),
        );
        let lead = if is_connected {
            icon(IconName::Check, dp(16.), palette.muted).into_any_element()
        } else {
            tick.into_any_element()
        };
        let head = div()
            .min_h(dp(36.))
            .flex()
            .items_center()
            .gap(dp(10.))
            .child(lead)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .when(!is_open, |this| this.text_color(palette.muted))
                    .child(address),
            )
            .children(
                state_words(known, is_connected)
                    .map(|words| div().flex_none().text_color(palette.muted).child(words)),
            )
            .children(
                known
                    .password
                    .clone()
                    .filter(|_| is_open && !known.is_checking)
                    .map(|field| div().w(dp(190.)).flex_none().child(field)),
            );
        let fault = known.fault.clone().filter(|_| is_open).map(|fault| {
            let account = known.account.clone();
            // Servers that refused a password are the right ones.
            let servers = (!fault.is_login).then(|| {
                TextLink::new(
                    ("by-hand", index),
                    t!("import.by_hand"),
                    cx.listener(move |_, _, _, cx| cx.emit(EditByHand(account.clone()))),
                )
            });
            note(cx)
                .text_color(palette.signal)
                .child(div().min_w_0().child(fault.words))
                .children(servers)
        });
        let help = is_open
            .then(|| self.app_password(index, known, cx))
            .flatten();
        Some(div().child(head).children(fault).children(help))
    }

    /// Where the password that this service takes is made.
    fn app_password(&self, index: usize, known: &Candidate, cx: &Context<Self>) -> Option<Div> {
        let provider = MailProvider::of_address(&known.account.address)?;
        let page = match provider.app_password {
            _ if known.password.is_none() => return None,
            AppPassword::Never => return None,
            AppPassword::WithTwoSteps(page) | AppPassword::Always(page) => page,
        };
        let link = TextLink::new(
            ("make-password", index),
            t!("account.app_password_open"),
            move |_, _, cx| cx.open_url(page),
        );
        Some(
            note(cx)
                .child(t!("import.app_password").into_owned())
                .child(link),
        )
    }

    fn of_service(&self, service: SignIn) -> Vec<usize> {
        let candidates = self.candidates.iter().enumerate();
        candidates
            .filter(|(_, known)| known.service == service)
            .map(|(index, _)| index)
            .collect()
    }

    /// Every mailbox of a service with the one button that signs in to them.
    fn browser_part(&self, service: SignIn, cx: &Context<Self>) -> Option<Div> {
        let rows = self.of_service(service);
        let first = self.candidates.get(*rows.first()?)?.account.clone();
        let session = self.session.read(cx);
        let name = if service == SignIn::Google {
            "Google"
        } else {
            "Microsoft"
        };
        let is_open = rows.iter().any(|index| {
            let known = &self.candidates[*index];
            known.is_chosen && !self.is_connected(known, cx)
        });
        let button = if session.is_signing_in() {
            Button::new(("stop", service as usize), t!("sign_in.cancel"))
                .on_click(cx.listener(|this, _, _, cx| this.stop_sign_in(cx)))
        } else if self.is_registered(service, cx) {
            Button::new(
                ("sign-in-all", service as usize),
                t!("sign_in.with", service = name),
            )
            .icon(IconName::ExternalLink)
            .disabled(!is_open || !session.services.is_online)
            .on_click(cx.listener(move |this, _, _, cx| this.sign_in(service, cx)))
        } else {
            // The form below explains the registration.
            Button::new(("set-up", service as usize), t!("import.set_up"))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(EditByHand(first.clone()))))
        };
        let count = rows.len();
        let head = div()
            .flex()
            .items_center()
            .gap(dp(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(name)
                    .when(count > 1, |this| {
                        this.child(
                            div()
                                .type_note()
                                .text_color(Palette::of(cx).muted)
                                .child(t!("import.one_by_one").into_owned()),
                        )
                    }),
            )
            .child(button);
        let rows = rows.into_iter().filter_map(|index| self.row(index, cx));
        Some(div().pt(dp(8.)).child(head).children(rows))
    }

    fn found(&self, section: Div, cx: &Context<Self>) -> Div {
        let muted = Palette::of(cx).muted;
        let sources = self.sources.join(", ");
        let mailboxes = plural("status.of_mailboxes", self.candidates.len() as u64);
        let title = t!("import.found", source = sources, mailboxes = mailboxes);
        let passwords = self.of_service(SignIn::Password);
        let takes_passwords = !passwords.is_empty();
        let passwords = passwords
            .into_iter()
            .filter_map(|index| self.row(index, cx));
        let services = [SignIn::Google, SignIn::Microsoft];
        let browser = services
            .into_iter()
            .filter_map(|it| self.browser_part(it, cx));
        let left = self.not_signed_in(cx);
        let is_all_here = self.is_all_connected(cx);
        let reading = self.secrets == Secrets::Reading;
        let first_try = self.secrets == Secrets::NotTried;
        let bar = div()
            .pt(dp(8.))
            .flex()
            .items_center()
            .gap(dp(8.))
            // The first press reads the passwords from the other program and
            // connects everything; after that, typed-in ones are connected.
            .when(takes_passwords && !is_all_here && first_try, |bar| {
                bar.child(
                    Button::new("import-passwords", t!("import.with_passwords"))
                        .primary()
                        .disabled(reading || !self.session.read(cx).services.is_online)
                        .on_click(cx.listener(|this, _, _, cx| this.import_with_passwords(cx))),
                )
            })
            .when(takes_passwords && !is_all_here && !first_try, |bar| {
                bar.child(
                    Button::new("connect-all", t!("import.connect"))
                        .primary()
                        .disabled(reading || !self.can_connect(cx))
                        .on_click(cx.listener(|this, _, _, cx| this.connect(cx))),
                )
            })
            .child(
                Button::new("go-on", t!("import.go_on"))
                    .when(is_all_here, Button::primary)
                    .on_click(cx.listener(|this, _, _, cx| this.finish(cx))),
            )
            .children((left > 0).then(|| {
                div()
                    .flex_1()
                    .min_w_0()
                    .type_note()
                    .text_color(muted)
                    .child(plural("import.left", left as u64))
            }));
        let unreadable = (!self.no_passwords.is_empty()).then(|| {
            let programs = self.no_passwords.join(", ");
            plain(
                t!("import.passwords_unreadable", source = programs).into_owned(),
                cx,
            )
        });
        let hint = if takes_passwords {
            t!("import.passwords_hint")
        } else {
            t!("import.hint")
        };
        section
            .child(section_title(title.into_owned(), cx))
            .child(plain(hint.into_owned(), cx))
            .when(reading, |this| {
                this.child(plain(t!("import.reading").into_owned(), cx))
            })
            .child(div().children(passwords).children(browser))
            .children(unreadable)
            .child(bar)
    }
}

impl Render for ImportList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.is_news) {
            self.go_to_first_password(window, cx);
        }
        let title = || section_title(t!("import.title").into_owned(), cx);
        let say = |key: &str| plain(t!(key).into_owned(), cx);
        let section = div().flex().flex_col().gap(dp(8.));
        let section = match self.search {
            Search::NotAsked => section.child(title()).child(say("import.hint")).child(
                div().flex().child(
                    Button::new("scan", t!("import.scan"))
                        .icon(IconName::Import)
                        .on_click(cx.listener(|this, _, _, cx| this.search(cx))),
                ),
            ),
            Search::Running => section.child(title()).child(say("import.searching")),
            Search::Done if self.candidates.is_empty() => {
                section.child(title()).child(say("import.nothing"))
            }
            Search::Done => self.found(section, cx),
        };
        let unusable = self.unusable.iter();
        // Whoever begins on a new computer brings the file of the old one.
        let has_data = self.session.read(cx).has_own_data();
        let letter = Button::new("import-letter", t!("data.from_letter")).on_click(
            cx.listener(|this, _, _, cx| this.session.update(cx, Session::choose_import)),
        );
        section
            .children(unusable.map(|words| plain(words.clone(), cx)))
            .when(has_data, |this| this.child(div().flex().child(letter)))
    }
}

impl ImportList {
    /// Not away from a field somebody is typing into.
    fn go_to_first_password(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut around = window.context_stack().into_iter();
        let first = self.candidates.iter().find_map(|it| it.password.as_ref());
        if let Some(field) = first
            && !around.any(|context| context.contains("TextField"))
        {
            window.focus(&field.focus_handle(cx), cx);
        }
    }
}
