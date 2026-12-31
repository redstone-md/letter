//! Brings languages to this computer: only after a yes, with progress and a
//! way to stop.

use std::{sync::Arc, time::Duration};

use futures::{StreamExt, channel::mpsc};
use gpui::Context;
use letter_mail::MessageId;
use letter_translate::{Model, ModelError, ModelStore};
use rust_i18n::t;

use super::state::{Download, DownloadFault, Phase, Translations, Work};
use crate::session::Session;

/// So often the line counts what has arrived.
pub const COUNTING: Duration = Duration::from_millis(200);

enum Arrival {
    Bytes(u64),
    End(Result<(), ModelError>),
}

impl Session {
    pub fn download_languages(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let Some(service) = self.services.translation.clone() else {
            return;
        };
        let runtime = self.services.runtime.handle().clone();
        let translations = self.area_mut::<Translations>();
        let pair = translations.mails.get(&id).and_then(|mail| mail.pair());
        let route = pair.and_then(|pair| service.catalogue.route(&pair));
        let Some(route) = route.filter(|_| translations.download.is_none()) else {
            return;
        };
        let missing = route.into_iter().filter(|model| !service.models.has(model));
        let missing: Vec<Model> = missing.cloned().collect();
        let total = missing.iter().map(Model::download).sum();
        let (tell, mut arrivals) = mpsc::unbounded();
        let store = service.models.clone();
        let worker = runtime.spawn(async move {
            let result = fetch_all(store, missing, &tell).await;
            // Nobody counts for a window that is gone.
            let _closed = tell.unbounded_send(Arrival::End(result));
        });
        let counting = cx.spawn(async move |this, cx| {
            while let Some(arrival) = arrivals.next().await {
                let mut last = arrival;
                while let (Arrival::Bytes(_), Ok(next)) = (&last, arrivals.try_recv()) {
                    last = next;
                }
                let is_there = this.update(cx, |session, cx| {
                    session.follow_languages(id, last, cx);
                    cx.notify();
                });
                if is_there.is_err() {
                    return;
                }
                cx.background_executor().timer(COUNTING).await;
            }
        });
        translations.download = Some(Download {
            message: id,
            received: 0,
            total,
            _work: Work {
                worker,
                _listening: counting,
            },
        });
        cx.notify();
    }

    fn follow_languages(&mut self, id: MessageId, arrival: Arrival, cx: &mut Context<Self>) {
        let translations = self.area_mut::<Translations>();
        match arrival {
            Arrival::Bytes(received) => {
                if let Some(download) = &mut translations.download {
                    download.received = received;
                }
            }
            Arrival::End(result) => {
                translations.download = None;
                if let Err(error) = result {
                    tracing::warn!(%error, "a language was not downloaded");
                    self.report_language_fault((&error).into(), cx);
                }
                // Another mail may have waited for the same language.
                let waiting = self.area_mut::<Translations>().mails.iter();
                let waiting: Vec<_> = waiting
                    .filter(|(_, mail)| matches!(mail.phase, Phase::Missing(_)))
                    .map(|(id, _)| *id)
                    .chain([id])
                    .collect();
                for id in waiting {
                    self.look_for_way(id, cx);
                }
            }
        }
    }

    fn report_language_fault(&mut self, fault: DownloadFault, cx: &mut Context<Self>) {
        let words = match fault {
            DownloadFault::Offline => t!("translation.fault.offline"),
            DownloadFault::Disk => t!("translation.fault.disk"),
            DownloadFault::Refused => t!("translation.fault.refused"),
        };
        self.inform(words, cx);
    }

    /// Stops the download that a mail asked for. Nothing of it is left.
    pub fn stop_language_download(&mut self, id: MessageId) {
        let download = &mut self.area_mut::<Translations>().download;
        if download.as_ref().is_some_and(|it| it.message == id) {
            *download = None;
        }
    }
}

async fn fetch_all(
    store: Arc<dyn ModelStore>,
    models: Vec<Model>,
    tell: &mpsc::UnboundedSender<Arrival>,
) -> Result<(), ModelError> {
    let mut before = 0;
    for model in models {
        let tell = tell.clone();
        let progress = move |bytes| {
            let _closed = tell.unbounded_send(Arrival::Bytes(before + bytes));
        };
        store.fetch(&model, Arc::new(progress)).await?;
        before += model.download();
    }
    Ok(())
}
