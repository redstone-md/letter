use gpui::{Context, Div, Entity, Window, div, prelude::*, px, rgb, white};
use letter_accounts::{Account, AccountId, AddressProposal, Stamp, StampColor};
use rust_i18n::t;

use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{
            Button, IconName, TextField, TextFieldEvent, Toggle, TypeScale, dp, focus_ring, icon,
            section_title,
        },
    },
};

/// Letters of a stamp's short name fit into this.
const NAME_FIELD: f32 = 120.;

/// What the user chooses for one account.
pub struct Details {
    pub(super) session: Entity<Session>,
    pub(super) account: AccountId,
    short_name: Entity<TextField>,
    signature: Entity<TextField>,
    pub(super) new_address: Entity<TextField>,
    pub(super) new_name: Entity<TextField>,
    pub(super) proposals: Vec<AddressProposal>,
    /// Asked once before an account is removed.
    pub(super) is_removing: bool,
}

impl Details {
    pub fn new(session: Entity<Session>, id: AccountId, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let account = session.read(cx).account(&id).cloned();
        let (short_name, signature) = account.map_or_else(Default::default, |account| {
            let short_name = account.stamp.short_name().to_owned();
            (short_name, account.signature)
        });
        let short_name =
            cx.new(|cx| TextField::new(t!("choice.short_name"), cx).with_text(&short_name));
        let signature = cx.new(|cx| {
            TextField::new(t!("choice.signature_hint"), cx)
                .multiline(false)
                .with_text(&signature)
        });
        let new_address = cx.new(|cx| TextField::new(t!("choice.address_hint"), cx));
        let new_name = cx.new(|cx| TextField::new(t!("choice.name_hint"), cx));
        cx.subscribe(&short_name, |this, field, event: &TextFieldEvent, cx| {
            if *event == TextFieldEvent::Submitted {
                let name = field.read(cx).text().to_owned();
                this.stamp(Some(name), None, cx);
            }
        })
        .detach();
        for field in [&new_address, &new_name] {
            cx.subscribe(field, |this, _, event: &TextFieldEvent, cx| {
                if *event == TextFieldEvent::Submitted {
                    this.add_address(cx);
                }
                cx.notify();
            })
            .detach();
        }
        let looking = session.update(cx, |session, cx| session.propose_addresses(&id, cx));
        cx.spawn(async move |this, cx| {
            let found = looking.await;
            this.update(cx, |this, cx| match found {
                Ok(proposals) => {
                    this.proposals = proposals;
                    cx.notify();
                }
                Err(error) => this.report(error, cx),
            })
            .ok();
        })
        .detach();
        Self {
            session,
            account: id,
            short_name,
            signature,
            new_address,
            new_name,
            proposals: Vec::new(),
            is_removing: false,
        }
    }

