//! The page that connects a mailbox, outside of the welcome.

use gpui::{Context, Div, Window, div, prelude::*};
use rust_i18n::t;

use super::AccountForm;
use crate::shared::{
    palette::Palette,
    ui::{Working, dp, page_head},
};

/// As wide as the column of the settings.
const FORM: f32 = 632.;

fn divider(cx: &Context<AccountForm>) -> gpui::Div {
    div().h(gpui::px(1.)).flex_none().bg(Palette::of(cx).border)
}

impl AccountForm {
    /// In the line of the label, so that no field moves while somebody types.
    fn looking_up(&self) -> Div {
        let sign = Working::new("looking-up", t!("account.checking")).of_a_server();
        let sign = sign.in_place_of(self.hosting.is_asking(), div());
        div().absolute().top_0().right_0().child(sign)
    }
}

impl Render for AccountForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(account) = self.renewed.clone() {
            return self.renewal_page(&account, window, cx);
        }
        if self.is_card {
            return self.card(window, cx);
        }
        let session = self.session.read(cx);
        let is_online = session.services.is_online;
        // Whoever has no mailbox yet is best helped with all of them at once.
        let imports_first = self.import().read(cx).stands_first();
        let import = || self.import().clone();
        let service = self.service(cx);
        let form = div()
            .w(dp(FORM))
            .max_w_full()
            .py(dp(24.))
            .flex()
            .flex_col()
            .gap(dp(16.))
            .when(imports_first, |this| {
                this.child(import()).child(divider(cx))
            })
            .child(self.provider_part(cx))
            .child(Self::labelled("account.name", &self.name, cx))
            .child(
                Self::labelled("account.address", &self.address, cx)
                    .relative()
                    .child(self.looking_up()),
            )
            .children(self.provider(cx).map(|provider| {
                let found = t!("account.found", service = provider.name);
                Self::label(found.into_owned(), cx)
            }))
            .children(self.elsewhere_part(cx))
            .map(|this| {
                if service.is_password() {
                    self.password_part(this, cx)
                } else {
                    this.child(self.browser_part(service, cx))
                }
            })
            .when(!is_online, |this| {
                this.child(Self::label(t!("account.demo").into_owned(), cx))
            })
            .when(!imports_first, |this| {
                this.child(divider(cx)).child(import())
            });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(page_head(t!("account.title").into_owned(), cx))
            .child(
                div()
                    .id("account-page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(dp(24.))
                    .flex()
                    .items_start()
                    .justify_center()
                    .child(form),
            )
    }
}
