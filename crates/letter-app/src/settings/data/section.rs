//! The part of the settings page about the data.

use std::path::PathBuf;

use gpui::{Context, Div, Entity, SharedString, Window, div, prelude::*};
use letter_work::Exported;
use rust_i18n::t;

use super::words::fault_words;
use crate::{
    session::{
        Session,
        data::{DataFault, DataState},
    },
    settings::row::row,
    shared::{
        dates::DateLabel,
        palette::Palette,
        size::size,
        ui::{Button, FaultLine, TypeScale, Working, dp, section_title},
    },
};

pub struct DataSection {
    pub(super) session: Entity<Session>,
    /// Whether the copies on this computer are listed.
    pub(super) lists_copies: bool,
}

type Act = fn(&mut Session, &mut Context<Session>);

impl DataSection {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self {
            session,
            lists_copies: false,
        }
    }

    pub(super) fn button(
        id: &'static str,
        label: impl Into<SharedString>,
        act: Act,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(id, label).on_click(cx.listener(move |this, _, _, cx| {
            this.session.update(cx, act);
        }))
    }

    fn exporting(&self, state: Option<&DataState>, cx: &Context<Self>) -> Div {
        let is_exporting = state.is_some_and(|state| state.is_exporting);
        let label = if is_exporting {
            t!("data.exporting")
        } else {
            t!("data.export_button")
        };
        let export = Self::button("export", label, Session::export_everything, cx)
            .busy(is_exporting)
            .disabled(is_exporting || !self.session.read(cx).has_own_data());
        let result = state.and_then(|state| state.exported.as_ref());
        let (written, fault) = match result {
            Some(Ok(written)) => (Some(written), None),
            Some(Err(fault)) => (None, Some(fault)),
            None => (None, None),
        };
        let mut words = t!("data.export_hint").into_owned();
        words.extend(written.map(written_words));
        let show = written.map(|(path, _)| {
            let path = path.clone();
            Button::new("show-export", t!("data.show_file"))
                .on_click(move |_, _, cx| cx.reveal_path(&path))
        });
        let controls = div()
            .flex()
            .flex_none()
            .gap(dp(8.))
            .children(show)
            .child(export);
        let title = t!("data.export").into_owned();
        div()
            .child(row(title, Some(words.into()), controls, cx))
            .children(fault.map(failure))
    }

    fn folder(&self, state: Option<&DataState>, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let folder = session.settings.data.copy_folder.as_ref();
        let is_copying = state.is_some_and(|state| state.is_copying);
        let label = if folder.is_some() {
            t!("data.change_folder")
        } else {
            t!("data.choose_folder")
        };
        let choose = Self::button("copy-folder", label, Session::choose_copy_folder, cx)
            .disabled(is_copying || !session.has_own_data());
        let sign = Working::new("copying", t!("data.copying")).silent_words();
        let sign = sign.in_place_of(is_copying, div().size(dp(16.)));
        let stop: Act = |session, cx| session.copy_into(None, cx);
        let stop = folder.map(|_| Self::button("no-copy-folder", t!("data.stop_folder"), stop, cx));
        let controls = div()
            .flex()
            .flex_none()
            .gap(dp(8.))
            .items_center()
            .child(sign)
            .children(stop)
            .child(choose);
        let words = match folder {
            None => hint("data.folder_hint"),
            Some(folder) => {
                let known = session.upkeep.seen.folder.as_ref();
                let known = known.filter(|known| known.folder == *folder);
                let last = known.and_then(|known| known.state.last);
                let state = match last {
                    _ if is_copying => t!("data.copying").into_owned(),
                    Some(last) => {
                        t!("data.last_copy", date = DateLabel::new(last).full()).into_owned()
                    }
                    None => t!("data.no_copy").into_owned(),
                };
                format!("{}\n{state}", folder.display()).into()
            }
        };
        let fault = state.and_then(|state| state.copying.as_ref()?.as_ref().err());
        let title = t!("data.folder").into_owned();
        div()
            .child(row(title, Some(words), controls, cx))
            .children(fault.map(failure))
    }
}

pub(super) fn hint(key: &str) -> SharedString {
    t!(key).into_owned().into()
}

fn failure(fault: &DataFault) -> Div {
    div().pt(dp(8.)).child(FaultLine::new(fault_words(fault)))
}

/// Where the file is, and what is not in it.
fn written_words((path, exported): &(PathBuf, Exported)) -> String {
    let size = size(exported.size);
    let mut words = format!(
        "\n{}",
        t!("data.exported", path = path.display(), size = size)
    );
    if !exported.left_out_themes.is_empty() {
        let names = exported.left_out_themes.join(", ");
        words += &format!("\n{}", t!("data.left_out_themes", names = names));
    }
    words
}

impl Render for DataSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let state = session.area::<DataState>();
        let has_data = session.has_own_data();
        let import = Self::button("import", t!("data.choose_file"), Session::choose_import, cx)
            .disabled(!has_data);
        let note = (!has_data).then(|| {
            div()
                .py(dp(8.))
                .type_note()
                .text_color(Palette::of(cx).muted)
                .child(hint("data.demo"))
        });
        div()
            .child(section_title(t!("data.title").into_owned(), cx))
            .children(note)
            .child(self.exporting(state, cx))
            .child(row(
                t!("data.import").into_owned(),
                Some(hint("data.import_hint")),
                import,
                cx,
            ))
            .child(self.folder(state, cx))
            .when(has_data, |this| this.child(self.copies(cx)))
    }
}
