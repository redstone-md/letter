use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui::{
    ClipboardEntry, Context, Div, Entity, ExternalPaths, FontWeight, Image, PathPromptOptions,
    StyleRefinement, Window, div, prelude::*, px,
};
use letter_mail::{DraftFile, DraftFileRole};
use rust_i18n::t;

use super::{icon_for, size_label};
use crate::{
    session::{Session, writing::LetterFile},
    shared::{
        palette::Palette,
        ui::{IconButton, IconName, TypeScale, dp, icon, text_field::Paste},
    },
};

/// Encoding for mail adds a third, and most servers stop at 25 MB.
const LARGEST_TOTAL: u64 = 18 * 1024 * 1024;

struct ChosenFile {
    content: LetterFile,
    name: String,
    size: u64,
}

/// Files that will leave with the next message.
pub struct AttachmentTray {
    session: Entity<Session>,
    files: Vec<ChosenFile>,
    /// Pictures of the text and forwarded mail, which it only passes on.
    others: Vec<LetterFile>,
}

impl AttachmentTray {
    pub fn new(session: Entity<Session>) -> Self {
        Self {
            session,
            files: Vec::new(),
            others: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The size of what is attached, in bytes.
    pub fn total(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    /// Everything that belongs to the letter, for its draft.
    pub fn files(&self) -> Vec<LetterFile> {
        let attached = self.files.iter().map(|file| &file.content);
        attached.chain(&self.others).cloned().collect()
    }

    /// Shows the files of another letter.
    pub fn fill(&mut self, files: Vec<LetterFile>, cx: &mut Context<Self>) {
        let (attached, others) = files.into_iter().partition(LetterFile::is_attached);
        self.others = others;
        self.files.clear();
        self.take_in(attached);
        cx.notify();
    }

    /// Pictures of a quotation, which nobody sees in the tray.
    pub fn pass_on(&mut self, pictures: Vec<LetterFile>) {
        self.others = pictures;
    }

    fn take_in(&mut self, files: Vec<LetterFile>) {
        for content in files {
            let named = match &content {
                LetterFile::Kept(file) => Some((file.name.clone(), file.data.len() as u64)),
                LetterFile::OnDisk(path) => file_size(path).map(|size| {
                    let name = path.file_name().unwrap_or_default();
                    (name.to_string_lossy().into_owned(), size)
                }),
            };
            if let Some((name, size)) = named
                && self.files.iter().all(|file| file.content != content)
            {
                self.files.push(ChosenFile {
                    content,
                    name,
                    size,
                });
            }
        }
    }

    /// Folders and files added before are left out.
    pub fn add(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        self.take_in(paths.iter().cloned().map(LetterFile::OnDisk).collect());
        cx.notify();
    }

    pub fn choose(&mut self, cx: &mut Context<Self>) {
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

/// Files and pictures from the clipboard join the letter; words go on into the
/// field that has the keyboard.
pub fn paste_files<E: InteractiveElement>(surface: E, tray: &Entity<AttachmentTray>) -> E {
    let tray = tray.clone();
    surface.capture_action(move |_: &Paste, _, cx| {
        let entries = cx.read_from_clipboard().map(|item| item.into_entries());
        let mut has_files = false;
        for entry in entries.into_iter().flatten() {
            let files = match entry {
                ClipboardEntry::ExternalPaths(paths) => paths
                    .paths()
                    .iter()
                    .cloned()
                    .map(LetterFile::OnDisk)
                    .collect(),
                ClipboardEntry::Image(image) => vec![pasted(&image)],
                ClipboardEntry::String(_) => continue,
            };
            has_files = true;
            tray.update(cx, |tray, cx| {
                tray.take_in(files);
                cx.notify();
            });
        }
        if has_files {
            cx.stop_propagation();
        }
    })
}

fn pasted(image: &Image) -> LetterFile {
    let kind = image.format.mime_type().rsplit('/').next();
    let kind = kind.map_or("png", |kind| kind.trim_end_matches("+xml"));
    LetterFile::Kept(Arc::new(DraftFile {
        role: DraftFileRole::Attached,
        name: format!("{}.{kind}", t!("attachment.pasted")),
        data: image.bytes.clone(),
    }))
}

impl Render for AttachmentTray {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let total = self.total();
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
