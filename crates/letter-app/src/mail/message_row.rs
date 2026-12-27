use gpui::{AnimationExt, App, Div, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use letter_mail::{FolderRole, MessageSummary};
use rust_i18n::t;

use crate::{
    session::Session,
    shared::{
        dates::DateLabel,
        motion::snappy,
        palette::Palette,
        ui::{Avatar, Hover, IconButton, IconName, Stamp, fill, icon},
    },
};

/// How rows are drawn; the same for the whole list.
#[derive(Debug, Clone, Copy)]
pub struct RowStyle {
    /// One line across the window instead of a narrow card.
    pub is_wide: bool,
    pub is_compact: bool,
    /// Marks the account, for lists that mix several.
    pub shows_account: bool,
}

impl RowStyle {
    pub fn height(self) -> f32 {
        match (self.is_wide, self.is_compact) {
            (true, false) => 46.,
            (true, true) => 36.,
            (false, false) => 78.,
            (false, true) => 54.,
        }
    }
}

/// One message in the list.
#[derive(IntoElement)]
pub struct MessageRow {
    pub session: Entity<Session>,
    pub message: MessageSummary,
    pub style: RowStyle,
    pub is_current: bool,
}

impl MessageRow {
    fn sender(&self) -> Div {
        let weight = if self.message.state.seen {
            FontWeight::NORMAL
        } else {
            FontWeight::SEMIBOLD
        };
        div()
            .truncate()
            .font_weight(weight)
            .child(self.message.from.display_name().to_owned())
    }

    fn subject(&self) -> SharedString {
        if self.message.subject.is_empty() {
            t!("mail.no_subject").into_owned().into()
        } else {
            self.message.subject.clone().into()
        }
    }

    fn subject_weight(&self) -> FontWeight {
        if self.message.state.seen {
            FontWeight::NORMAL
        } else {
            FontWeight::MEDIUM
        }
    }

    /// Star, attachment, account and date.
    fn marks(&self, palette: Palette) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .when(self.message.state.flagged, |this| {
                this.child(icon(IconName::Star, px(13.), palette.signal))
            })
            .when(self.message.has_attachments, |this| {
                this.child(icon(IconName::Paperclip, px(13.), palette.muted))
            })
            .when(self.style.shows_account, |this| {
                this.child(Stamp::new(
                    self.message.account.as_str().to_owned(),
                    px(16.),
                ))
            })
            .child(
                div()
                    .when(self.style.is_wide, |this| this.w(px(54.)).text_right())
                    .text_size(px(12.))
                    .text_color(palette.muted)
                    .child(DateLabel::new(self.message.sent_at).short()),
            )
    }

    /// Buttons that replace the marks under the pointer.
    fn quick_actions(&self, palette: Palette) -> impl IntoElement + use<> {
        let id = self.message.id;
        let button =
            |name: &'static str, kind, label: String| IconButton::new(name, kind, label).small();
        let act =
            |change: fn(&mut Session, letter_mail::MessageId, &mut gpui::Context<Session>)| {
                let session = self.session.clone();
                move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                    // The row below would open the message.
                    cx.stop_propagation();
                    session.update(cx, |session, cx| change(session, id, cx));
                }
            };
        div()
            .absolute()
            .right(px(8.))
            .top_0()
            .h_full()
            .pl_2()
            .flex()
            .items_center()
            .bg(if self.is_current {
                palette.selected
            } else {
                palette.hover
            })
            .child(
                button("star", IconName::Star, t!("action.star").into_owned())
                    .active(self.message.state.flagged)
                    .on_click(act(Session::toggle_flag)),
            )
            .child(
                button(
                    "archive",
                    IconName::Archive,
                    t!("action.archive").into_owned(),
                )
                .on_click(act(|session, id, cx| {
                    session.move_by_id(id, FolderRole::Archive, cx);
                })),
            )
            .child(
                button("delete", IconName::Trash, t!("action.delete").into_owned()).on_click(act(
                    |session, id, cx| session.move_by_id(id, FolderRole::Trash, cx),
                )),
            )
            .with_spring("actions", snappy(true).from(false), |actions, phase| {
                actions.opacity(phase.interpolate_clamped(0., 1.))
            })
    }

    fn wide(&self, palette: Palette) -> Div {
        div()
            .relative()
            .size_full()
            .pl(px(26.))
            .pr_4()
            .flex()
            .items_center()
            .gap_3()
            .when(!self.style.is_compact, |this| {
                this.child(Avatar::new(
                    self.message.from.display_name().to_owned(),
                    self.message.from.email.clone(),
                    px(28.),
                ))
            })
            .child(self.sender().w(px(180.)).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_none()
                            .max_w(gpui::relative(0.75))
                            .truncate()
                            .font_weight(self.subject_weight())
                            .child(self.subject()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .text_color(palette.muted)
                            .child(self.message.preview.clone()),
                    ),
            )
            .child(self.marks(palette))
    }

    fn narrow(&self, palette: Palette) -> Div {
        div()
            .relative()
            .size_full()
            .pl(px(24.))
            .pr_3()
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(1.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.sender().flex_1().min_w_0())
                    .child(self.marks(palette)),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(13.))
                    .font_weight(self.subject_weight())
                    .child(self.subject()),
            )
            .when(!self.style.is_compact, |this| {
                this.child(
                    div()
                        .truncate()
                        .text_size(px(12.5))
                        .text_color(palette.muted)
                        .child(self.message.preview.clone()),
                )
            })
    }
}

impl RenderOnce for MessageRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let element_id = ("message", self.message.id.0 as u64).into();
        let hover = Hover::new(&element_id, window, cx);
        let (session, id) = (self.session.clone(), self.message.id);
        let label = format!("{}: {}", self.message.from.display_name(), self.subject());
        let height = self.style.height();
        hover
            .track(div().id(element_id))
            .role(gpui::Role::ListItem)
            .aria_label(label)
            .aria_selected(self.is_current)
            .relative()
            .w_full()
            .h(px(height))
            .border_b_1()
            .border_color(palette.border.opacity(0.55))
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| session.open_message(id, cx));
            })
            .child(hover.fill(palette.hover, px(0.)))
            .child(fill("current", self.is_current, palette.selected, px(0.)))
            .child(unread_dot(!self.message.state.seen, height, palette))
            .child(if self.style.is_wide {
                self.wide(palette)
            } else {
                self.narrow(palette)
            })
            .when(hover.is_over(), |this| {
                this.child(self.quick_actions(palette))
            })
    }
}

/// Fades away when the message has been read.
fn unread_dot(is_unread: bool, height: f32, palette: Palette) -> impl IntoElement {
    const SIZE: f32 = 7.;
    div()
        .absolute()
        .left(px(10.))
        .top(px((height - SIZE) / 2.))
        .size(px(SIZE))
        .child(fill("unread", is_unread, palette.accent, px(SIZE)))
}
