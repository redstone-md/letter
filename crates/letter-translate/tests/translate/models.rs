use std::{path::Path, sync::Arc};

use letter_translate::{Catalogue, LanguagePair, Model, ModelError, ModelStore, Models};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

/// "the weights of a model" and "its words", packed with zstd.
const WEIGHTS: &str = "the weights of a model";
const WORDS: &str = "its words";

/// Serves the same bytes for each path that contains the name.
async fn server(files: Vec<(&'static str, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut request = [0; 2048];
            let read = stream.read(&mut request).await.unwrap_or(0);
            let request = String::from_utf8_lossy(&request[..read]).into_owned();
            let file = files.iter().find(|(name, _)| request.contains(name));
            let content = file.map(|(_, content)| content.clone()).unwrap_or_default();
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                content.len()
            );
            let _ = stream.write_all(head.as_bytes()).await;
            let _ = stream.write_all(&content).await;
        }
    });
    format!("http://{address}/")
}

/// A frame of zstd with one raw block.
fn packed(text: &str) -> Vec<u8> {
    let mut frame = vec![0x28, 0xb5, 0x2f, 0xfd, 0x20, text.len() as u8];
    let block = (text.len() as u32) << 3 | 1;
    frame.extend_from_slice(&block.to_le_bytes()[..3]);
    frame.extend_from_slice(text.as_bytes());
    frame
}

fn model() -> Model {
    let list = format!(
        r#"origin = ""
        [[pair]]
        from = "cs"
        to = "en"
        version = "1.0"
        model = {{ path = "weights.zst", packed = 31, packed-sha256 = "{}", size = 22, sha256 = "{}" }}
        vocab = {{ path = "words.zst", packed = 18, packed-sha256 = "{}", size = 9, sha256 = "{}" }}"#,
        WEIGHTS_PACKED, WEIGHTS_SUM, WORDS_PACKED, WORDS_SUM,
    );
    let catalogue: Catalogue = toml::from_str(&list).expect("a list");
    catalogue.models.into_iter().next().expect("a model")
}

const WEIGHTS_PACKED: &str = "17803a900a7b9458eb8d5a1e8ef2b05057e2019f878d3449cd060638086b544b";
const WEIGHTS_SUM: &str = "5e2202d66fe5e1be93a8f3fe8598de64470b9855164b1d2d57d1fef9aeeda52c";
const WORDS_PACKED: &str = "a9bcc60f33b6c63b52176deb3b1c80ec1660eb19eeb38a590d992d55fe6376c3";
const WORDS_SUM: &str = "0c295335a7eb766521871e542d8260a54467bd52c6e1e39dccb2a6f79b068dc8";

fn names(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).expect("the folder");
    let name = |entry: std::fs::DirEntry| entry.file_name().to_string_lossy().into_owned();
    entries.flatten().map(name).collect()
}

#[tokio::test]
async fn a_language_is_there_only_when_all_of_it_is_right() {
    let folder = tempfile::tempdir().expect("a folder");
    let model = model();
    let right = packed(WEIGHTS);
    let mut forged = right.clone();
    forged[10] ^= 1;
    let cut = right[..20].to_vec();

    for wrong in [forged, cut, Vec::new()] {
        let origin = server(vec![("weights", wrong), ("words", packed(WORDS))]).await;
        let models = Models::new(folder.path().to_owned(), origin).expect("a store");
        let refused = models.fetch(&model, Arc::new(|_| {})).await;
        assert!(
            matches!(refused, Err(ModelError::Changed { .. })),
            "{refused:?}"
        );
        assert!(!models.has(&model));
        assert!(names(folder.path()).is_empty());
    }

    let origin = server(vec![("weights", right), ("words", packed(WORDS))]).await;
    let models = Models::new(folder.path().to_owned(), origin).expect("a store");
    models
        .fetch(&model, Arc::new(|_| {}))
        .await
        .expect("the language");
    assert!(models.has(&model));
    let weights = std::fs::read_to_string(models.path(&model).join("model"));
    assert_eq!(weights.expect("the file"), WEIGHTS);
    models.remove(&model).expect("removed");
    assert!(!models.has(&model));
}

#[test]
fn the_built_in_list_leads_through_english() {
    let catalogue = Catalogue::built_in();
    let route = |from, to| {
        let route = catalogue.route(&LanguagePair::new(from, to))?;
        Some(
            route
                .iter()
                .map(|model| model.pair().to_string())
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        route("cs", "ru"),
        Some(vec!["cs-en".into(), "en-ru".into()])
    );
    assert_eq!(route("en", "ru"), Some(vec!["en-ru".into()]));
    assert_eq!(route("ga", "ru"), None);
    assert_eq!(route("ru", "ru"), None);
    assert!(catalogue.origin.starts_with("https://"));
    let files = catalogue
        .models
        .iter()
        .flat_map(|model| [&model.model, &model.vocab]);
    for file in files {
        assert!(!file.path.contains(".."), "{}", file.path);
        assert_eq!(file.sha256.len() + file.packed_sha256.len(), 128);
    }
}
