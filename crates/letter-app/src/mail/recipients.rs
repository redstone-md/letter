//! A field for addresses that knows the people the user writes with.

use gpui::{Context, Entity, EventEmitter, FocusHandle, Focusable, Window, div, prelude::*, px};
use letter_core::fold;
use letter_mail::Correspondent;

use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{
            TextField, TextFieldEvent, dp, float_shadow,
            text_field::{Down, Submit, Up},
        },
    },
};

/// More would be a list to read.
const OFFERED: usize = 6;

pub struct RecipientField {
    session: Entity<Session>,
    field: Entity<TextField>,
    offered: Vec<Correspondent>,
    chosen: usize,
}

impl EventEmitter<TextFieldEvent> for RecipientField {}

impl RecipientField {
    pub fn new(session: Entity<Session>, label: &'static str, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextField::new(label, cx));
        cx.subscribe(&field, |this, _, event: &TextFieldEvent, cx| {
            this.look_up(cx);
            cx.emit(*event);
            cx.notify();
        })
        .detach();
        Self {
            session,
            field,
            offered: Vec::new(),
            chosen: 0,
        }
    }

    pub fn text<'a>(&self, cx: &'a gpui::App) -> &'a str {
        self.field.read(cx).text()
    }

    /// Fills the field without offering anybody.
    pub fn set_text(&self, text: &str, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set_text(text, cx));
    }

    fn look_up(&mut self, cx: &Context<Self>) {
        let people = &self.session.read(cx).writing.people;
        self.offered = offer(people, self.field.read(cx).text());
        self.chosen = 0;
    }

    fn take(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(person) = self.offered.get(index) else {
            return;
        };
        let text = complete(self.field.read(cx).text(), person);
        self.set_text(&text, cx);
    }

    fn step(&mut self, is_down: bool, cx: &mut Context<Self>) {
        let count = self.offered.len();
        self.chosen = if is_down {
            (self.chosen + 1) % count
        } else {
            (self.chosen + count - 1) % count
        };
        cx.stop_propagation();
        cx.notify();
    }

    fn offers(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let rows = self.offered.iter().enumerate().map(|(index, person)| {
            let is_chosen = index == self.chosen;
            div()
                .id(("person", index))
                .role(gpui::Role::ListBoxOption)
                .aria_selected(is_chosen)
                .h(dp(32.))
                .px(dp(10.))
                .flex()
                .items_center()
                .gap(dp(8.))
                .when(is_chosen, |row| row.bg(palette.selected))
                .hover(|style| style.bg(palette.hover))
                .on_click(cx.listener(move |this, _, _, cx| this.take(index, cx)))
                .when(!is_same(person), |row| {
                    row.child(div().truncate().child(person.name.clone()))
                })
                .child(
                    div()
                        .truncate()
                        .text_color(palette.muted)
                        .child(person.email.clone()),
                )
        });
        let list = div()
            .absolute()
            .top(dp(36.))
            .left_0()
            .right_0()
            .occlude()
            .py(dp(4.))
            .rounded(px(7.))
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .children(rows);
        gpui::deferred(list)
    }
}

impl Focusable for RecipientField {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl Render for RecipientField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_open = !self.offered.is_empty() && self.focus_handle(cx).is_focused(window);
        div()
            .relative()
            .w_full()
            .when(is_open, |this| {
                this.capture_action(cx.listener(|this, _: &Down, _, cx| this.step(true, cx)))
                    .capture_action(cx.listener(|this, _: &Up, _, cx| this.step(false, cx)))
                    .capture_action(cx.listener(|this, _: &Submit, _, cx| {
                        this.take(this.chosen, cx);
                        cx.stop_propagation();
                    }))
            })
            .child(self.field.clone())
            .when(is_open, |this| this.child(self.offers(cx)))
    }
}

/// Where the address that is being typed begins.
fn last_start(text: &str) -> usize {
    text.rfind([',', ';']).map_or(0, |place| place + 1)
}

/// People whose name or address holds what is being typed. Those who are in the
/// field already are not offered again.
fn offer(people: &[Correspondent], text: &str) -> Vec<Correspondent> {
    let (before, typed) = text.split_at(last_start(text));
    let (before, typed) = (before.to_lowercase(), fold(typed.trim()));
    if typed.is_empty() {
        return Vec::new();
    }
    let mut offered: Vec<Correspondent> = Vec::new();
    for person in people {
        let email = person.email.to_lowercase();
        if email == typed {
            // Nothing is left to complete.
            return Vec::new();
        }
        let is_meant = email.contains(&*typed) || fold(&person.name).contains(&*typed);
        let is_new = !before.contains(&email)
            && !offered
                .iter()
                .any(|it| it.email.eq_ignore_ascii_case(&email));
        if is_meant && is_new && offered.len() < OFFERED {
            offered.push(person.clone());
        }
    }
    offered
}

fn is_same(person: &Correspondent) -> bool {
    person.name.is_empty() || person.name.eq_ignore_ascii_case(&person.email)
}

/// Puts a person in place of what is being typed. Commas divide people, so a
/// name goes without.
fn complete(text: &str, person: &Correspondent) -> String {
    let mut whole = text[..last_start(text)].trim_end().to_owned();
    if !whole.is_empty() {
        whole.push(' ');
    }
    if is_same(person) {
        whole.push_str(&person.email);
    } else {
        let name = person.name.replace([',', ';', '<', '>', '"'], "");
        whole.push_str(&format!("{} <{}>", name.trim(), person.email));
    }
    whole.push_str(", ");
    whole
}

#[cfg(test)]
mod tests {
    use letter_mail::Address;

    use super::*;

    #[test]
    fn a_person_is_found_by_name_or_address_and_offered_once() {
        let person = |name: &str, email: &str| Correspondent {
            name: name.into(),
            email: email.into(),
            written_from: None,
        };
        let people = [
            person("Novák, Jan", "jan@example.org"),
            person("Jan at work", "JAN@example.org"),
            person("abuse@host.example", "abuse@host.example"),
        ];
        let found = offer(&people, "ops@example.com, nov");
        assert_eq!(found, people[..1]);
        assert!(offer(&people, "jan@example.org, ").is_empty());
        assert!(offer(&people, "jan@example.org, jan").is_empty());

        let text = complete("ops@example.com, nov", &found[0]);
        assert_eq!(text, "ops@example.com, Novák Jan <jan@example.org>, ");
        let parsed = Address::parse_list(&text);
        assert_eq!(parsed[1], Address::new("Novák Jan", "jan@example.org"));
        assert_eq!(complete("ab", &people[2]), "abuse@host.example, ");
    }
}
