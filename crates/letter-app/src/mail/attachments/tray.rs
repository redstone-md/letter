use std::path::{Path, PathBuf};

use gpui::{
    Context, Div, Entity, ExternalPaths, FontWeight, PathPromptOptions, StyleRefinement, Window,
    div, prelude::*, px,
};
use rust_i18n::t;

use super::{icon_for, size_label};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{IconButton, IconName, TypeScale, dp, icon},
    },
};

/// Encoding for mail adds a third, and most servers stop at 25 MB.
const LARGEST_TOTAL: u64 = 18 * 1024 * 1024;

struct ChosenFile {
    path: PathBuf,
    name: String,
    size: u64,
}

/// Files that will leave with the next message.
pub struct AttachmentTray {
    session: Entity<Session>,
    files: Vec<ChosenFile>,
}

impl AttachmentTray {
    pub fn new(session: Entity<Session>) -> Self {
        Self {
            session,
            files: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.files.iter().map(|file| file.path.clone()).collect()
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.files.clear();
        cx.notify();
    }

    /// Shows the files of a draft. Returns the names of those that are gone.
    pub fn replace(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) -> Vec<String> {
        self.files.clear();
        self.add(paths, cx);
        let is_here = |path: &PathBuf| self.files.iter().any(|file| file.path == *path);
        let gone = paths.iter().filter(|path| !is_here(path));
        gone.map(|path| path.display().to_string()).collect()
    }

    /// Folders and files added before are left out.
    fn add(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        for path in paths {
            let Some(size) = file_size(path) else {
                continue;
            };
            if self.files.iter().all(|file| &file.path != path) {
                self.files.push(ChosenFile {
                    path: path.clone(),
                    name: path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    size,
                });
            }
        }
        cx.notify();
    }

    fn choose(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(t!("attachment.attach").into_owned().into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(chosen) = answer.await else {
                return;
            };
            this.update(cx, |this, cx| match chosen {
                Ok(paths) => this.add(&paths.unwrap_or_default(), cx),
                Err(error) => this.session.update(cx, |session, cx| {
                    session.report(error);
                    cx.notify();
                }),
            })
            .ok();
        })
        .detach();
    }

    fn chip(index: usize, file: &ChosenFile, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        div()
            .h(dp(32.))
            .pl(dp(8.))
            .pr(dp(2.))
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(7.))
            .bg(palette.raised)
            .border_1()
            .border_color(palette.border)
            .type_body()
            .child(icon(icon_for(&file.name), dp(16.), palette.ink))
            .child(
                div()
                    .max_w(px(220.))
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(file.name.clone()),
            )
            .child(
                div()
                    .type_note()
                    .text_color(palette.muted)
                    .child(size_label(file.size)),
            )
            .child(
                IconButton::new(
                    ("remove-file", index),
                    IconName::Close,
                    t!("attachment.remove"),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.files.remove(index);
                    cx.notify();
                })),
            )
    }
}

fn file_size(path: &Path) -> Option<u64> {
    let metadata = std::fs::metadata(path).ok()?;
    metadata.is_file().then_some(metadata.len())
}

/// The button that chooses files for a tray.
pub fn attach_button(tray: &Entity<AttachmentTray>) -> IconButton {
    let tray = tray.clone();
    IconButton::new("attach", IconName::Paperclip, t!("attachment.attach"))
        .on_click(move |_, _, cx| tray.update(cx, AttachmentTray::choose))
}

/// Lets files be dropped anywhere on a surface.
pub fn accept_files<E: InteractiveElement>(
    surface: E,
    tray: &Entity<AttachmentTray>,
    cx: &gpui::App,
) -> E {
    let highlight = Palette::of(cx).selected;
    let tray = tray.clone();
    surface
        .drag_over::<ExternalPaths>(move |style: StyleRefinement, _, _, _| style.bg(highlight))
        .on_drop(move |dropped: &ExternalPaths, _, cx| {
            tray.update(cx, |tray, cx| tray.add(dropped.paths(), cx));
        })
}

impl Render for AttachmentTray {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let total: u64 = self.files.iter().map(|file| file.size).sum();
        let chips = self
            .files
            .iter()
            .enumerate()
            .map(|(index, file)| Self::chip(index, file, cx));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(chips)
            .when(total > LARGEST_TOTAL, |this| {
                this.child(
                    div()
                        .type_note()
                        .text_color(palette.signal)
                        .child(t!("attachment.too_large", size = size_label(total)).into_owned()),
                )
            })
    }
}
