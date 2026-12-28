//! `letter dry-run`: a read-only run of the rules over real mail. It works on
//! files of its own and leaves one local report.

use std::{
    io::Write,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::bail;
use clap::Args;
use letter_accounts::{Account, AccountRepository, KeyringSecretStore, SplitSecretStore};
use letter_core::{AppPaths, TomlFile};
use letter_settings::Settings;
use rust_i18n::t;
use tokio::{runtime::Builder, task::JoinHandle};

use self::{
    engine::{Engine, Outcome},
    findings::Findings,
    output::Output,
    report::{Detail, Problems},
    scratch::Scratch,
};
use super::launch::set_language;

mod engine;
mod findings;
mod gateway;
mod memory;
mod meter;
mod output;
mod report;
mod scratch;
#[cfg(all(test, target_os = "linux"))]
mod tests;
mod watch;

/// Close Letter meanwhile: some servers allow few connections at a time.
#[derive(Debug, Args)]
pub struct Options {
    /// Where to write the report. Without it, into your downloads folder.
    #[arg(long, value_name = "FILE")]
    report: Option<PathBuf>,
    /// Also write subjects and the decisive sentences into the report.
    #[arg(long)]
    with_text: bool,
    /// Read only this mailbox. May be given several times.
    #[arg(long, value_name = "ADDRESS")]
    mailbox: Vec<String>,
    /// Stop reading after so many minutes and report what is known by then.
    #[arg(long, value_name = "MINUTES", default_value_t = 120)]
    minutes: u64,
    /// The language of the report. Without it, that of Letter.
    #[arg(long, value_parser = ["en", "ru"])]
    language: Option<String>,
    /// Do not open the report in the browser.
    #[arg(long)]
    no_open: bool,
}

pub fn run(options: &Options) -> anyhow::Result<()> {
    let own = AppPaths::discover()?;
    let settings: Settings = TomlFile::new(own.settings_file()).load()?;
    let language = options.language.as_deref();
    set_language(language.or(settings.appearance.language.as_deref()));

    // Dropped last: its files can be deleted only when nobody uses them.
    let scratch = Scratch::take(&own)?;
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let accounts = AccountRepository::new(scratch.paths.accounts_file()).list()?;
    let mailboxes = chosen(accounts, &options.mailbox)?;
    let secrets = SplitSecretStore::new(KeyringSecretStore, KeyringSecretStore::LONGEST);
    let detail = match options.with_text {
        true => Detail::Text,
        false => Detail::Names,
    };
    let engine = Engine::new(
        scratch.paths.clone(),
        &settings,
        Arc::new(secrets),
        &mailboxes,
        runtime.handle(),
    )?;
    let run = DryRun {
        engine: Arc::new(engine),
        mailboxes: mailboxes.into(),
        output: Output::new(options.report.clone()),
        detail,
    };
    let limit = Duration::from_secs(options.minutes.saturating_mul(60));
    runtime.block_on(run.finish(limit, !options.no_open))
}

/// All mailboxes, or those that were asked for.
fn chosen(mut accounts: Vec<Account>, wanted: &[String]) -> anyhow::Result<Vec<Account>> {
    if accounts.is_empty() {
        bail!("{}", t!("dry_run.console.no_mailboxes"));
    }
    let is_wanted =
        |account: &Account, address: &str| account.address.eq_ignore_ascii_case(address);
    let mut addresses = wanted.iter();
    if let Some(unknown) = addresses.find(|it| !accounts.iter().any(|known| is_wanted(known, it))) {
        bail!(
            "{}",
            t!("dry_run.console.unknown_mailbox", address = unknown)
        );
    }
    if !wanted.is_empty() {
        accounts.retain(|account| wanted.iter().any(|address| is_wanted(account, address)));
    }
    Ok(accounts)
}

#[derive(Clone)]
struct DryRun {
    engine: Arc<Engine>,
    mailboxes: Arc<[Account]>,
    output: Output,
    detail: Detail,
}

impl DryRun {
    async fn finish(self, limit: Duration, is_shown: bool) -> anyhow::Result<()> {
        self.report(None)?;
        say(&t!(
            "dry_run.console.start",
            path = self.output.path().display()
        ));
        if is_shown {
            self.output.open();
        }
        let mut writing: Option<JoinHandle<()>> = None;
        let mut written = Instant::now();
        let tick = || {
            let is_busy = writing.as_ref().is_some_and(|it| !it.is_finished());
            if is_busy || written.elapsed() < Duration::from_secs(report::RENEWED) {
                return;
            }
            written = Instant::now();
            let run = self.clone();
            writing = Some(tokio::task::spawn_blocking(move || {
                if let Err(error) = run.report(None) {
                    tracing::warn!(%error, "the report waits for its next version");
                }
            }));
        };
        let outcome = self
            .engine
            .read(&self.mailboxes, limit, interrupted(), tick);
        let outcome = outcome.await?;
        if let Some(writing) = writing {
            // An older version must not replace the last one.
            writing.await?;
        }
        self.report(Some(outcome))?;
        say(&t!(
            "dry_run.console.end",
            path = self.output.path().display()
        ));
        Ok(())
    }

    /// Writes the report as things stand. It blocks.
    fn report(&self, outcome: Option<Outcome>) -> anyhow::Result<()> {
        let ended = outcome.as_ref().map(|outcome| outcome.ended);
        let findings = Findings::gather(&self.engine, &self.mailboxes, ended)?;
        let problems = outcome.map_or_else(Problems::default, |outcome| Problems {
            missing: outcome.balance.missing(),
            faults: outcome.faults,
        });
        self.output
            .write(&report::page(&findings, &problems, self.detail))?;
        let total: u64 = findings.mailboxes.iter().map(|it| it.remote).sum();
        if ended.is_none() && total > 0 {
            say(&t!(
                "dry_run.console.progress",
                read = findings.mailboxes.iter().map(|it| it.local).sum::<u64>(),
                total = total,
                cases = findings.cases.len()
            ));
        }
        Ok(())
    }
}

/// Ends with Ctrl+C. The report is still written then.
async fn interrupted() {
    if tokio::signal::ctrl_c().await.is_err() {
        // Without a console there is nobody to press it.
        std::future::pending::<()>().await;
    }
    say(&t!("dry_run.console.stopping"));
    // Whoever presses it again does not want to wait. The next run cleans up.
    tokio::spawn(async {
        if tokio::signal::ctrl_c().await.is_ok() {
            std::process::exit(130);
        }
    });
}

/// Nobody has to read along, so a closed output is no error.
fn say(line: &str) {
    let _closed = writeln!(std::io::stdout(), "{line}");
}
