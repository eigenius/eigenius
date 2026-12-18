// Copyright 2026 The Eigenius Authors
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Opening a lexicon snapshot and building the parser over it.
//!
//! The knobs (`SENSE_CAP`, `CELL_BEAM`) are **deliberately the measured ones** — the same constants
//! the parse-rate harness (`crates/eigenius-wordnet/tests/db_backed_encoding.rs`) uses. A demo that
//! parsed under different knobs would not be parsing the grammar the baseline measures, and the
//! pinned skeletons in `experiments/parsing/expected-readings.tsv` would not be the right pins.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eigenius_kernel::bootstrap::bootstrap_persistent;
use eigenius_kernel::dcg::{LexicalIndex, Parser, ReplaySenseRanker};
use eigenius_kernel::layer::Layer;
use eigenius_kernel::storage::PersistentBackend;
use eigenius_storage_rocksdb::RocksStore;

/// Adaptive-supertagging sense cap — `db_backed_encoding.rs::SENSE_CAP`.
pub const SENSE_CAP: usize = 2;

/// Per-cell beam — `db_backed_encoding.rs::CELL_BEAM`.
pub const CELL_BEAM: usize = 64;

/// How to build the parser over a snapshot.
pub struct ParserConfig {
    /// The reranker recording. **Exists → REPLAY it** (deterministic, no LLM, no network, no key —
    /// what the demo ships with). **Absent → RECORD** the live ranker into it, which needs
    /// `--features use-llm` and `ANTHROPIC_API_KEY`.
    pub ranks: Option<PathBuf>,
}

/// Copy the store to a scratch directory and open the `main` head there.
///
/// **Never opens the caller's snapshot directly**: RocksDB takes an exclusive lock and rewrites the
/// store it opens, so pointing this at a shared snapshot would mutate it. `EIGENIUS_DB_WORKDIR`
/// places the copy (default: the system temp dir).
pub fn open_head(snapshot: &Path) -> Result<Arc<Layer>, String> {
    open_head_and_backend(snapshot).map(|(head, _)| head)
}

/// Like [`open_head`], but also hands back the backend — the pipeline's persistent doc-layer
/// path (D67 §2) commits doc branches onto it. The working copy is disposable, so branch writes
/// never touch the caller's snapshot.
pub fn open_head_and_backend(
    snapshot: &Path,
) -> Result<(Arc<Layer>, Arc<dyn PersistentBackend>), String> {
    if !snapshot.join("CURRENT").exists() {
        return Err(format!(
            "no RocksDB store at {} (a valid store has a CURRENT file)",
            snapshot.display()
        ));
    }
    let work = working_copy(snapshot)?;
    let store =
        Arc::new(RocksStore::open(&work).map_err(|e| format!("open {}: {e:?}", work.display()))?);
    let backend: Arc<dyn PersistentBackend> = store;
    let ctx = bootstrap_persistent(Arc::clone(&backend)).map_err(|e| {
        format!(
            "cannot resume the snapshot — {e:?}.\n  The store's bootstrap must match the compiled \
             one: check out the seeding commit's ontologies/logic + ontologies/lexicon/closed-class, \
             or reseed."
        )
    })?;
    Ok((Arc::clone(ctx.head()), backend))
}

/// The sense-ranker arm for a run (the `--ranks` semantics): `None` path ⇒ cap-only; exists ⇒
/// REPLAY; absent ⇒ RECORD (needs `use-llm` + a key). Returned separately from the parser so
/// the DocumentPipeline's parser hook can install it ([`crate::pipeline::run`] — the pipeline
/// builds its own parser over the doc layer; D67 §3).
///
/// In RECORD mode the returned [`SenseRankArm`] must be [`SenseRankArm::flush`]ed after parsing, or
/// the run produces no replayable artifact; in REPLAY mode its [`SenseRankArm::replay`] tally says
/// whether the run reproduced the recorded one.
pub fn build_sense_ranker(
    ranks: &Option<PathBuf>,
) -> Result<
    (
        Option<Box<dyn eigenius_kernel::dcg::SenseRanker + Send + Sync>>,
        SenseRankArm,
    ),
    String,
