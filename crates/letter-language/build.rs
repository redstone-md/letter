//! Packs the texts of every language, so that the program carries all of them
//! and unpacks only the one it speaks.

use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fmt::Write as _,
    fs::{self, File},
    io::Write as _,
    path::{Path, PathBuf},
};

use flate2::{Compression, write::DeflateEncoder};

/// Between two texts of a pack.
const END: &str = "\0";
/// In place of a text that a language does not have.
const MISSING: &str = "\u{1}";
/// The rules of our languages, made as `docs/interface-languages.md` tells.
const RULES: &str = "data/cldr.blob";
/// How many of a hundred texts a language needs to be offered.
const READY: usize = 90;
/// A mark of the files, not a text.
const VERSION: &str = "_version";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=locales");
    println!("cargo:rerun-if-changed={RULES}");
    let out = PathBuf::from(env::var("OUT_DIR")?);
    pack(&out.join("cldr.pack"), &fs::read(RULES)?)?;
    // The loader of rust-i18n itself, so the files keep its format.
    let mut languages = rust_i18n_support::try_load_locales("locales", |_| false, false)?;
    languages.values_mut().for_each(|texts| {
        texts.remove(VERSION);
    });
    let keys: BTreeSet<&str> = languages
        .values()
        .flat_map(BTreeMap::keys)
        .map(String::as_str)
        .collect();
    let all: Vec<&str> = keys.iter().copied().collect();
    pack(&out.join("keys.pack"), all.join(END).as_bytes())?;

    let english = languages.get("en").map(BTreeMap::keys);
    let english: Vec<&String> = english.into_iter().flatten().collect();
    let mut list = String::from("[\n");
    for (language, texts_of) in &languages {
        let text = |key: &&str| texts_of.get(*key).map_or(MISSING, String::as_str);
        let texts: Vec<&str> = keys.iter().map(text).collect();
        pack(
            &out.join(format!("{language}.pack")),
            texts.join(END).as_bytes(),
        )?;
        let translated = english
            .iter()
            .filter(|key| texts_of.contains_key(**key))
            .count();
        let is_ready = translated * 100 >= english.len() * READY;
        let file = format!("concat!(env!(\"OUT_DIR\"), \"/{language}.pack\")");
        writeln!(
            list,
            "    (\"{language}\", {is_ready}, include_bytes!({file}).as_slice()),"
        )?;
    }
    list.push(']');
    fs::write(out.join("packs.rs"), list)?;
    Ok(())
}

fn pack(file: &Path, content: &[u8]) -> std::io::Result<()> {
    let mut packed = DeflateEncoder::new(File::create(file)?, Compression::best());
    packed.write_all(content)?;
    packed.finish()?;
    Ok(())
}
