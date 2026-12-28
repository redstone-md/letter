use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px};
use letter_core::Place;
use letter_mail::{FolderRole, MailScope};
use letter_settings::Layout;
use rust_i18n::t;

use super::ListPane;
use crate::{
    accounts::account_stamp,
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, Chip, IconButton, IconName, TypeScale, dp, icon},
    },
};

/// Around the search field, wherever it stands.
pub const SEARCH_CONTEXT: &str = "SearchBox";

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
    pub(super) fn head(&self, cx: &mut Context<Self>) -> Div {
        let session = self.session.read(cx);
        let is_wide = session.is_wide();
        let has_search = session.has_rail();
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
        let line = if is_wide {
            line.map(|this| match places {
                Some(places) => this.child(places.flex_1()),
                None => this
                    .child(self.title(session, cx))
                    .children(has_chips_beside.then(|| self.chips(cx).py(dp(6.))))
                    .child(div().flex_1()),
            })
            .children(self.switches(session, cx))
            .when(has_search, |this| {
                this.child(self.search_box(cx).w(dp(240.)).flex_none())
            })
            .when(!session.is_cramped, |this| {
                this.child(self.layout_switch(cx))
            })
        } else {
            line.child(self.title(session, cx).flex_1())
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
                .when(has_search && !is_wide, |this| {
                    this.child(self.search_box(cx).mb(dp(8.)))
                })
                .when(is_at_place && !is_wide, |this| {
                    this.child(self.places(cx).pb(dp(8.)))
                })
                .when(has_chips_below, |this| {
                    this.child(self.chips(cx).ml(dp(-10.)).pb(dp(8.)))
                })
        });
        div()
            .flex_none()
            .pl(dp(if is_wide { 24. } else { 16. }))
            .pr(dp(if is_wide { 24. } else { 12. }))
            .border_b_1()
            .border_color(Palette::of(cx).border)
            .child(line)
            .children(below)
    }

    fn title(&self, session: &Session, cx: &Context<Self>) -> Div {
        let mail = &session.mail;
        let title = if !mail.query.is_empty() {
            found_words(session)
        } else if session.is_messenger() {
            t!("view.messenger").into_owned()
        } else {
            match &mail.scope {
                MailScope::Role {
                    account: None,
                    role: FolderRole::Inbox,
                } => t!("tree.all").into_owned(),
                MailScope::Role { role, .. } => {
                    t!(format!("folder.{}", role.as_str())).into_owned()
                }
                MailScope::Folder(id) => mail
                    .folders
                    .iter()
                    .find(|folder| folder.id == *id)
                    .map(|folder| folder.display_name.clone())
                    .unwrap_or_default(),
                MailScope::Place { .. } => t!("view.now").into_owned(),
                MailScope::Spam { .. } => t!("folder.spam").into_owned(),
                MailScope::Unread { .. } => t!("first_look.older").into_owned(),
            }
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
        if session.is_in_trash() {
            let is_empty = session.mail.rows.len() == 0;
            let empty = cx.listener(|this, _, _, cx| {
                this.session.update(cx, Session::empty_trash);
            });
            return Some(
                Button::new("empty-trash", t!("list.empty_trash").into_owned())
                    .small()
                    .disabled(is_empty)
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

    fn search_box(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        div()
            .key_context(SEARCH_CONTEXT)
            .h(dp(32.))
            .px(dp(10.))
            .flex()
            .items_center()
            .gap(dp(8.))
            .rounded(px(7.))
            .bg(palette.raised)
            .border_1()
            .border_color(palette.border)
            .child(icon(IconName::Search, dp(16.), palette.muted))
            .child(div().flex_1().min_w_0().child(self.search.clone()))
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

/// "Found 12", "Found more than 1 000", when the list ends before.
fn found_words(session: &Session) -> String {
    let count = grouped(session.mail.messages.len() as u64);
    match session.mail.is_cut {
        true => t!("list.found_many", count = count),
        false => t!("list.found", count = count),
    }
    .into_owned()
}
