//! What translates, and where its languages come from.

use std::{env, ffi::OsStr, path::PathBuf, sync::Arc};

use letter_core::AppPaths;
use letter_translate::{
    Catalogue, LocalTranslator, ModelError, ModelStore, Models, Program, Translator,
};

/// With this argument the program is its own helper.
const HELPER: &str = "--translate-lines";
/// The same helper for newer processors, beside the program. It is about three
/// times as fast, and not every package has it.
const FAST_HELPER: &str = "letter-translator";

/// Whether this process was started to translate and nothing else.
pub fn is_helper() -> bool {
    let mut arguments = env::args_os().skip(1);
    arguments.next().as_deref() == Some(OsStr::new(HELPER)) && arguments.next().is_none()
}

pub struct Translation {
    pub catalogue: Arc<Catalogue>,
    pub models: Arc<dyn ModelStore>,
    pub translator: Arc<dyn Translator>,
}

impl Translation {
    pub fn on_this_computer(paths: &AppPaths) -> Result<Self, ModelError> {
        let catalogue = Arc::new(Catalogue::built_in());
        let models = Models::new(paths.translation_dir(), catalogue.origin.clone())?;
        let models = Arc::new(models);
        let translator = LocalTranslator::new(helper(), catalogue.clone(), models.clone());
        Ok(Self {
            catalogue,
            models,
            translator: Arc::new(translator),
        })
    }

    /// The host that the languages are downloaded from.
    pub fn host(&self) -> &str {
        let address = self.catalogue.origin.split_once("://");
        address.map_or("", |(_, rest)| rest.split('/').next().unwrap_or_default())
    }
}

fn helper() -> Program {
    let own = env::current_exe().unwrap_or_else(|error| {
        tracing::error!(%error, "the program does not know where it is");
        PathBuf::new()
    });
    let fast = own.with_file_name(format!("{FAST_HELPER}{}", env::consts::EXE_SUFFIX));
    let own = Program {
        path: own,
        arguments: vec![HELPER.into()],
    };
    own.or_faster(&fast)
}
