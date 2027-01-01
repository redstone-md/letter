//! The one line above a mail that offers, asks, counts and says what it is.

use gpui::{App, Div, Entity, SharedString, div, prelude::*};
use letter_mail::{Message, MessageId};
use rust_i18n::t;

use super::{
    languages::{has_double, name_in, own_name},
    state::{Choice, MailTranslation, Phase, Translations},
};
use crate::{
    attention::TextLink,
    session::Session,
    shared::{
        palette::Palette,
        plural::plural,
        size::size,
        ui::{IconName, ProgressBar, TypeScale, Working, dp, icon, quiet_line, quiet_line_behind},
    },
};

/// Nothing for a mail that needs no translation and got none.
pub fn translation_line(message: &Message, session: &Entity<Session>, cx: &App) -> Option<Div> {
    let state = session.read(cx);
    let translations = state.area::<Translations>()?;
    let line = Line {
        id: message.id,
        session,
    };
    let Some(mail) = translations.mails.get(&message.id) else {
        let language = state.offered_language(message)?;
        return Some(line.offer(language, cx));
    };
    if !mail.is_shown {
        let from = mail.from.as_deref()?;
        let to = [line.show_again(&mail.to)];
        return Some(line.row(guess(from), to, cx));
    }
    let head = match mail.phase {
        Phase::Listening => line.working(true, t!("translation.working"), [], cx),
        Phase::Unknown => line.row(t!("translation.unknown"), [line.dismiss("cancel")], cx),
        Phase::NoWay => line.no_way(mail, cx),
        Phase::Missing(bytes) => line.download(bytes, translations, state, cx),
        Phase::Open => line.open(mail, translations, cx),
        Phase::Failed => {
            let again = line.link("again", t!("translation.again"), |session, id, cx| {
                session.look_for_way(id, cx);
            });
            line.row(
                t!("translation.failed"),
                [again, line.dismiss("show_original")],
                cx,
            )
        }
    };
    let choices = mail.choice.map(|choice| line.choices(choice, cx));
    Some(head.children(choices))
}

/// How much was left in the words of the sender. It is known at the end, so it
/// stands below the text.
pub fn kept_line(id: MessageId, session: &Entity<Session>, cx: &App) -> Option<Div> {
    let translations = session.read(cx).area::<Translations>()?;
    let is_shown = translations.mails.get(&id).is_some_and(|it| it.is_shown);
    let kept = translations.kept(id);
    (is_shown && kept > 0).then(|| {
        div()
            .pt(dp(8.))
            .type_note()
            .text_color(Palette::of(cx).muted)
            .child(plural("translation.kept", kept as u64))
    })
}

/// What a mail is written in, as sure as Letter can be.
fn guess(language: &str) -> SharedString {
    let name = name_in("in", language);
    if has_double(language) {
        t!("translation.offer_guess", language = name).into()
    } else {
        t!("translation.offer", language = name).into()
    }
}

struct Line<'a> {
    id: MessageId,
    session: &'a Entity<Session>,
}

type Act = fn(&mut Session, MessageId, &mut gpui::Context<Session>);

