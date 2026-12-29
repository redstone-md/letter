use gpui::{Context, Div, Entity, Window, div, prelude::*};
use rust_i18n::t;

use super::{LineStyle, TextField};
use crate::shared::{
    keys::shortcut,
    ui::{IconButton, IconName, dp},
};

/// Buttons that turn the lines of a text into lists and quotes.
fn line_tools<V>(field: &Entity<TextField>, cx: &Context<V>) -> Div {
    let tools = [
        ("bullets", IconName::List, LineStyle::Bullets, "L"),
        ("numbers", IconName::ListNumbered, LineStyle::Numbers, "O"),
        ("quote", IconName::Quote, LineStyle::Quote, "Q"),
    ];
    let text = field.read(cx);
    let buttons = tools.map(|(id, icon, style, key)| {
        let field = field.clone();
        IconButton::new(id, icon, t!(format!("field.{id}")))
            .key(shortcut(&format!("Shift+{key}")))
            .active(text.is_styled(style))
            .on_click(move |_, window, cx| {
                field.update(cx, |field, cx| {
                    window.focus(&field.focus, cx);
                    field.toggle_lines(style, window, cx);
                });
            })
    });
    div().flex().gap(dp(2.)).children(buttons)
}

/// The same and what formats words.
pub fn writing_tools<V>(field: &Entity<TextField>, cx: &Context<V>) -> Div {
    type Act = fn(&mut TextField, &mut Window, &mut Context<TextField>);
    let tools: [(_, _, _, Act); 2] = [
        ("bold", IconName::Bold, "B", TextField::toggle_bold),
        ("link", IconName::Link, "Shift+K", TextField::insert_link),
    ];
    let buttons = tools.map(|(id, icon, key, act)| {
        let field = field.clone();
        IconButton::new(id, icon, t!(format!("field.{id}")))
            .key(shortcut(key))
            .on_click(move |_, window, cx| {
                field.update(cx, |field, cx| {
                    window.focus(&field.focus, cx);
                    act(field, window, cx);
                });
            })
    });
    div()
        .flex()
        .gap(dp(2.))
        .children(buttons)
        .child(line_tools(field, cx))
}