    pub(super) fn report(&self, error: impl Into<anyhow::Error>, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.report(error);
            cx.notify();
        });
    }

    pub(super) fn change(
        &self,
        cx: &mut Context<Self>,
        change: impl Fn(&mut Account) + Send + 'static,
    ) {
        self.session.update(cx, |session, cx| {
            session.change_account(&self.account, cx, change);
        });
    }

    /// Changes the name or the colour, or both. The other one stays.
    fn stamp(&self, name: Option<String>, color: Option<StampColor>, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let Some(current) = session.account(&self.account).map(|it| it.stamp.clone()) else {
            return;
        };
        let name = name.unwrap_or_else(|| current.short_name().to_owned());
        let stamp = match Stamp::new(&name, color.unwrap_or(current.color())) {
            Ok(stamp) => stamp,
            Err(error) => return self.report(error, cx),
        };
        let is_taken = session
            .accounts
            .iter()
            .any(|other| other.id != self.account && other.stamp.has_same_name(&stamp));
        if is_taken {
            let text = t!("choice.name_taken", name = name).into_owned();
            return self.report(anyhow::anyhow!(text), cx);
        }
        self.change(cx, move |account| account.stamp = stamp.clone());
    }

    fn stamp_part(&self, account: &Account, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let colors = StampColor::ALL
            .into_iter()
            .enumerate()
            .map(|(index, color)| {
                let is_chosen = color == account.stamp.color();
                div()
                    .id(("stamp-color", index))
                    .role(gpui::Role::RadioButton)
                    .aria_label(t!("choice.color", number = index + 1).into_owned())
                    .aria_selected(is_chosen)
                    .size(dp(22.))
                    .rounded(px(4.))
                    .bg(rgb(color.rgb()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(is_chosen, |this| {
                        this.child(icon(IconName::Check, dp(16.), white()))
                    })
                    .tab_index(0)
                    .focus_visible(|style| {
                        style.shadow(focus_ring(palette.accent, palette.surface))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.stamp(None, Some(color), cx);
                    }))
            });
        let save =
            Button::new("save-name", t!("choice.save")).on_click(cx.listener(|this, _, _, cx| {
                let name = this.short_name.read(cx).text().to_owned();
                this.stamp(Some(name), None, cx);
            }));
        part(t!("choice.stamp").into_owned(), cx)
            .child(hint(t!("choice.stamp_hint").into_owned(), cx))
            .child(
                div()
                    .flex()
                    .gap(dp(8.))
                    .child(div().w(dp(NAME_FIELD)).child(self.short_name.clone()))
                    .child(save),
            )
            .child(div().flex().flex_wrap().gap(dp(6.)).children(colors))
            .child(self.order(cx))
    }

    /// Where the account stands among the others.
    fn order(&self, cx: &Context<Self>) -> Div {
        let step = |id: &'static str, label: &str, is_up: bool| {
            Button::new(id, t!(label))
                .small()
                .on_click(cx.listener(move |this, _, _, cx| {
                    let id = this.account.clone();
                    this.session
                        .update(cx, |session, cx| session.move_account(&id, is_up, cx));
                }))
        };
        div()
            .flex()
            .gap(dp(8.))
            .child(step("account-up", "choice.move_up", true))
            .child(step("account-down", "choice.move_down", false))
    }

    fn signature_part(&self, cx: &Context<Self>) -> Div {
        let save = Button::new("save-signature", t!("choice.save")).on_click(cx.listener(
            |this, _, _, cx| {
                let text = this.signature.read(cx).text().trim_end().to_owned();
                this.change(cx, move |account| account.signature.clone_from(&text));
                this.session.update(cx, |session, cx| {
                    session.inform(t!("choice.saved"), cx);
                });
            },
        ));
        part(t!("choice.signature").into_owned(), cx)
            .child(
                div()
                    .id("signature")
                    .max_h(px(160.))
                    .overflow_y_scroll()
                    .child(self.signature.clone()),
            )
            .child(div().flex().child(save))
    }

    fn server_part(&self, account: &Account, cx: &Context<Self>) -> Div {
        let this = cx.entity();
        let check = Toggle::new(
            "check-signatures",
            t!("choice.check_senders").into_owned(),
            account.checks_signatures,
            move |on, _, cx| {
                this.update(cx, |this, cx| {
                    this.change(cx, move |account| account.checks_signatures = on);
                });
            },
        );
        part(t!("choice.senders").into_owned(), cx)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(12.))
                    .child(check)
                    .child(t!("choice.check_senders").into_owned()),
            )
            .child(hint(t!("choice.check_senders_hint").into_owned(), cx))
            .child(self.removal(cx))
            .child(hint(self.remove_hint(cx), cx))
    }
}

/// One group of choices.
pub(super) fn part(title: String, cx: &Context<Details>) -> Div {
    div()
        .flex_1()
        .min_w(px(300.))
        .flex()
        .flex_col()
        .gap(dp(8.))
        .child(section_title(title, cx))
}

pub(super) fn hint(text: String, cx: &Context<Details>) -> Div {
    div()
        .type_note()
        .text_color(Palette::of(cx).muted)
        .child(text)
}

impl Render for Details {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(account) = self.session.read(cx).account(&self.account).cloned() else {
            return div();
        };
        let palette = Palette::of(cx);
        div()
            .pl(dp(60.))
            .pr(dp(24.))
            .py(dp(16.))
            .flex()
            .flex_wrap()
            .gap(dp(24.))
            .bg(palette.raised)
            .border_b_1()
            .border_color(palette.border)
            .child(self.address_part(&account, cx))
            .child(self.stamp_part(&account, cx))
            .child(self.signature_part(cx))
            .child(self.server_part(&account, cx))
    }
}
