use std::{fmt::Debug, io::Read, sync::LazyLock};

use flate2::read::DeflateDecoder;
use icu_provider_blob::BlobDataProvider;

const PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cldr.pack"));

static PROVIDER: LazyLock<BlobDataProvider> = LazyLock::new(|| {
    let mut data = Vec::new();
    DeflateDecoder::new(PACK)
        .read_to_end(&mut data)
        .expect("the build packed this data");
    BlobDataProvider::try_new_from_blob(data.into_boxed_slice())
        .expect("data/cldr.blob belongs to this version of ICU")
});

/// The CLDR for our languages. `docs/interface-languages.md` tells how it is made.
pub fn provider() -> &'static BlobDataProvider {
    &PROVIDER
}

/// The data is part of the program, and a test opens all of it.
pub fn held<T, E: Debug>(rules: Result<T, E>) -> T {
    rules.expect("data/cldr.blob holds every language of the list")
}
