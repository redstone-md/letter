use gpui::{Context, Div, SharedString, div, prelude::*, px};
use letter_accounts::SecretKey;
use letter_modules::Permission;
use rust_i18n::t;
use secrecy::SecretString;

use super::{SettingsPage, row::row};
use crate::{
    app::services::AI_MODULE,
    shared::{
        palette::Palette,
        ui::{Button, Toggle, section_title},
    },
};

impl SettingsPage {
    pub(super) fn modules(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let host = &session.services.modules;
        let manifests = host.manifests().into_iter().map(|manifest| {
            let id = manifest.id.clone();
            let enabled = host.is_enabled(&id);
            let session = self.session.clone();
            let toggle = Toggle::new(
                SharedString::from(format!("module-{id}")),
                manifest.name.clone(),
                enabled,
                move |on, _, cx| {
                    session.update(cx, |session, cx| session.set_module_enabled(&id, on, cx));
                },
            );
            let mut hint = manifest.description.clone();
            if !manifest.permissions.is_empty() {
                let permissions = manifest
                    .permissions
                    .iter()
                    .map(|permission| t!(Self::permission_key(*permission)).into_owned())
                    .collect::<Vec<_>>()
                    .join(", ");
                hint = format!("{hint}\n{}", t!("modules.access", list = permissions));
            }
            div()
                .child(row(manifest.name, Some(hint.into()), toggle, cx))
                .when(enabled && manifest.id == AI_MODULE, |this| {
                    this.child(self.ai_form(cx))
                })
        });
        div()
            .child(section_title(t!("modules.title").into_owned(), cx))
            .child(
                div()
                    .pt_1()
                    .text_size(px(13.))
                    .text_color(palette.muted)
                    .child(t!("modules.hint").into_owned()),
            )
            .children(manifests)
            .children(host.problems().into_iter().map(|problem| {
                div()
                    .py_2()
                    .text_size(px(13.))
                    .text_color(palette.signal)
                    .child(problem)
            }))
            .child(div().pt_3().flex().child(
                Button::new("open-modules", t!("modules.open_folder")).on_click(cx.listener(
                    |this, _, _, cx| {
                        let folder = this.session.read(cx).services.paths.modules_dir();
                        cx.open_with_system(&folder);
                    },
                )),
            ))
    }

    const fn permission_key(permission: Permission) -> &'static str {
        match permission {
            Permission::ReadHeaders => "permission.read_headers",
            Permission::ReadBody => "permission.read_body",
            Permission::Network => "permission.network",
        }
    }

    fn ai_form(&self, cx: &Context<Self>) -> Div {
        div()
            .py_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.ai_url.clone())
            .child(self.ai_model.clone())
            .child(self.ai_key.clone())
            .child(
                div().flex().child(
                    Button::new("save-ai", t!("ai.save"))
                        .primary()
                        .on_click(cx.listener(|this, _, _, cx| this.save_ai(cx))),
                ),
            )
    }

    fn save_ai(&mut self, cx: &mut Context<Self>) {
        let url = self.ai_url.read(cx).text().to_owned();
        let model = self.ai_model.read(cx).text().to_owned();
        let key = self.ai_key.read(cx).text().trim().to_owned();
        self.session.update(cx, |session, cx| {
            session.configure_ai(&url, &model, cx);
            session.inform(t!("ai.saved"), cx);
            // An empty field keeps the stored key.
            if !key.is_empty()
                && let Err(error) = session
                    .services
                    .secrets
                    .set(&SecretKey::module(AI_MODULE), SecretString::from(key))
            {
                session.report(error);
            }
        });
        self.ai_key.update(cx, |field, cx| field.set_text("", cx));
    }
}