> {
    build_sense_ranker_with_model(ranks, None, false)
}

/// Like [`build_sense_ranker`], with an optional explicit model override and resume flag for RECORD mode.
pub fn build_sense_ranker_with_model(
    ranks: &Option<PathBuf>,
    sense_model: Option<&str>,
    resume: bool,
) -> Result<
    (
        Option<Box<dyn eigenius_kernel::dcg::SenseRanker + Send + Sync>>,
        SenseRankArm,
    ),
    String,
> {
    let Some(path) = ranks else {
        // Cap-only. Legitimate, but it is a DIFFERENT experiment: with no ranker there is no sense
        // ELIMINATION at all, so the reading set is not the one the pins were verified against.
        eprintln!("contextual reranker: none — cap-only (pins may not match)");
        return Ok((None, SenseRankArm::CapOnly));
    };
    if path.exists() && !resume {
        let replay = Arc::new(
            ReplaySenseRanker::load(path)
                .map_err(|e| format!("--ranks {} could not be read: {e}", path.display()))?,
        );
        eprintln!(
            "contextual reranker: REPLAY from {} (deterministic, no LLM)",
            path.display()
        );
        return Ok((
            Some(Box::new(Arc::clone(&replay))),
            SenseRankArm::Replay(replay),
        ));
    }
    record(path.clone(), sense_model, resume)
}

/// The lazy parser over a resumed head: on-demand `lexicon:form` index probes (the only tractable
/// path at 7.6M resources — an eager full-chain scan OOMs).
pub fn build_parser(
    head: &Arc<Layer>,
    cfg: &ParserConfig,
) -> Result<(Parser, SenseRankArm), String> {
    let (ranker, recording) = build_sense_ranker(&cfg.ranks)?;
    let lex = LexicalIndex::build(Arc::clone(head));
    let mut parser = Parser::over(Arc::new(lex), Arc::clone(head))
        .with_sense_cap(SENSE_CAP)
        .with_cell_beam(CELL_BEAM);
    if let Some(r) = ranker {
        parser = parser.with_sense_ranker(r);
    }
    Ok((parser, recording))
}

/// The sense-rank arm a run installed, kept so the caller can finish it after the parse: write a live
/// recording, or read a replay's tally. Returned by [`build_parser`] and [`build_sense_ranker`].
pub enum SenseRankArm {
    /// No ranker: the static cap alone.
    CapOnly,
    /// A recorded `ranks.json`, replayed.
    Replay(Arc<ReplaySenseRanker>),
    /// A live ranker, recording as it answers.
    #[cfg(feature = "use-llm")]
    Live(
        std::sync::Arc<
            eigenius_kernel::dcg::RecordingSenseRanker<eigenius_kernel::dcg::LiveSenseRanker>,
        >,
        PathBuf,
    ),
}

impl SenseRankArm {
    /// Write the recording, if this run was recording. Call after the last parse: the artifact is
    /// what makes the run replayable without an LLM.
    pub fn flush(&self) -> Result<(), String> {
        match self {
            Self::CapOnly | Self::Replay(_) => Ok(()),
            #[cfg(feature = "use-llm")]
            Self::Live(rec, path) => {
                let n = rec
                    .write(path)
                    .map_err(|e| format!("write {}: {e}", path.display()))?;
                eprintln!("sense-ranks: recorded {n} rankings → {}", path.display());
                Ok(())
            }
        }
    }

    /// The replay, if this run replayed a recording: its tally is what says whether the run
    /// reproduced the recorded one.
    pub fn replay(&self) -> Option<&Arc<ReplaySenseRanker>> {
        match self {
            Self::Replay(r) => Some(r),
            _ => None,
        }
    }
}

#[cfg(feature = "use-llm")]
fn record(
    path: PathBuf,
    sense_model: Option<&str>,
    resume: bool,
) -> Result<
    (
        Option<Box<dyn eigenius_kernel::dcg::SenseRanker + Send + Sync>>,
        SenseRankArm,
    ),
    String,
