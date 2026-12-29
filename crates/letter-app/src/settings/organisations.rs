//! Which organisations ring, which wait for the digest, and which may wake the
//! user.

use gpui::{Context, Div, Entity, SharedString, Window, div, prelude::*};
use letter_attention::{Ledger as _, Organisation};
use letter_language::Rules;
use rust_i18n::t;

use crate::{
    app::triage::Fault,
    session::{Page, Session},
    shared::{
        palette::Palette,
        phrase::colon,
        ui::{Segmented, Toggle, TypeScale, dp},
    },
};

pub struct OrganisationList {
    session: Entity<Session>,
    /// Those whose mail rings before the digest, by name.
    known: Vec<Organisation>,
    /// What the list was read for: the page, and how far the mail was read.
    read_at: (bool, u64),
}

impl OrganisationList {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |list, session, cx| {
            let session = session.read(cx);
            let read_at = (session.page == Page::Settings, session.mail.readings);
            let is_new = list.read_at != read_at;
            list.read_at = read_at;
            // Mail teaches more of them while the page is open.
            if is_new && read_at.0 {
                list.read(cx);
            }
            cx.notify();
        })
        .detach();
        Self {
            session,
            known: Vec::new(),
            read_at: (false, 0),
        }
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let services = &self.session.read(cx).services;
        let (work, store) = (services.work.clone(), services.store.clone());
        let reading = cx.background_spawn(async move {
            let mut known = work.organisations()?;
            known.retain(|it| it.is_important || it.sends_infrastructure || it.may_wake);
            for organisation in &mut known {
                // Nobody named it yet: it is called as it signs its mail.
                if organisation.name == organisation.id.as_str() {
                    let name = store.signature_of(organisation.id.as_str())?;
                    organisation.name = name.unwrap_or_else(|| organisation.name.clone());
                }
            }
            let rules = Rules::current();
            known.sort_by(|one, other| rules.compare(&one.name, &other.name));
            Ok::<_, Fault>(known)
        });
        cx.spawn(async move |this, cx| {
            let known = reading.await;
            this.update(cx, |list, cx| {
                match known {
                    Ok(known) => list.known = known,
                    Err(fault) => list.session.update(cx, |session, _| session.report(fault)),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn set_may_wake(&mut self, index: usize, on: bool, cx: &mut Context<Self>) {
        let Some(organisation) = self.known.get_mut(index) else {
            return;
        };
        organisation.may_wake = on;
        let (organisation, work) = (
            organisation.id.clone(),
            self.session.read(cx).services.work.clone(),
        );
        let writing = cx.background_spawn(async move {
            // Mail may have taught something about it since it was read here.
            let current = work.organisation(organisation.as_str())?;
            if let Some(mut current) = current {
                current.may_wake = on;
                work.save_organisation(&current)?;
            }
            Ok::<_, Fault>(())
        });
        cx.spawn(async move |this, cx| {
            let written = writing.await;
            this.update(cx, |list, cx| {
                if let Err(fault) = written {
                    list.session.update(cx, |session, _| session.report(fault));
                    list.read(cx);
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn line(&self, index: usize, organisation: &Organisation, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let id = organisation.id.as_str().to_owned();
        let settings = &self.session.read(cx).settings.notifications;
        let is_in_digest = settings.digest_only.contains(&id);
        let session = self.session.clone();
        let sort = Segmented::new(
            format!("sort {id}"),
            vec![
                t!("notifications.alert").into_owned().into(),
                t!("notifications.digest_only").into_owned().into(),
            ],
            usize::from(is_in_digest),
            move |choice, _, cx| {
                let id = id.clone();
                session.update(cx, |session, cx| {
                    session.change_settings(cx, |settings| {
                        let digest_only = &mut settings.notifications.digest_only;
                        if choice == 0 {
                            digest_only.remove(&id);
                        } else {
                            digest_only.insert(id);
                        }
                    });
                });
            },
        );
        let name = SharedString::from(organisation.name.clone());
        let label = colon(t!("notifications.may_wake"), &organisation.name);
        let wake = Toggle::new(("may-wake", index), label, organisation.may_wake, {
            let list = cx.entity();
            move |on, _, cx| list.update(cx, |list, cx| list.set_may_wake(index, on, cx))
        });
        div()
            .min_h(dp(44.))
            .py(dp(6.))
            .flex()
            .items_center()
            .gap(dp(16.))
            .border_b_1()
            .border_color(palette.border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(name))
                    // One that nobody named yet is called by its domain.
                    .when(
                        organisation.domains != [organisation.name.clone()],
                        |this| {
                            this.child(
                                div()
                                    .type_note()
                                    .truncate()
                                    .text_color(palette.muted)
                                    .child(organisation.domains.join(", ")),
                            )
                        },
                    ),
            )
            .child(sort)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(dp(8.))
                    .child(
                        div()
                            .type_note()
                            .text_color(palette.muted)
                            .child(t!("notifications.may_wake").into_owned()),
                    )
                    .child(wake),
            )
    }
}

impl Render for OrganisationList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = |key: &str| {
            div()
                .type_note()
                .text_color(Palette::of(cx).muted)
                .child(t!(key).into_owned())
        };
        let lines: Vec<_> = self
            .known
            .iter()
            .enumerate()
            .map(|(index, organisation)| self.line(index, organisation, cx))
            .collect();
        let is_empty = lines.is_empty();
        div()
            .pt(dp(16.))
            .child(t!("notifications.organisations").into_owned())
            .child(hint("notifications.organisations_hint"))
            .when(!is_empty, |this| {
                this.child(hint("notifications.may_wake_hint"))
            })
            .children(lines)
            .when(is_empty, |this| {
                this.child(
                    div()
                        .pt(dp(8.))
                        .child(hint("notifications.organisations_none")),
                )
            })
    }
}