impl Line<'_> {
    fn link(&self, name: &str, label: impl Into<SharedString>, act: Act) -> TextLink {
        let (session, id) = (self.session.clone(), self.id);
        let name = SharedString::from(format!("translation-{name}-{}", id.0));
        TextLink::new(name, label, move |_, _, cx| {
            session.update(cx, |session, cx| act(session, id, cx));
        })
    }

    fn dismiss(&self, label: &str) -> TextLink {
        let label = match label {
            "cancel" => t!("translation.cancel"),
            _ => t!("translation.show_original"),
        };
        self.link("dismiss", label.into_owned(), |session, id, cx| {
            session.toggle_translation(id, cx);
        })
    }

    fn show_again(&self, to: &str) -> TextLink {
        let label = t!("translation.translate", language = name_in("into", to));
        self.link("translate", label.into_owned(), |session, id, cx| {
            session.toggle_translation(id, cx);
        })
    }

    fn choose(&self, choice: Choice) -> TextLink {
        match choice {
            Choice::To => self.link("other", t!("translation.other"), |session, id, cx| {
                session.ask_translation_language(id, Choice::To, cx);
            }),
            Choice::From => self.link("wrong", t!("translation.wrong"), |session, id, cx| {
                session.ask_translation_language(id, Choice::From, cx);
            }),
        }
    }

    fn row(
        &self,
        words: impl Into<SharedString>,
        links: impl IntoIterator<Item = TextLink>,
        cx: &App,
    ) -> Div {
        quiet_line(IconName::Languages, words, links, cx)
    }

    /// The sign turns while words are on their way. It is there without them
    /// too, so that it does not vanish at once.
    fn working(
        &self,
        is_working: bool,
        words: impl Into<SharedString>,
        links: impl IntoIterator<Item = TextLink>,
        cx: &App,
    ) -> Div {
        let id = ("translating", self.id.0.unsigned_abs());
        let sign = Working::new(id, t!("translation.working")).silent_words();
        let still = icon(IconName::Languages, dp(16.), Palette::of(cx).muted);
        quiet_line_behind(sign.in_place_of(is_working, still), words, links, cx)
    }

    fn offer(&self, language: &str, cx: &App) -> Div {
        let to = super::languages::target(&self.session.read(cx).settings.reading);
        let never = {
            let (session, language) = (self.session.clone(), language.to_owned());
            let name = SharedString::from(format!("translation-never-{}", self.id.0));
            let label = t!("translation.never", language = name_in("from", &language));
            TextLink::new(name, label.into_owned(), move |_, _, cx| {
                session.update(cx, |session, cx| {
                    session.never_offer_translation(&language, cx);
                });
            })
        };
        self.row(guess(language), [self.show_again(&to), never], cx)
    }

    fn no_way(&self, mail: &MailTranslation, cx: &App) -> Div {
        let pair = mail.pair();
        let words = if pair.as_ref().is_some_and(|pair| pair.from == pair.to) {
            t!("translation.same", language = name_in("in", &mail.to))
        } else {
            let from = mail.from.as_deref().unwrap_or_default();
            t!(
                "translation.no_way",
                from = name_in("from", from),
                into = name_in("into", &mail.to)
            )
        };
        let links = [
            self.choose(Choice::To),
            self.choose(Choice::From),
            self.dismiss("cancel"),
        ];
        self.row(words, links, cx)
    }

    /// What will be fetched, how much of it and from whom, before anything is.
    fn download(&self, bytes: u64, all: &Translations, session: &Session, cx: &App) -> Div {
        if let Some(download) = &all.download {
            let words = t!(
                "translation.loading",
                received = size(download.received),
                size = size(download.total)
            );
            let is_ours = download.message == self.id;
            let stop = is_ours.then(|| {
                self.link("stop", t!("translation.stop"), |session, id, cx| {
                    session.stop_language_download(id);
                    cx.notify();
                })
            });
            let id = ("language-download", download.message.0.unsigned_abs());
            let (received, total) = (download.received, download.total);
            let bar = ProgressBar::new(id, words.clone(), received, total).width(dp(160.));
            let line = self.row(words, stop, cx);
            return line.child(div().pl(dp(24.)).py(dp(4.)).child(bar));
        }
        let host = session.services.translation.as_ref();
        let host = host.map_or("", |service| service.host());
        let fetch = self.link("fetch", t!("translation.download"), |session, id, cx| {
            session.download_languages(id, cx);
        });
        let words = t!("translation.missing", size = size(bytes), host = host);
        let links = [fetch, self.choose(Choice::From), self.dismiss("cancel")];
        self.row(words, links, cx)
    }

    fn open(&self, mail: &MailTranslation, all: &Translations, cx: &App) -> Div {
        if mail.work.is_some() && !all.has_begun(self.id) {
            let words = t!("translation.working");
            return self.working(true, words, [self.dismiss("cancel")], cx);
        }
        let from = mail.from.as_deref().unwrap_or_default();
        let done = t!("translation.done", language = name_in("from", from));
        let words = if mail.work.is_some() {
            let working = t!("translation.working");
            match all.progress(self.id) {
                Some((here, asked)) => {
                    let count = t!("bulk.of", count = here, all = asked);
                    format!("{done} {working} {count}")
                }
                None => format!("{done} {working}"),
            }
        } else {
            done.into_owned()
        };
        let rest = mail.rest.map(|_| {
            self.link("rest", t!("translation.rest"), |session, id, cx| {
                session.translate_rest(id, cx);
            })
        });
        let links = [
            Some(self.dismiss("show_original")),
            rest,
            Some(self.choose(Choice::To)),
            Some(self.choose(Choice::From)),
        ];
        self.working(mail.work.is_some(), words, links.into_iter().flatten(), cx)
    }

    /// All languages there are, as their speakers call them.
    fn choices(&self, choice: Choice, cx: &App) -> Div {
        let service = self.session.read(cx).services.translation.clone();
        let known = service.map(|service| {
            let languages = service.catalogue.languages().into_iter();
            languages.map(str::to_owned).collect::<Vec<_>>()
        });
        let links = known.into_iter().flatten().map(|language| {
            let (session, id) = (self.session.clone(), self.id);
            let name = SharedString::from(format!("translation-{language}-{}", id.0));
            TextLink::new(name, own_name(&language), move |_, _, cx| {
                session.update(cx, |session, cx| {
                    session.choose_translation((id, choice), &language, cx);
                });
            })
        });
        div()
            .pl(dp(24.))
            .flex()
            .flex_wrap()
            .gap_x(dp(16.))
            .children(links)
    }
}
