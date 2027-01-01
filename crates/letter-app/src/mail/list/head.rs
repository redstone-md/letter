use gpui::{AnyElement, Context, Div, FontWeight, SharedString, Window, div, prelude::*};
use letter_core::Place;
use letter_mail::{FolderRole, MailScope};
use letter_settings::Layout;
use rust_i18n::t;

use super::ListPane;
use crate::{
    accounts::account_stamp,
    attention::new_button,
    command::search_line,
    session::Session,
    shared::{
        palette::Palette,
        plural::plural,
        ui::{Button, Chip, IconButton, IconName, TypeScale, dp},
    },
};

/// The places of mail with their icons, in the order of their weight.
const PLACES: [(Place, &str, IconName); 5] = [
    (Place::NeedsMe, "place.needs_me_short", IconName::Inbox),
    (Place::Unclear, "place.unclear", IconName::Info),
    (Place::Later, "place.later", IconName::Clock),
    (Place::Quiet, "place.quiet", IconName::Bell),
    (Place::Spam, "place.spam", IconName::Spam),
];

impl ListPane {
    /// What the list shows. The sidebar has the search field, unless it is
    /// too narrow for one.
    pub(super) fn head(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let session = self.session.read(cx);
        let is_wide = session.is_wide();
        let is_search = session.is_search();
        let is_at_place = session.is_at_place() && session.mail.query.is_empty();
        let line = div()
            .min_h(dp(52.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.));
        let places = is_at_place.then(|| self.places(cx));
        // A narrow window has no room for them beside the search.
        let has_chips_below = session.has_chips() && (!is_wide || session.is_cramped);
        let has_chips_beside = session.has_chips() && !has_chips_below;
        // Chips and the words of the button need more than most windows have.
        let is_short = has_chips_beside && window.viewport_size().width < window.rem_size() * 95.;
        let line = if is_wide {
            line.map(|this| match places {
                Some(places) => this.child(places.flex_1()),
                None if is_search => this.child(search_line(&self.session, cx).flex_1().min_w_0()),
                None => this
                    // It would lie under the chips otherwise.
                    .child(
                        self.title(session, cx)
                            .when(has_chips_beside, |title| title.flex_none()),
                    )
                    .children(has_chips_beside.then(|| self.chips(cx).py(dp(6.))))
                    .child(div().flex_1()),
            })
            .child(self.new_mail(session, true, is_short))
            .children(self.switches(session, cx))
            .when(!session.is_cramped, |this| {
                this.child(self.layout_switch(cx))
            })
        } else {
            line.map(|this| {
                if is_search {
                    this.child(search_line(&self.session, cx).flex_1().min_w_0())
                } else {
                    this.child(self.title(session, cx).flex_1())
                }
            })
            .child(self.new_mail(session, false, false))
            .children(self.switches(session, cx))
            .when(!session.is_messenger() && !session.is_cramped, |this| {
                this.child(self.layout_switch(cx))
            })
        };
        let below = (!is_wide || has_chips_below).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(dp(8.))
                .when(is_at_place && !is_wide, |this| {
                    this.child(self.places(cx).pb(dp(8.)))
                })
                .when(has_chips_below, |this| {
                    this.child(self.chips(cx).ml(dp(-10.)).pb(dp(8.)))
                })
        });
        div()
            .debug_selector(|| "list-head".into())
            .flex_none()
            .pl(dp(if is_wide { 24. } else { 16. }))
            .pr(dp(if is_wide { 24. } else { 12. }))
            .border_b_1()
            .border_color(Palette::of(cx).border)
            .child(line)
            .children(below)
    }

    /// Lists what came since the list was opened. Its room is always kept beside
    /// chips, which would go on in a second line otherwise.
    fn new_mail(&self, session: &Session, is_reserved: bool, is_short: bool) -> Div {
        let count = session.unlisted();
        let shown = self.session.clone();
        let button = (count > 0).then(|| {
            new_button(count, is_short, false, move |_, _, cx| {
                shown.update(cx, Session::list_new);
            })
            .debug_selector(|| "list-new".into())
        });
        // The words of a number with three digits, whatever the language.
        let room = is_reserved.then(|| {
            let words = if is_short {
                "555".to_owned()
            } else {
                plural("now.new", 555)
            };
            let line = div().invisible().h_0().px(dp(11.)).whitespace_nowrap();
            // An icon takes 16 and the gap after it 8.
            line.when(is_short, |line| line.pl(dp(35.)))
                .font_weight(FontWeight::MEDIUM)
                .child(words)
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .items_end()
            .children(room)
            .children(button)
    }

    fn title(&self, session: &Session, cx: &Context<Self>) -> Div {
        let mail = &session.mail;
        let title = if session.is_messenger() {
            t!("view.messenger").into_owned()
        } else {
            session.scope_title()
        };
        let account = mail.account_filter.as_ref();
        let is_overview = matches!(
            mail.scope,
            MailScope::Role {
                account: None,
                role: FolderRole::Inbox
            }
        ) && mail.query.is_empty()
            && !session.is_messenger();
        let owner = account
            .and_then(|id| session.account(id))
            .map_or_else(|| t!("tree.all").into_owned(), |it| it.address.clone());
        div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(dp(10.))
            .children(account.and_then(|id| account_stamp(session, id, 22.)))
            .child(
                div()
                    .flex_none()
                    .map(|this| {
                        if session.is_wide() {
                            this.type_title()
                        } else {
                            this.type_heading()
                        }
                    })
                    .child(title),
            )
            .when(
                !is_overview && (session.is_wide() || account.is_some()),
                |this| {
                    this.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(Palette::of(cx).muted)
                            .child(owner),
                    )
                },
            )
    }

    /// What belongs to one list only: quiet mail in the overview, and the
    /// button that empties the trash.
    fn switches(&self, session: &Session, cx: &Context<Self>) -> Option<AnyElement> {
        let key = session.list_key();
        if key.is_search || session.is_messenger() {
            return None;
        }
        if session.scope_role() == Some(FolderRole::Trash) {
            let empty = cx.listener(|this, _, _, cx| {
                this.session.update(cx, Session::empty_trash);
            });
            return Some(
                Button::new("empty-trash", t!("list.empty_trash").into_owned())
                    .small()
                    .disabled(session.whole_trash().is_none())
                    .on_click(empty)
                    .into_any_element(),
            );
        }
        let is_overview = matches!(
            key.scope,
            MailScope::Role {
                account: None,
                role: FolderRole::Inbox
            }
        );
        is_overview.then(|| {
            let is_on = session.settings.appearance.shows_quiet;
            let toggle = cx.listener(|this, _, _, cx| this.toggle_quiet(cx));
            IconButton::new("quiet", IconName::Bell, t!("list.show_quiet").into_owned())
                .active(is_on)
                .on_click(toggle)
                .into_any_element()
        })
    }

    /// The places of mail as filters, each with its number.
    fn places(&self, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let current = match session.mail.scope {
            MailScope::Place { place, .. } => Some(place),
            _ => None,
        };
        let chips = PLACES
            .into_iter()
            .enumerate()
            .map(|(index, (place, key, symbol))| {
                Chip::new(
                    ("place", index),
                    t!(key).into_owned(),
                    current == Some(place),
                    cx.listener(move |this, _, _, cx| {
                        this.session
                            .update(cx, |session, cx| session.open_place(place, cx));
                    }),
                )
                // They are the first to go when all have to fit in one line.
                .when(!session.is_cramped, |chip| chip.icon(symbol))
                .count(session.attention.in_place(place))
            });
        div()
            .min_w_0()
            .ml(dp(-10.))
            .py(dp(4.))
            .flex()
            .flex_wrap()
            .gap(dp(4.))
            .children(chips)
    }

    fn layout_switch(&self, cx: &Context<Self>) -> IconButton {
        let (symbol, label, layout) = if self.session.read(cx).is_wide() {
            (IconName::Columns, t!("list.split"), Layout::Split)
        } else {
            (IconName::Rows, t!("list.wide"), Layout::List)
        };
        let label = SharedString::from(label.into_owned());
        IconButton::new("layout", symbol, label).on_click(cx.listener(move |this, _, _, cx| {
            this.session
                .update(cx, |session, cx| session.set_layout(layout, cx));
        }))
    }
}
