use letter_mail::AttachedFile;

const DOCUMENT: &[u8] = include_bytes!("cover.pdf");
const PICTURE: &[u8] = include_bytes!("cover.png");

/// Files with these names and a content that fits their ending.
pub(super) fn named(names: &[&str]) -> Vec<AttachedFile> {
    let file = |name: &&str| AttachedFile {
        name: (*name).to_owned(),
        data: if name.ends_with(".png") {
            PICTURE
        } else {
            DOCUMENT
        }
        .to_vec(),
    };
    names.iter().map(file).collect()
}
