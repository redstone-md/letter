//! The signature of a letter: that of its address, until the user writes
//! another one.

use gpui::{App, Context, Entity, prelude::*};
use rust_i18n::t;

use crate::shared::ui::{TextField, TextFieldEvent};

pub struct Signature {
    field: Entity<TextField>,
    /// That of the address as it was put in. Another text is the user's own and
    /// stays when the address changes.
    usual: String,
}

impl Signature {
    /// `changed` runs when somebody types in it.
    pub fn new<T: 'static>(
        cx: &mut Context<T>,
        changed: impl Fn(&mut T, &mut Context<T>) + 'static,
    ) -> Self {
        let field = cx.new(|cx| {
            let field = TextField::new(t!("compose.signature"), cx).multiline(false);
            field.frameless()
        });
        cx.subscribe(&field, move |this, _, event: &TextFieldEvent, cx| {
            if *event == TextFieldEvent::Changed {
                changed(this, cx);
            }
        })
        .detach();
        Self {
            field,
            usual: String::new(),
        }
    }

    pub fn field(&self) -> &Entity<TextField> {
        &self.field
    }

    pub fn text<'a>(&self, cx: &'a App) -> &'a str {
        self.field.read(cx).text()
    }

    /// Whether the letter has one, or the address offers one.
    pub fn is_known(&self, cx: &App) -> bool {
        !self.usual.is_empty() || !self.text(cx).is_empty()
    }

    /// What the letter has to remember: only a text of its own.
    pub fn own(&self, cx: &App) -> Option<String> {
        let text = self.text(cx);
        (text != self.usual).then(|| text.trim_end().to_owned())
    }

    /// That of the letter before may be another one.
    pub fn clear<T>(&mut self, cx: &mut Context<T>) {
        self.usual.clear();
        self.write("", cx);
    }

    /// The letter leaves from an address with this signature.
    pub fn follow<T>(&mut self, usual: String, cx: &mut Context<T>) {
        if usual == self.usual {
            return;
        }
        let is_untouched = self.text(cx) == self.usual;
        self.usual = usual;
        if is_untouched {
            let usual = self.usual.clone();
            self.write(&usual, cx);
        }
    }

    /// Shows what somebody wrote for this letter.
    pub fn write<T>(&self, text: &str, cx: &mut Context<T>) {
        if self.text(cx) != text {
            self.field.update(cx, |field, cx| field.set_text(text, cx));
        }
    }
}
