//! Files of messages: those received, and those about to be sent.

mod received;
mod tray;

pub use received::received_files;
pub use tray::{AttachmentTray, accept_files, attach_button, paste_files};

use letter_language::Rules;
use rust_i18n::t;

use crate::shared::ui::IconName;

fn icon_for(name: &str) -> IconName {
    let extension = name.rsplit('.').next().unwrap_or_default().to_lowercase();
    match extension.as_str() {
        "avif" | "bmp" | "gif" | "heic" | "jpeg" | "jpg" | "png" | "svg" | "tiff" | "webp" => {
            IconName::FileImage
        }
        "csv" | "numbers" | "ods" | "xls" | "xlsm" | "xlsx" => IconName::FileTable,
        "7z" | "bz2" | "gz" | "rar" | "tar" | "xz" | "zip" => IconName::FileArchive,
        "doc" | "docx" | "epub" | "md" | "odt" | "pages" | "pdf" | "rtf" | "txt" => {
            IconName::FileText
        }
        _ => IconName::Paperclip,
    }
}

fn size_label(bytes: u64) -> String {
    const MEGABYTE: u64 = 1024 * 1024;
    if bytes < MEGABYTE {
        t!("mail.kilobytes", size = bytes.div_ceil(1024)).into_owned()
    } else {
        let size = Rules::current().decimal(bytes as f64 / MEGABYTE as f64);
        t!("mail.megabytes", size = size).into_owned()
    }
}