> {
    let live = match sense_model.filter(|m| !m.is_empty()) {
        Some(m) => eigenius_kernel::dcg::sense_ranker::live_sense_ranker(
            &eigenius_kernel::dcg::model_config::ModelConfig::requested(
                m,
                eigenius_kernel::dcg::model_config::DEFAULT_MODEL,
                0,
            ),
        ),
        None => eigenius_kernel::dcg::live_sense_ranker_from_env(),
    };
    let Some(live) = live else {
        return Err(format!(
            "--ranks {} does not exist (RECORD mode) but the sense model's API key is unset",
            path.display()
        ));
    };
    let model_name = live.model().unwrap_or_default();
    let rec = std::sync::Arc::new(
        eigenius_kernel::dcg::RecordingSenseRanker::new(live).with_checkpoint(path.clone()),
    );
    let seeded = if resume && path.exists() {
        rec.load_checkpoint(&path)
            .map_err(|e| format!("resume --ranks {}: {e}", path.display()))?
    } else {
        0
    };
    eprintln!(
        "contextual reranker: {model_name} (live) — {} to {}{}",
        if seeded > 0 { "RESUMING" } else { "RECORDING" },
        path.display(),
        if seeded > 0 {
            format!(" ({seeded} checkpointed rankings preloaded)")
        } else {
            String::new()
        }
    );
    let boxed: Box<dyn eigenius_kernel::dcg::SenseRanker + Send + Sync> =
        Box::new(std::sync::Arc::clone(&rec));
    Ok((Some(boxed), SenseRankArm::Live(rec, path)))
}

/// **Fail loudly, never silently unranked.** Without `use-llm` there is no live ranker, so a
/// non-existent `--ranks` would degrade the run to cap-only — where sense ELIMINATION is off and the
/// reading set is not the one the pins were verified against.
#[cfg(not(feature = "use-llm"))]
fn record(
    path: PathBuf,
    _sense_model: Option<&str>,
    _resume: bool,
) -> Result<
    (
        Option<Box<dyn eigenius_kernel::dcg::SenseRanker + Send + Sync>>,
        SenseRankArm,
    ),
    String,
> {
    Err(format!(
        "--ranks {} does not exist, and this binary has no live ranker (built without \
         --features use-llm), so the run would silently degrade to CAP-ONLY.\n  To replay: point at \
         an existing ranks.json. To record: rebuild with --features use-llm.",
        path.display()
    ))
}

/// Deletes the working copy when the process ends. Held in a thread-local for the life of the run.
///
/// Without this each invocation leaks a full copy of the snapshot — ~1 GB — and on a tmpfs `/tmp`
/// that is RAM. A morning of emitter runs filled a 16 GB tmpfs (2026-08-03).
struct SnapshotWorkdir(PathBuf);

impl Drop for SnapshotWorkdir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

thread_local! {
    static SNAPSHOT_WORK: std::cell::RefCell<Option<SnapshotWorkdir>> =
        const { std::cell::RefCell::new(None) };
}

/// `cp -r --reflink=auto` the store into a scratch dir. Instant on a CoW filesystem.
fn working_copy(src: &Path) -> Result<PathBuf, String> {
    let root = std::env::var("EIGENIUS_DB_WORKDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let dst = root.join(format!("eigenius-encoding-work-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dst);
    let ok = std::process::Command::new("cp")
        .args(["-r", "--reflink=auto"])
        .arg(src)
        .arg(&dst)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        return Err(format!(
            "failed to copy snapshot {} → {}",
            src.display(),
            dst.display()
        ));
    }
    // Reap copies left by a run that was KILLED — `Drop` does not run on SIGKILL. Only reap a
    // directory whose owning process is gone.
    if let Ok(rd) = std::fs::read_dir(&root) {
        for e in rd.flatten() {
            let name = e.file_name();
            let Some(pid) = name
                .to_str()
                .and_then(|n| n.strip_prefix("eigenius-encoding-work-"))
            else {
                continue;
            };
            if !std::path::Path::new(&format!("/proc/{pid}")).exists() {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    eprintln!(
        "snapshot: working copy → {} (the source is left untouched; removed on exit)",
        dst.display()
    );
    SNAPSHOT_WORK.with(|slot| *slot.borrow_mut() = Some(SnapshotWorkdir(dst.clone())));
    Ok(dst)
}
