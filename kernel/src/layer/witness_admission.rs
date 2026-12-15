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

//! D49 §6 chain-witness admission.
//!
//! Whether a `Layer` admits a `ChainWitness` key is a pure deterministic function of that Layer's
//! Trace-class resources — content-addressed transitively via the Layer's own content hash, so
//! nothing here is persisted.
//!
//! **Answered by direct lookup, not by a materialised index.** A [`WitnessKey`] carries the IRI of
//! the resource it grounds, so [`layer_admits_witness`] goes to that one resource. An earlier
//! implementation built a `BTreeMap<WitnessKey, ()>` of every witness in the layer, cached it in a
//! `OnceLock` on `Layer`, and answered by membership test; that cost memory proportional to the
//! layer's trace count for the lifetime of the layer, and reduced every miss to a bare `false`
//! carrying no reason. Direct lookup is O(1) in memory and holds the specific resource at the point
//! of the decision (D66 slice 0).
//!
//! **A decision procedure, not an admission decision.** The `witness:Is*As` types have zero
//! constructors, so no term inhabits them and this function is the only way one comes into
//! existence — see `Val::ChainWitness` in `nbe/val.rs` for the full anatomy. This module used to
//! call itself part of the TCB on that basis: *"the witness itself is postulated, and a wrong
//! admission cannot be caught downstream because an axiom has no proof to re-check."*
//!
//! **The index — when there was one — was a cache, and that is what closes P7's open question** (`judgements-warrants-
//! build-plan.md` §"Open after P7": *"the index is a cache over relations — rebuildable,
//! droppable"*). Nothing about a witness is stored; every answer is recomputed from the layer's
//! Trace resources and the propositions they name. Delete this module's caches and the answers do
//! not change.
//!
//! **The CONSTANT SPECIFICATION is not, and must not be.** An earlier version of this comment said
//! the TCB claim "stops being true" for all three families. That over-generalised.
//! `judgements-and-warrants.tex` §"Witnesses and the Trusted Computing Base" is explicit: *"The
//! Verified state is provable, whereas Declared and Observed states are postulated … Postulation is
//! the correct semantic operation for attributions: verification is impossible because an
//! attribution merely asserts that an agent made a claim or that a physical recording occurred."*
//! And it names the TCB as the kernel's checker, each hosted external checker, each comorphism,
//! **and the constant specification governing attributions**.
//!
//! Recomputing the *lookup* does not help there: it recomputes the same trusted assertion. The
//! chain says an agent declared `P`; nothing can check that they did. So:
//!
//! - `Declared` and `Observed` — the lookup is a decision procedure, the FACT is postulated. In the
//!   TCB permanently, and correctly.
//! - `Verified` — the paper classifies it as *provable*, and D87 is what made the proof actually
//!   re-runnable: the trace now carries the checker's `prov:judgement` plus the five inputs the
//!   verdict is a deterministic function of, so any party can re-run `check_proof` and get the same
//!   answer — see `a_verdict_is_recomputable_from_what_the_trace_pins`.
//!
//! **The types stay declared and the premises stay on the constructors.** Removing
//! `witness:IsVerifiedAs` was proposed and does not work: `Certificate.verified` without its
//! premise is unconditional, so `Verified(iri)` would be certifiable for any proposition and the
//! grade assertable by anyone writing a certificate.
//!
//! **Two caches sit on top, and both fail conservatively.** `LayerHandle::has_witness_candidates`
//! prunes a layer that stamped no candidate and deserializes as `true`, so an old handle is probed
//! rather than skipped; [`any_trace_targeting`] treats a poisoned lock as in-flight and falls back
//! to the full scan. Each turns a wrong guess into a refused certificate, never an admitted one,
//! which is what "droppable" means concretely: delete either and the answers do not change.
//!
//! Lookup is the parent-chain walk: `lookup_chain_witness(&Layer, &key)` tries each Layer top-down,
//! returning true on the first hit whose credit still stands.
//!
//! **First-hit-wins is not sound on its own, and used to be claimed here as if it were**
//!. The old argument was that "Layer immutability means a once-admitted witness stays
//! admitted in all descendants". Immutability makes the RECORD stable; it does not make the MEANING
//! of what was recorded stable, because a descendant can rebind a name the proposition mentions, and
//! proposition identity has no environment in it. Widening a class a proposition quantifies over
//! makes the claim strictly stronger than the one that earned the credit. So a hit below a rebinding
//! of something the proposition depends on is refused — see `rebinding_invalidates_credit`.

use crate::layer::Layer;
use crate::observability::{field, operation};
use crate::ontology::resource::Resource;
use crate::ontology::well_known as wk;
use crate::ontology::{Iri, Value};
use crate::program::eigentt_type_mirror::CodecNames;
use crate::witness::{hash_proposition_exp, WitnessCategory, WitnessKey};
use std::collections::BTreeSet;
use std::sync::Arc;

/// D54: the `justification:Conclusion` class IRI and its `proposition`
/// property. Named here (rather than in `well_known`) because the D49
/// witness machinery is the one kernel site that is intrinsically
/// reasoning-aware — it builds the witnesses `justification:Grounds` consumes.
const CONCLUSION_CLASS: &str = "urn:eigenius:justification:Conclusion";
const CONCLUSION_GROUNDS_JUDGEMENT: &str = "urn:eigenius:justification:grounds_judgement";
/// A PROOF judgement — `holds(logic, t, P)`. This, and not the grounds judgement, is what
/// establishes `Verified`. Carried by any proposition-bearing resource, not only a conclusion
/// (D89 §2): whether a resource attests `Verified` is read off the property it carries, never off
/// its class.
const PROOF_JUDGEMENT: &str = "urn:eigenius:justification:proof_judgement";

/// Does `layer` itself admit `key`?
///
/// **Direct lookup — nothing is built and nothing is retained.** A [`WitnessKey`] carries the IRI of
/// the grounded resource, so "does this layer admit this key" is answerable by going to the one
/// resource that could produce it. The predecessor materialised *every* witness in the layer into a
/// cached `BTreeMap` and answered by membership test, which cost memory proportional to the layer's
/// trace count and could not say why a miss missed.
///
/// Two routes, mirroring the two ways a witness arises (D49 §6):
///
/// - **self-attesting** — the key's IRI *is* the resource. A committed resource carrying a
///   `justification:proof_judgement` is `Verified` on its own IRI — a conclusion, or a declaration
///   whose author supplied a checked proof (D89 §2). Reached by
///   [`Layer::get_resource`], which is layer-local. A `institution:EmittedDerivation`
///   used to be `Derived` on its own IRI (D52); it now attests nothing, because a program's
///   output is not a ground — see `trace_category`.
/// - **trace-attested** — a Trace resource *defined in this layer* points at the target through
///   `prov:resource`. Reached through the triple index, since that property is
///   `core:resource`-typed and therefore indexed.
///
/// The target itself is resolved with [`Layer::resolve`] (a chain walk), because a trace committed
/// here may attest a resource that lives in an ancestor — the same behaviour the index had.
pub fn layer_admits_witness(layer: &Layer, key: &WitnessKey) -> bool {
    // 0. Skip outright if the layer holds nothing that could ever admit a witness. This is the job
    //    the materialised index used to do by caching an empty map — now a stamped bit on the
    //    handle, so it costs no probe and survives process restarts. A lexicon layer answers here.
    if !layer.has_witness_candidates() {
        return false;
    }
    // 1. Self-attesting. `get_resource` is layer-local (it gates on `defined_iris`), which is the
    //    "defined in THIS layer" condition the candidate scan used to enforce explicitly.
    if let Some(resource) = layer.get_resource(&key.iri) {
        let emitted = match key.category {
            WitnessCategory::Verified => emit_from_proof_judgement(layer, &resource),
            _ => None,
        };
        if emitted.as_ref() == Some(key) {
            return true;
        }
    }
    // 2. Trace-attested.
    any_trace_targeting(layer, &key.iri, |trace| {
        trace.is_a().iter().any(|cls| {
            trace_category(cls.as_str()).is_some_and(|category| {
                category == key.category
                    && emit_from_trace(layer, trace, category).as_ref() == Some(key)
            })
        })
    })
}

/// Hash a stored proposition **the way the check side does**: decode it against the layer, then hash
/// the resulting `Exp`.
///
/// The check side receives an already-decoded, already-evaluated `Val` and hashes its readback
/// (`kernel/src/program/check_hooks.rs:76`). Hashing the *stored* JSON instead — what this replaces —
/// agreed with that only as long as nothing could make the written form differ from the interpreted
/// one. Definitions are exactly that (D66 §4): the author writes the folded name, the checker sees the
/// unfolded body. Decoding here is what keeps the two ends on the same term.
///
/// No evaluation: a definition's body is stored already normalized (D9) and peel-and-substitute forms
/// no redex (D8), so the decoded term *is* the normal form.
///
/// `None` on a decode failure — the same "no witness" outcome as before, but no longer silent: it logs
/// through the operation table naming the resource, so a lookup miss caused by an undecodable
/// proposition is distinguishable from an absent one (D66 §4.2).
fn hash_stored_proposition(layer: &Layer, owner: &Iri, encoded: &Value) -> Option<[u8; 32]> {
    let decoded = match crate::program::eigentt_type_mirror::decode_type(encoded, layer) {
        Ok(exp) => exp,
        Err(e) => {
            tracing::warn!(
                { field::OPERATION } = operation::WITNESS_DECODE,
                { field::ERROR_KIND } = "proposition_decode_failed",
                { field::ERROR_MESSAGE } = %format!("{e:?}"),
                resource_iri = %owner,
                "stored proposition did not decode; no witness can be admitted for it"
            );
            return None;
        }
    };
    hash_normal_proposition(layer, owner, &decoded)
}

/// Hash a decoded proposition in its NORMAL form — evaluated in the layer's environment and read
/// back, which is exactly what the check side hashes (`check_hooks.rs` reads back the cited
/// proposition's value).
///
/// The emit side used to hash the decoded term as it stood, on the invariant that a decoded term
/// is already normal (D66 D8/D9). D99 §10 broke that invariant on purpose: the codec now carries
/// forms that reduce — a field of a named resource, `J` on `refl` — so a definition unfolded over
/// a named location (`variant:At(q, syn:Leu44)`) decodes to `field(Leu44, start)`, which evaluation
/// reduces to `44`. Hashing the unreduced term keyed a different proposition from the one any
/// citation names. Normalizing here is the check side's procedure, so the two ends agree by
/// construction rather than by a restriction on what the codec may carry.
///
/// `None` on an evaluation or encoding failure, logged with the owner's IRI — the same "no witness"
/// outcome as an undecodable proposition, and distinguishable from an absent one.
fn hash_normal_proposition(
    layer: &Layer,
    owner: &Iri,
    prop: &crate::nbe::term::Exp,
) -> Option<[u8; 32]> {
    let layer_arc = Arc::new(layer.clone());
    let env = crate::nbe::env_global::Env::of(Arc::clone(&layer_arc));
    let normal = match crate::nbe::eval::eval_env(prop, &crate::nbe::env::Rho::Nil, &env)
        .and_then(|v| crate::nbe::readback::try_readback_val(0, &v))
    {
        Ok(exp) => exp,
        Err(e) => {
            tracing::warn!(
                { field::OPERATION } = operation::WITNESS_DECODE,
                { field::ERROR_KIND } = "proposition_eval_failed",
                { field::ERROR_MESSAGE } = %format!("{e:?}"),
                resource_iri = %owner,
                "decoded proposition did not evaluate/readback; no witness can be admitted for it"
            );
            return None;
        }
    };
    let codec = CodecNames::from_layer(layer).with_typing_layer(layer_arc);
    match hash_proposition_exp(&normal, &codec) {
        Ok(h) => Some(h),
        Err(e) => {
            tracing::warn!(
                { field::OPERATION } = operation::WITNESS_DECODE,
                { field::ERROR_KIND } = "proposition_encode_failed",
                { field::ERROR_MESSAGE } = %format!("{e:?}"),
                resource_iri = %owner,
                "normalized proposition did not re-encode; no witness can be admitted for it"
            );
            None
        }
    }
}

/// Could `resource` ever admit a `ChainWitness`?
///
/// True for the six classes [`layer_admits_witness`] can emit from — the five Trace classes and an
/// `institution:EmittedDerivation` — and for any resource carrying a
/// `justification:proof_judgement`, whatever its class (D89 §2). Stamped over a
/// layer's resources at write time into [`LayerHandle::has_witness_candidates`], so a chain walk can
/// skip a layer that holds none without probing it — the job the materialised index used to do by
/// caching an empty map.
pub fn is_witness_candidate(resource: &Resource) -> bool {
    let attests_a_proof = Iri::parse(PROOF_JUDGEMENT)
        .ok()
        .is_some_and(|i| resource.get(&i).is_some());
    attests_a_proof
        || resource.is_a().iter().any(|c| {
            let c = c.as_str();
            trace_category(c).is_some() || c == wk::INSTITUTION_EMITTED_DERIVATION
        })
}

/// The witness category a Trace class attests, or `None` if the class is not a Trace.
///
/// All THREE grounding families are here, across four Trace classes: `ProgramTrace`
/// grounds nothing. It said "four" grounding families until P4's three-grounds change removed
/// `Derived`, and "five" Trace classes until `2026-09-05` removed the arm for
/// `reflection:ExternalExecutionTrace`.
///
/// **That fifth arm named a class no ontology declared.** The class was minted so a
/// required `prov:derivation` slot — typed at `prov:ProductionTrace`, so unable to name the
/// `DeclarationTrace` a transcription carries — could be filled. The requirement was then replaced
/// by `prov:was_generated_by`, which is uniform across a kernel run and a transcribed one, and the
/// class went with it. The constant, this arm and the remedy string below outlived it. Nothing in
/// the tree was ever an instance: the WRN chain names it only in comments explaining what it
/// stopped doing, and the one test that built one used `LayerBuilder::build`, which does not
/// validate. The two namespaces it was spelled in — `reflection:` in the constant, `prov:` in
/// `witness:IsDeclaredAs`'s description — never agreed either. `VerificationTrace` was absent until
/// `2026-08-21` on the reasoning that it would arrive with D49 §7's comorphism-reified
/// `VerifiedPropositionView` — a chain artifact holding a Lean proof's proposition in EigenTT form.
/// That deferred the wrong half, and the view is now deleted: it is how a Lean proof's proposition
/// would have reached the trace, not what makes a `VerificationTrace` admit a witness, and D74's
/// forward externalization replaced the route it served (D51 §3). The trace already names its
/// target through `prov:resource`, so `emit_from_trace` reads the target's `canonical_proposition`
/// for it exactly as it does for the other three — nothing about the Verified category needs
/// special handling here.
///
/// The consequence of the omission was a witness with no artifact: `emit_from_proof_judgement`
/// synthesised a Verified key straight from the sentence, so every Verified witness on every chain
/// was traceless, breaking D39 §5's invariant that the trace and the witness are two projections of
/// one validator event.
fn trace_category(class_iri: &str) -> Option<WitnessCategory> {
    match class_iri {
        wk::DECLARATION_TRACE => Some(WitnessCategory::Declared),
        wk::OBSERVATION_TRACE => Some(WitnessCategory::Observed),
        // A `ProgramTrace` grounds NOTHING. It records that a run happened —
        // provenance — and a computed claim does not rest on the fact that a
        // computation ran. It rests on the assertion that the plan denotes a
        // function `I -> O`, which is Declared by an accountable agent and which
        // no execution can establish, and on the inputs, which are Observed. The
        // composite `App(Declared(plan), Observed(inputs))` is built from those
        // two, so the run record is not a third ground.
        wk::PROGRAM_TRACE => None,
        wk::VERIFICATION_TRACE => Some(WitnessCategory::Verified),
        // An author recording that a program ran elsewhere. A transcription
        // establishes only that someone asserts the run happened, so it is DECLARED, and
        // `declared_by` is required on the class, so the assertion always has an agent behind
        // it. This arm was the one place the old four-category split had the right instinct:
        // it already refused to call a run record a ground of its own kind. Now that
        // `ProgramTrace` grounds nothing either, the two agree.
        _ => None,
    }
}

/// Visit each Trace resource **defined in this layer** whose `prov:resource` is `target`,
/// returning `true` at the first one `f` accepts. Short-circuits; holds one resource at a time.
///
/// **Only STORED layers can use the index.** `autoonload_dispatch` runs before `persist`, so the
/// layer being validated is not yet indexed — and same-layer witnesses are ordinary (a bridge and
/// the sentence citing it commit together). Such a layer is in `storage.pending`, which is the
/// "stored vs in-flight" test `layer::index` already uses; for it, and for backend-less in-memory
/// chains, fall back to iterating the layer.
///
/// The fallback is the expensive path, and the reason the predecessor's doc warned about it:
/// `iter_resources` pages in every `defined_iri`, ~8 s per WordNet/UMLS chunk. It landed entirely
/// on the FAILURE path — a hit finds its witness in the top layer and returns, a miss walks to the
/// root. Measured 2026-08-03 on `demo/prose-to-formulas`: 0.75 s committing, **127 s** rejecting,
/// same certificate shape. Two things keep that fixed here: stored layers take the indexed path,
/// and this scan stops at the first accepted trace instead of building keys for all of them.
fn any_trace_targeting<F>(layer: &Layer, target: &Iri, mut f: F) -> bool
where
    F: FnMut(&Resource) -> bool,
{
    let in_flight = layer
        .storage()
        .pending
        .read()
        .map(|p| p.contains_key(layer.id()))
        .unwrap_or(true);
    let indexed = !in_flight && layer.storage().persistent_backend.is_some();

    if !indexed {
        return layer
            .iter_resources()
            .any(|(_, r)| resolve_target_iri(&r).as_ref() == Some(target) && f(&r));
    }

    let Ok(resource_prop) = Iri::parse(wk::REFLECTION_RESOURCE) else {
        return false;
    };
    for hit in layer
        .storage()
        .triple_index
        .scan_predicate_object(&resource_prop, target)
    {
        let Ok((subject, defining)) = hit else {
            continue;
        };
        if &defining != layer.id() {
            continue;
        }
        if let Some(trace) = layer.get_resource(&subject) {
            if f(&trace) {
                return true;
            }
        }
    }
    false
}

/// D54: admit a resource as a `Verified` witness — but ONLY on the strength of a proof term.
///
/// Any proposition-bearing resource may carry the proof (D89 §2): a `justification:Declaration`
/// whose author supplied one — a manually authored claim with a checked proof, `Verified` beside its
/// `Declared` provenance — or a `justification:Conclusion` that holds a proof besides its grounds.
/// It was keyed on the Conclusion class, which left the declaration case, the one D89 names,
/// unrepresentable: a Conclusion requires grounds, and a proved proposition has no grounds but
/// itself.
///
/// A conclusion carries up to two judgements, and they say different things:
///
/// - `justification:grounds_judgement` is `holds(kernel, c, Certificate(j, P))` — *a
///   checker verified the certificate c*. It does **not** say `P`. A
///   certificate records the grounds a claim rests on; it is not factive.
/// - `justification:proof_judgement` is `holds(logic, t, P)` — *a checker verified `t`
///   against `P` itself*. That is factive, and it is what `Verified` means.
///
/// **Only the second admits a witness.** Minting `Verified` from the first was
/// the substitution the two-layer separation exists to forbid: the witness is
/// what a later `Certificate.verified(iri, P)` consumes, so a conclusion
/// resting on nothing but `Declared("…")` laundered into a proof exactly one
/// citation downstream, and `is_fully_verified` answered true for it.
///
/// A conclusion with no proof term therefore admits NO witness here. That is a
/// deliberate tightening of D54 lemma citation: a lemma can be cited as
/// `verified` only if it was proved, not merely justified.
///
/// The hash must match what a citing certificate produces. A consumer supplies
/// `P` directly; `hash_proposition_exp` hashes the decoded `Exp`, so both sides
/// hash the same term — see
/// `a_projected_proposition_hashes_as_the_same_proposition_stored_flat`.
fn emit_from_proof_judgement(layer: &Layer, sentence: &Resource) -> Option<WitnessKey> {
    let sentence_iri = sentence.id().cloned()?;
    let proof_iri = Iri::parse(PROOF_JUDGEMENT).ok()?;
    let stored = sentence.get(&proof_iri)?;
    let proof = crate::program::eigentt_type_mirror::decode_judgement(stored, layer).ok()?;

    // The proof's type IS the proposition — no certificate to unwrap. If it is
    // a `Certificate(...)`, the slot holds a certificate judgement rather than
    // a proof, and it establishes nothing about the proposition.
    if crate::program::eigentt_type_mirror::certificate_indices(&proof.typ).is_some() {
        tracing::warn!(
            { field::OPERATION } = operation::WITNESS_DECODE,
            { field::ERROR_KIND } = "proof_is_a_certificate",
            resource_iri = %sentence_iri,
            "justification:proof_judgement holds a certificate judgement, not a proof of the \
             proposition; no Verified witness admitted"
        );
        return None;
    }

    let prop_hash = hash_normal_proposition(layer, &sentence_iri, &proof.typ)?;
    Some(WitnessKey {
        category: WitnessCategory::Verified,
        iri: sentence_iri,
        prop_hash,
    })
}

/// Read a Trace resource's target IRI and the target's
/// `canonical_proposition`; build a `WitnessKey`. When
/// `canonical_proposition` is absent on the target resource, fall back
/// to the D39 §4.1 default proposition `Asserts(target_iri)` — built
/// via [`default_asserts_proposition`]. The fallback path requires the
/// chain to provide `core:Asserts` (it does once core ontology has
/// loaded); pre-bootstrap chains where `core:Asserts` doesn't resolve
/// fail silently (returning `None`) so witness-index construction
/// can't deadlock the bootstrap path.
fn emit_from_trace(
    layer: &Layer,
    trace: &Resource,
    category: WitnessCategory,
) -> Option<WitnessKey> {
    let target_iri = resolve_target_iri(trace)?;
    // D87 §7 — a `VerificationTrace` carries the checker's RESULT, and the result is what admits
    // the witness. `prov:judgement` is `holds(logic, t, P)`; `P` is what a checker verified `t`
    // against, so the key is built from the judgement's own type rather than from what the target
    // resource happens to say about itself.
    //
    // This is why `Verified` stopped being the family the index was a soundness boundary for. The
    // trace used to be a note that a check RAN, and the grade rested on the note; now it carries
    // the judgement, whose inputs the trace also pins (`prov:permitted_axioms`,
    // `prov:checker_identity`), so the verdict is recomputable rather than postulated.
    //
    // The refuse-a-certificate check is [`emit_from_proof_judgement`]'s, for the same reason: a
    // judgement whose type is a `Certificate(...)` says a checker verified the CERTIFICATE, which
    // establishes nothing about the proposition, and minting `Verified` from one launders a
    // conclusion resting on nothing but `Declared(...)` into a proof one citation downstream.
    if category == WitnessCategory::Verified {
        if let Some(stored) = Iri::parse(wk::PROV_JUDGEMENT)
            .ok()
            .and_then(|i| trace.get(&i))
        {
            let prop_hash = judgement_proposition_hash(layer, trace, stored)?;
            return Some(WitnessKey {
                category,
                iri: target_iri,
                prop_hash,
            });
        }
    }
    let target_resource = layer.resolve(&target_iri)?;
    let prop_hash = target_proposition_hash(layer, &target_iri, &target_resource)?;
    Some(WitnessKey {
        category,
        iri: target_iri,
        prop_hash,
    })
}

/// The proposition a `prov:judgement` establishes, hashed — or `None`, with a reason logged.
fn judgement_proposition_hash(layer: &Layer, trace: &Resource, stored: &Value) -> Option<[u8; 32]> {
    let trace_iri = trace.id().cloned()?;
    let j = match crate::program::eigentt_type_mirror::decode_judgement(stored, layer) {
        Ok(j) => j,
        Err(e) => {
            tracing::warn!(
                { field::OPERATION } = operation::WITNESS_DECODE,
                { field::ERROR_KIND } = "trace_judgement_decode_failed",
                { field::ERROR_MESSAGE } = %format!("{e:?}"),
                resource_iri = %trace_iri,
                "a VerificationTrace's judgement did not decode; no Verified witness admitted"
            );
            return None;
        }
    };
    if crate::program::eigentt_type_mirror::certificate_indices(&j.typ).is_some() {
        tracing::warn!(
            { field::OPERATION } = operation::WITNESS_DECODE,
            { field::ERROR_KIND } = "trace_judgement_is_a_certificate",
            resource_iri = %trace_iri,
            "a VerificationTrace's judgement holds a certificate judgement, not a proof of the \
             proposition; no Verified witness admitted"
        );
        return None;
    }
    hash_normal_proposition(layer, &trace_iri, &j.typ)
}

/// The proposition a trace's target canonically asserts, hashed.
///
/// Three slots can hold it, tried in order:
///
/// 1. `eigentt:proposition` — the general slot.
/// 2. `eigentt:proposition` — where a `justification:Conclusion` keeps the same thing under a different
///    name. **Required for correctness, not convenience**: the self-attesting path
///    [`emit_from_proof_judgement`] reads slot 2, so without this arm a `VerificationTrace`
///    targeting a sentence would fall through to slot 3 and key the witness against
///    `Asserts(sentence_iri)` — a DIFFERENT hash from the one the sentence itself emits, and the
///    one no certificate cites.
/// 3. the D39 §4.1 default `Asserts(target_iri)`.
fn target_proposition_hash(layer: &Layer, target_iri: &Iri, target: &Resource) -> Option<[u8; 32]> {
    if let Some(encoded) = Iri::parse(wk::PROPOSITION)
        .ok()
        .and_then(|i| target.get(&i))
    {
        return hash_stored_proposition(layer, target_iri, encoded);
    }
    // A conclusion carries its proposition inside its judgement rather than in
    // a slot, so it is projected out — and it MUST be, for the reason slot 2
    // exists at all: without it a trace targeting a conclusion falls through to
    // `Asserts(iri)`, a different hash from the one the conclusion itself
    // emits, and no certificate cites that.
    if target.is_a().iter().any(|c| c.as_str() == CONCLUSION_CLASS) {
        if let Some(stored) = Iri::parse(CONCLUSION_GROUNDS_JUDGEMENT)
            .ok()
            .and_then(|i| target.get(&i))
        {
            if let Ok(j) = crate::program::eigentt_type_mirror::decode_judgement(stored, layer) {
                if let Some(prop) = crate::program::eigentt_type_mirror::certificate_indices(&j.typ)
                {
                    return hash_normal_proposition(layer, target_iri, prop);
                }
            }
        }
    }
    default_asserts_proposition_hash(layer, target_iri)
}

/// Build the default proposition `Asserts(target_iri)` per D39 §4.1
/// and return its hash. Resolves `core:Asserts` from the layer chain,
/// constructs `Exp::InductiveType(asserts_decl, [Exp::LitString(target_iri)])`,
/// encodes via the D47 codec, and hashes.
///
/// **Both ends of the witness machinery use the same construction.**
/// When a future `justification:Grounds.declared(iri, Asserts(iri))` constructor
/// is type-checked, the consumer side (D49 §5 / `synthesize_chain_witness`)
/// receives the same `Exp` from the user's proof term, encodes it via
/// the same `encode_type` path, and arrives at the same hash. The
/// hash-matching is the soundness guarantee; the explicit shared
/// helper is the maintainability guarantee.
///
/// Returns `None` if `core:Asserts` isn't resolvable in the chain
/// (typically: pre-bootstrap construction, or a malformed chain).
/// Callers treat absence as "no witness emitted" — same outer behaviour
/// as the missing-`canonical_proposition` no-Asserts case.
pub fn default_asserts_proposition_hash(layer: &Layer, target_iri: &Iri) -> Option<[u8; 32]> {
    let asserts_iri = Iri::parse(wk::ASSERTS).ok()?;
    let asserts_resource = layer.resolve(&asserts_iri)?;
    // The declaration need only *exist* — D76 Phase B: the term names it rather
    // than carrying it, so the full decode this used to do was dropped into a slot
    // that no longer exists. The encoded form is unchanged (`ConstRef` + an `App`
    // spine either way), so the witness hash is too — `witness_hash_agreement` is
    // the gate on that.
    if !crate::program::ground::is_inductive_type(&asserts_resource) {
        return None;
    }
    let proposition = crate::nbe::term::Exp::const_applied(
        asserts_iri,
        Vec::new(),
        vec![crate::nbe::term::Exp::LitString(
            target_iri.as_str().to_string(),
        )],
    );
    crate::witness::hash_proposition_exp(&proposition, &CodecNames::from_layer(layer)).ok()
}

/// Public synthesis variant of [`default_asserts_proposition_hash`]
/// that returns the full `Exp` rather than the hash. Used by the
/// `synthesize_chain_witness` consumer site when the agent's
/// `justification:Grounds.declared` constructor doesn't carry an explicit
/// proposition (i.e. the consumer wants the default to compare
/// against). Same `Asserts(iri)` shape; same Exp; same hash.
pub fn default_asserts_proposition(
    layer: &Layer,
    target_iri: &Iri,
) -> Option<crate::nbe::term::Exp> {
    let asserts_iri = Iri::parse(wk::ASSERTS).ok()?;
    let asserts_resource = layer.resolve(&asserts_iri)?;
    if !crate::program::ground::is_inductive_type(&asserts_resource) {
        return None;
    }
    Some(crate::nbe::term::Exp::const_applied(
        asserts_iri,
        Vec::new(),
        vec![crate::nbe::term::Exp::LitString(
            target_iri.as_str().to_string(),
        )],
    ))
}

/// Read the `prov:resource` property from a Trace resource and
/// parse it as an `Iri`. Returns `None` if the property is missing or
/// malformed.
fn resolve_target_iri(trace: &Resource) -> Option<Iri> {
    let resource_iri = Iri::parse(wk::REFLECTION_RESOURCE).ok()?;
    let value = trace.get(&resource_iri)?;
    match value {
        Value::String(s) => Iri::parse(s).ok(),
        _ => None,
    }
}

/// Walk the parent chain top-down, returning true on the first Layer
/// that admits `key`. Implements the §5 synthesis
/// algorithm's lookup step.
///
/// **No coercion between categories.** A `check_layer_with_coercion` helper sat
/// here and let a `Derived`-category lookup succeed on a `Verified` entry at the
/// same `(iri, prop_hash)`, on the authority of the reflection ontology's
/// `VerifiedResource subclass_of DerivedResource`. It was the second laundering
/// path: P3 narrowed what MINTS a Verified witness, and this is what SPENT one —
/// a `derived(…)` citation satisfied by a proof-checked conclusion, so the
/// distinction between "a program produced this" and "the kernel verified this"
/// collapsed at the lookup. It also implemented a lattice over the categories
/// that the design rejects, and it did so as a match arm rather than by reading
/// `subclass_of`, so the ontology could not have disagreed with it. Gone with
/// the `Derived` category itself.
pub fn lookup_chain_witness(layer: &Layer, key: &WitnessKey) -> bool {
    if layer_admits_witness(layer, key) {
        return true;
    }
    // Layers walked PAST on the way down, nearest first. A hit below them only counts
    // if none of them rebinds a name the proposition depends on — see
    // [`rebinding_invalidates_credit`].
    let mut walked_past: Vec<Arc<Layer>> = Vec::new();
    let mut cursor = layer.parent().cloned();
    while let Some(parent) = cursor {
        if layer_admits_witness(&parent, key) {
            return !rebinding_invalidates_credit(layer, &walked_past, &parent, key);
        }
        cursor = parent.parent().cloned();
        walked_past.push(parent);
    }
    false
}

/// The declarations a target's proposition names, resolved at the layer that admitted
/// the witness.
///
/// This is the dependency set `rebinding_invalidates_credit` turns on. It reuses
/// [`crate::layer::term_mentions::json_mentions_of_value`], the same declaration-driven
/// walk the `core:mentions` indexer uses, so "what this proposition depends on" has one
/// answer rather than two.
fn proposition_dependencies(admitting: &Layer, key: &WitnessKey) -> BTreeSet<Iri> {
    let mut term_mentions = BTreeSet::new();

    if let Some(target) = admitting.resolve(&key.iri) {
        // Every slot `target_proposition_hash` and `emit_from_proof_judgement` read.
        // `proof_judgement` is the one that establishes `Verified` from a conclusion.
        for slot in [
            wk::PROPOSITION,
            CONCLUSION_GROUNDS_JUDGEMENT,
            PROOF_JUDGEMENT,
        ] {
            if let Some(encoded) = Iri::parse(slot).ok().and_then(|i| target.get(&i)) {
                crate::layer::term_mentions::json_mentions_of_value(
                    encoded,
                    admitting,
                    &mut term_mentions,
                );
            }
        }
    }

    // A `Verified` witness can be keyed off the `prov:judgement` carried by the TRACE
    // rather than by anything on the target (D87 §5) — `emit_from_trace` hashes that
    // judgement's type and never reads the target on that branch. Reading only the
    // target left the grade `justification:Grounds.verified` consumes uncovered, which is
    // the one this check matters most for. Mirrors the admission scan; the closure
    // returns false throughout so every targeting trace is visited.
    if let Ok(judgement_prop) = Iri::parse(wk::PROV_JUDGEMENT) {
        any_trace_targeting(admitting, &key.iri, |trace| {
            if let Some(encoded) = trace.get(&judgement_prop) {
                crate::layer::term_mentions::json_mentions_of_value(
                    encoded,
                    admitting,
                    &mut term_mentions,
                );
            }
            false
        });
    }

    // Transitively close `term_mentions` over:
    //   1. `wk::INDUCTIVE` term-valued properties on `Definition` / `InductiveType` / `Axiom`
    //      declarations (so a definition unfolding to a cohort resource or helper is tracked);
    //   2. `core:sub_class_of`, `core:requires`, and `core:recommends` on `core:Class` resources;
    //   3. `core:resource`, `core:resource_array`, and `core:iri` properties on term-mentioned
    //      individual resources (so rows reached via `eigentt:field(cohort, wrn:cohort_rows)` are
    //      dependencies of any theorem folding over `cohort`).
    let mut out = term_mentions.clone();
    let mut queue: Vec<Iri> = term_mentions.into_iter().collect();
    while let Some(dep_iri) = queue.pop() {
        let Some(res) = admitting.resolve(&dep_iri) else {
            continue;
        };
        let is_class = res.is_a().iter().any(|c| c.as_str() == wk::CLASS);
        let is_type_or_decl = res.is_a().iter().any(|c| {
            matches!(
                c.as_str(),
                wk::CLASS
                    | wk::PROPERTY
                    | wk::DATA_TYPE
                    | "urn:eigenius:eigentt:InductiveType"
                    | "urn:eigenius:eigentt:Axiom"
                    | "urn:eigenius:eigentt:Definition"
            )
        });
        let mut discovered = BTreeSet::new();
        for (prop_iri, val) in res.properties() {
            if prop_iri.as_str() == wk::IS_A {
                continue;
            }
            let dt = admitting
                .resolve(prop_iri)
                .and_then(|p| {
                    Iri::parse(wk::DATA_TYPE_PROP)
                        .ok()
                        .and_then(|k| p.get(&k).cloned())
                })
                .and_then(|v| v.as_str().map(str::to_string));
            match dt.as_deref() {
                Some(wk::INDUCTIVE) if is_type_or_decl => {
                    crate::layer::term_mentions::json_mentions_of_value(
                        val,
                        admitting,
                        &mut discovered,
                    );
                }
                Some(wk::RESOURCE) | Some(wk::RESOURCE_ARRAY) | Some(wk::IRI_TYPE) => {
                    let follow = if is_class {
                        matches!(
                            prop_iri.as_str(),
                            wk::PARENT_CLASSES | wk::REQUIRES | wk::RECOMMENDS
                        )
                    } else {
                        !is_type_or_decl
                    };
                    if follow {
                        collect_reference_iris(val, &mut discovered);
                    }
                }
                _ => {}
            }
        }
        for next in discovered {
            if out.insert(next.clone()) {
                queue.push(next);
            }
        }
    }

    // The TARGET ITSELF, always. Added after the instance-reference walk so provenance pointers on
    // `key.iri` (like `prov:was_attributed_to`) are not treated as term-evaluated data rows unless
    // `key.iri` itself was mentioned inside the proposition or proof term.
    out.insert(key.iri.clone());
    out
}

fn collect_reference_iris(v: &crate::ontology::resource::Value, out: &mut BTreeSet<Iri>) {
    use crate::ontology::resource::Value;
    match v {
        Value::String(s) => {
            if let Ok(iri) = Iri::parse(s) {
                out.insert(iri);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_reference_iris(item, out);
            }
        }
        Value::Embedded(r) => {
            if let Some(id) = r.id() {
                out.insert(id.clone());
            }
            for (_, inner) in r.properties() {
                collect_reference_iris(inner, out);
            }
        }
        _ => {}
    }
}

/// Does a rebinding between the query point and the admitting layer invalidate the
/// credit?
///
/// **The soundness argument this repairs.** This module used to say first-hit-wins is
/// sound "because Layer immutability means a once-admitted witness stays admitted in all
/// descendants". Immutability makes the RECORD stable. It does not make the MEANING of
/// what was recorded stable, because a descendant can rebind a name the proposition
/// mentions. Proposition identity has no environment in it: a class reference encodes as
/// a bare `ConstRef(iri)` and classes do not unfold during decode, so the hash cannot
/// tell "C as defined here" from "C as defined there".
///
/// Direction is what made it unsound rather than merely stale. WIDENING a class the
/// proposition quantifies over makes `Π(x : C). P` a strictly stronger claim than the one
/// that earned the credit. Narrowing shrinks the domain and leaves stale credit sound by
/// accident, which is why the test that witnesses this widens.
///
/// **Why a dependency test rather than a structural hash.** Hashing propositions over
/// class structure over-invalidates: any field added to `C` moves the hash, including
/// fields the proposition never mentions, which destroys identity stability under
/// irrelevant vocabulary edits. This asks the finer question the issue asks for — did a
/// layer we walked past rebind something this proposition actually names?
///
/// **Coarser than D80 W1 specifies, and deliberately so for now.** That design refuses a
/// hit only where the binding is WIDER, by `conjunction_entails`; narrowing is sound to
/// keep. This tests only whether a dependency was rebound at all, so a narrowing
/// redefinition drops the credit too.
///
/// Re-earning is not a recheck. `synthesize_chain_witness` is a lookup over traces
/// already committed, so a dropped credit is regained by committing a NEW trace at or
/// above the rebinding layer — an authoring action. A `justification:Grounds` citation
/// that type-checked before the rebinding stops type-checking after it. That is the
/// intended direction: granting a stale witness is the soundness bug, refusing a
/// still-good one is a commit the author has to make.
fn rebinding_invalidates_credit(
    query: &Layer,
    walked_past: &[Arc<Layer>],
    admitting: &Layer,
    key: &WitnessKey,
) -> bool {
    let deps = proposition_dependencies(admitting, key);
    // A TOMBSTONE is a rebinding, and the most complete one: the name resolves to
    // nothing above it. `defined_iris` and `tombstoned_iris` are disjoint, so a layer
    // that deletes a dependency is invisible to the first set alone — and deleting the
    // class a proposition quantifies over is the one case that must not keep credit.
    let rebinds = |l: &Layer| {
        deps.iter()
            .any(|d| l.defined_iris().contains(d) || l.tombstoned_iris().contains(d))
    };
    if rebinds(query) || walked_past.iter().any(|l| rebinds(l)) {
        tracing::debug!(
            { field::OPERATION } = operation::WITNESS_DECODE,
            resource_iri = %key.iri,
            "a layer between the query point and the admitting layer rebinds a declaration \
             this proposition depends on; the credit does not carry"
        );
        return true;
    }
    false
}

/// **D49 §5 synthesis algorithm — Phase 6 foundation.** Look up a
/// `ChainWitness` inhabitant for `(category, iri, proposition)` and, on
/// hit, return a `Val::ChainWitness(key)` value the kernel's NbE checker
/// can use as the synthesised witness argument to a `justification:Grounds.*`
/// constructor. On miss, surface the precise diagnostic D49 §5
/// specifies — naming the missing predicate family, the IRI, and what
/// the chain needs to admit for this `justification:Grounds.*` constructor to
/// become well-typed.
///
/// This function is the kernel-side surface the D39 Reasoning
/// institution's `justification:Grounds` constructor type-checker calls into. The
/// integration site — where `check_infer` in `nbe/check.rs` recognises a
/// `justification:Grounds.declared` / `.observed` / `.derived` / `.verified`
/// constructor and dispatches here — lands during D39 implementation
/// (per D51 gap 3); this function is the stable contract that integration
/// can call against starting today.
///
/// `proposition` is the EigenTT `Exp` extracted from the constructor's
/// `P` argument at the call site. The key's `prop_hash` is computed via
/// D47 encoding + SHA-256 to match what the emit side of
/// [`layer_admits_witness`] produces.
///
/// Crate-internal `crate::witness::Val::ChainWitness` is returned wrapped
/// in `Ok`; callers can pass it directly to where the constructor
/// expects a `ChainWitness.IsXxAs iri P` inhabitant.
pub fn synthesize_chain_witness(
    layer: &Layer,
    category: WitnessCategory,
    iri: &Iri,
    proposition: &crate::nbe::term::Exp,
) -> Result<crate::nbe::val::Val, String> {
    let codec = CodecNames::from_layer(layer).with_typing_layer(Arc::new(layer.clone()));
    let key = WitnessKey::from_exp(category, iri.clone(), proposition, &codec).map_err(|e| {
        format!(
            "synthesize_chain_witness: failed to encode proposition for {} witness on {}: {e}",
            category.label(),
            iri,
        )
    })?;
    if lookup_chain_witness(layer, &key) {
        Ok(crate::nbe::val::Val::ChainWitness(key))
    } else {
        // P7 names this "the system's most-used error message", and what makes it usable is that
        // it says what to COMMIT, not merely that a lookup missed. The remedy differs by family
        // and used to be stated as one: every miss recommended a matching
        // `eigentt:proposition`, which is the fix for two of the three and no help
        // at all for the third — nobody reaches `Verified` by editing a property.
        let (ctor, remedy) = match category {
            WitnessCategory::Declared => (
                "declared",
                format!(
                    "commit a prov:DeclarationTrace whose prov:resource is {iri}, and give {iri}                      a eigentt:proposition matching the proposition above"
                ),
            ),
            WitnessCategory::Observed => (
                "observed",
                format!(
                    "commit a prov:ObservationTrace whose prov:resource is {iri}, and give {iri} a                      eigentt:proposition matching the proposition above"
                ),
            ),
            // No property an author can write reaches this one, which is the point of the grade.
            WitnessCategory::Verified => (
                "verified",
                format!(
                    "have a checker verify a proof of the proposition about {iri}: the witness is                      keyed off the prov:judgement on a prov:VerificationTrace, which the                      institution that ran the check emits. It cannot be reached by editing a                      property — a hand-authored holds(logic_lean4, ...) is refused at commit"
                ),
            ),
        };
        Err(format!(
            "no admitted {} witness for IRI {} with the supplied proposition, so the              justification:Grounds.{} constructor citing it is not well-typed. To admit it:              {}. Where the resource carries no canonical_proposition the default proposition is              Asserts({}), so a certificate must cite that instead.",
            category.label(),
            iri,
            ctor,
            remedy,
            iri,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::{storage::LayerStorage, LayerBuilder};
    use crate::nbe::term::Exp;
    use crate::ontology::resource::Resource;
    use crate::ontology::{Iri, Value};
    use crate::program::eigentt_type_mirror::encode_type;
    use std::sync::Arc;

    fn iri(s: &str) -> Iri {
        Iri::parse(s).unwrap()
    }

    fn target_resource_with_canonical_prop(target_iri: &str, prop: &Exp) -> Resource {
        let mut r = Resource::new(iri(target_iri));
        r.set(
            iri(wk::IS_A),
            Value::Array(vec![Value::String(wk::CLASS.to_string())]),
        );
        let encoded = encode_type(prop, crate::testing::codec_names()).unwrap();
        r.set(iri(wk::PROPOSITION), encoded);
        r
    }

    /// A committed `justification:Conclusion` carrying a PROOF — the only shape
    /// admitted as a `Verified` witness on its own IRI (D54 lemma citation).
    ///
    /// It used to carry only the certificate judgement, and that was enough.
    /// It is not any more, and the change is the point of P3: a certificate
    /// records grounds, a proof establishes the proposition, and only the
    /// second admits `Verified`. A fixture still built the old way would test
    /// a shape the emitter no longer honours.
    fn reasoning_sentence(sentence_iri: &str, prop: &Exp) -> Resource {
        let mut r = Resource::new(iri(sentence_iri));
        r.set(
            iri(wk::IS_A),
            Value::Array(vec![Value::String(CONCLUSION_CLASS.to_string())]),
        );
        // `holds(kernel, t, P)` — the proof's TYPE is the proposition itself,
        // with no certificate to unwrap. That is what makes it factive.
        let p = encode_type(prop, crate::testing::codec_names()).unwrap();
        let t = crate::program::eigentt_type_mirror::encode_type(
            &Exp::LitString("urn:eigenius:test:proof-term".into()),
            crate::testing::codec_names(),
        )
        .unwrap();
        let proof = crate::program::eigentt_type_mirror::encode_judgement(
            "urn:eigenius:eigentt:logic_kernel",
            &t,
            &p,
            crate::testing::codec_names(),
        )
        .unwrap();
        r.set(iri(PROOF_JUDGEMENT), proof);
        r
    }

    fn declaration_trace(target_iri: &str, trace_iri: &str) -> Resource {
        let mut r = Resource::new(iri(trace_iri));
        r.set(
            iri(wk::IS_A),
            Value::Array(vec![Value::String(wk::DECLARATION_TRACE.to_string())]),
        );
        r.set(iri(wk::REFLECTION_RESOURCE), Value::iri(&iri(target_iri)));
        r
    }

    #[test]
    fn emit_from_trace_emits_declared_for_declaration_trace() {
        let mut b = LayerBuilder::new(
            "test",
            Some(std::sync::Arc::clone(crate::testing::term_chain())),
        );
        let target = "urn:eigenius:example:thing";
        let prop = Exp::sort(0);
        b.add_resource(target_resource_with_canonical_prop(target, &prop))
            .unwrap();
        b.add_resource(declaration_trace(
            target,
            "urn:eigenius:example:thing-decl-trace",
        ))
        .unwrap();
        let layer = b.build(LayerStorage::in_memory());
        let expected = WitnessKey::from_exp(
            WitnessCategory::Declared,
            iri(target),
            &prop,
            crate::testing::codec_names(),
        )
        .unwrap();
        assert!(
            layer_admits_witness(&layer, &expected),
            "expected IsDeclaredAs witness for target"
        );
    }

    #[test]
    fn emit_from_trace_no_emission_when_canonical_prop_missing() {
        // Phase-4 behaviour: no Asserts(iri) default yet (deferred to
        // Phase 5). When the target lacks `canonical_proposition`, the
        // witness emitter skips emission.
        let mut b = LayerBuilder::new(
            "test",
            Some(std::sync::Arc::clone(crate::testing::term_chain())),
        );
        let target = "urn:eigenius:example:bare";
        let mut bare = Resource::new(iri(target));
        bare.set(
            iri(wk::IS_A),
            Value::Array(vec![Value::String(wk::CLASS.to_string())]),
        );
        b.add_resource(bare).unwrap();
        b.add_resource(declaration_trace(
            target,
            "urn:eigenius:example:bare-decl-trace",
        ))
        .unwrap();
        let layer = b.build(LayerStorage::in_memory());
        // No `core:Asserts` in this chain, so the default proposition cannot be built and no
        // witness is admitted at any proposition. Probe the two hashes a caller could plausibly
        // present: the sort the target would carry, and `Asserts`'s own absence.
        let probe = WitnessKey::from_exp(
            WitnessCategory::Declared,
            iri(target),
            &Exp::sort(0),
            crate::testing::codec_names(),
        )
        .unwrap();
        assert!(
            !layer_admits_witness(&layer, &probe),
            "nothing is admitted when canonical_proposition is absent and Asserts is unavailable"
        );
    }

    #[test]
    fn lookup_chain_witness_walks_parent_chain() {
        // Layer A defines the trace + target with canonical_prop.
        // Layer B (child of A) defines nothing. Lookup against B for
        // the witness key admitted by A succeeds (parent-chain walk).
        let mut a = LayerBuilder::new(
            "parent",
            Some(std::sync::Arc::clone(crate::testing::term_chain())),
        );
        let target = "urn:eigenius:example:thing";
        let prop = Exp::sort(0);
        a.add_resource(target_resource_with_canonical_prop(target, &prop))
            .unwrap();
        a.add_resource(declaration_trace(
            target,
            "urn:eigenius:example:thing-decl-trace",
        ))
        .unwrap();
        let layer_a = Arc::new(a.build(LayerStorage::in_memory()));

        let b = LayerBuilder::new("child", Some(layer_a.clone()));
        let layer_b = b.build(LayerStorage::in_memory());

        let key = WitnessKey::from_exp(
            WitnessCategory::Declared,
            iri(target),
            &prop,
            crate::testing::codec_names(),
        )
        .unwrap();
        assert!(
            lookup_chain_witness(&layer_b, &key),
            "lookup must walk parent chain and find the witness in layer A"
        );

        // Lookup of a witness that doesn't exist anywhere correctly misses.
        let other_prop = Exp::sort(1);
        let other_key = WitnessKey::from_exp(
            WitnessCategory::Declared,
            iri(target),
            &other_prop,
            crate::testing::codec_names(),
        )
        .unwrap();
        assert!(
            !lookup_chain_witness(&layer_b, &other_key),
            "lookup must miss when the (iri, prop) pair was never admitted"
        );
    }

    // --- D39 Phase 2 — Asserts(iri) default when canonical_proposition is absent ---

    use crate::nbe::term::Patt;

    /// The chain these fixtures decode against.
    ///
    /// It built its own `core` layer from `core-ontology.json` until D85 §5 step 4, which is
    /// what `crate::testing::term_chain()` already is — and a hand-built copy can no longer
    /// sit anywhere useful: a layer minting `core:` names must be a root, and a root does not
    /// carry `eigentt:Term`, so nothing on it can decode a term.
    fn layer_with_core_ontology() -> Arc<crate::layer::Layer> {
        Arc::clone(crate::testing::term_chain())
    }

    #[test]
    fn default_asserts_proposition_hash_resolves_when_core_loaded() {
        let core_layer = layer_with_core_ontology();
        let target = iri("urn:eigenius:example:thing");
        let hash = default_asserts_proposition_hash(&core_layer, &target)
            .expect("Asserts default must resolve once core ontology is loaded");
        // Two calls with the same target produce the same hash.
        let hash2 = default_asserts_proposition_hash(&core_layer, &target).unwrap();
        assert_eq!(hash, hash2, "hash must be deterministic");
        // Different target → different hash.
        let other_target = iri("urn:eigenius:example:thing-2");
        let other_hash = default_asserts_proposition_hash(&core_layer, &other_target).unwrap();
        assert_ne!(hash, other_hash, "different iris hash to different keys");
    }

    #[test]
    fn emit_from_trace_emits_asserts_default_when_canonical_prop_missing() {
        // With core ontology loaded, a DeclarationTrace pointing at a
        // target that lacks canonical_proposition still emits a witness
        // — the witness key uses Asserts(target_iri) as the proposition.
        let core_layer = layer_with_core_ontology();
        let target = "urn:eigenius:example:bare";

        // Build a user layer with the target (no canonical_proposition)
        // and a DeclarationTrace for it.
        let mut user = LayerBuilder::new("user", Some(core_layer.clone()));
        let mut bare = Resource::new(iri(target));
        bare.set(
            iri(wk::IS_A),
            Value::Array(vec![Value::String(wk::CLASS.to_string())]),
        );
        user.add_resource(bare).unwrap();
        user.add_resource(declaration_trace(
            target,
            "urn:eigenius:example:bare-decl-trace",
        ))
        .unwrap();
        let user_layer = user.build(LayerStorage::in_memory());

        // Witness should now exist with the Asserts(target) default proposition.
        let expected_hash = default_asserts_proposition_hash(&core_layer, &iri(target))
            .expect("Asserts default must resolve");
        let expected = WitnessKey {
            category: WitnessCategory::Declared,
            iri: iri(target),
            prop_hash: expected_hash,
        };
        assert!(
            layer_admits_witness(&user_layer, &expected),
            "default Asserts witness must be admitted when canonical_proposition is absent"
        );
    }

    #[test]
    fn explicit_canonical_proposition_overrides_asserts_default() {
        // When canonical_proposition IS present, the witness emitter
        // uses it instead of the Asserts default. The resulting hash
        // differs from what the default would produce.
        let core_layer = layer_with_core_ontology();
        let target = "urn:eigenius:example:explicit";
        let explicit_prop = Exp::sort(0); // Prop sort

        let mut user = LayerBuilder::new("user", Some(core_layer.clone()));
        user.add_resource(target_resource_with_canonical_prop(target, &explicit_prop))
            .unwrap();
        user.add_resource(declaration_trace(
            target,
            "urn:eigenius:example:explicit-decl-trace",
        ))
        .unwrap();
        let user_layer = user.build(LayerStorage::in_memory());

        let explicit_key = WitnessKey::from_exp(
            WitnessCategory::Declared,
            iri(target),
            &explicit_prop,
            crate::testing::codec_names(),
        )
        .unwrap();
        assert!(
            layer_admits_witness(&user_layer, &explicit_key),
            "explicit canonical_proposition witness must be admitted"
        );
        // The Asserts default key must NOT be in the index — the
        // emitter picked the explicit proposition.
        let default_hash = default_asserts_proposition_hash(&core_layer, &iri(target)).unwrap();
        let default_key = WitnessKey {
            category: WitnessCategory::Declared,
            iri: iri(target),
            prop_hash: default_hash,
        };
        assert_ne!(
            explicit_key, default_key,
            "explicit Prop must hash differently from default Asserts(iri)"
        );
        assert!(
            !layer_admits_witness(&user_layer, &default_key),
            "default Asserts witness must NOT be admitted when explicit canonical_proposition is set"
        );
    }

    /// The skip must be a pure optimisation: a layer stamped `has_witness_candidates = false`
    /// answers `false` without probing, and a layer that really holds a witness must never be
    /// stamped that way. `is_witness_candidate` is what `store_layer` folds over the layer's
    /// resources, so pin it against every class the emitters can fire on.
    #[test]
    fn witness_candidate_predicate_covers_every_emitting_class() {
        let prop = Exp::sort(0);
        assert!(
            is_witness_candidate(&declaration_trace(
                "urn:eigenius:example:t",
                "urn:eigenius:example:tr"
            )),
            "DeclarationTrace must be a candidate"
        );
        assert!(
            is_witness_candidate(&reasoning_sentence("urn:eigenius:example:s", &prop)),
            "justification:Conclusion must be a candidate (D54)"
        );
        // A target resource carrying a canonical_proposition is NOT itself a candidate — the
        // trace pointing at it is. Getting this backwards would stamp claim-only layers as
        // witness-bearing and cost the skip, not correctness.
        assert!(
            !is_witness_candidate(&target_resource_with_canonical_prop(
                "urn:eigenius:example:tgt",
                &prop
            )),
            "a bare DeclaredResource is not a witness candidate"
        );
    }

    /// A layer stamped witness-free is skipped even when it does define a matching trace. This is
    /// the failure mode of the hint being wrong, pinned so the stamping side stays honest.
    /// **P3's gate.** Written failing, then closed.
    ///
    /// A conclusion grounded only by a DECLARATION must not be admitted as a
    /// `Verified` witness. It used to be: the emitter read the certificate
    /// judgement, took the proposition out of `Certificate(j, P)`, and minted
    /// `WitnessCategory::Verified` without ever looking at `j` — the binding
    /// was literally `let (_j, prop) = …`.
    ///
    /// Why that is a soundness defect rather than a cosmetic one: the witness
    /// it mints is what a LATER conclusion's `Certificate.verified(iri, P)`
    /// consumes. So a claim resting on nothing but "an agent asserted it"
    /// launders into `Verified` one citation downstream, and
    /// `is_fully_verified` on the citing term answers true. That is the
    /// substitution of grounds for a proof that the two-layer separation
    /// exists to make inexpressible.
    ///
    /// `Judgement(kernel, c, Certificate(j, P))` says *a checker verified the
    /// certificate c*. It does NOT say `P`. Only `Judgement(L, t, P)` — a
    /// proof term checked against the proposition itself, which is what
    /// `justification:proof_judgement` carries — establishes `Verified`.
    ///
    /// Closed by keying the `Verified` witness off `justification:proof_judgement` —
    /// a proof of the proposition — rather than off the certificate judgement.
    #[test]
    fn a_declared_grounded_conclusion_is_not_admitted_as_verified() {
        use crate::program::eigentt_type_mirror::{
            certificate_type, encode_judgement, encode_type,
        };

        let head = std::sync::Arc::clone(crate::testing::bootstrap_context().head());
        let conclusion_iri = "urn:eigenius:test:p3:concl";
        let prop = Exp::sort(0);

        // The justification term is a bare DECLARATION — an agent asserted the
        // premise. Nothing here is proved.
        let j = encode_type(
            &Exp::InductiveCtor(
                iri("urn:eigenius:justification:Grounds"),
                "declared".into(),
                vec![
                    Exp::LitString("urn:eigenius:test:p3:premise".into()),
                    prop.clone(),
                ],
            ),
            crate::testing::codec_names(),
        )
        .unwrap();
        let p = encode_type(&prop, crate::testing::codec_names()).unwrap();
        let typ = certificate_type(&p, crate::testing::codec_names()).unwrap();
        let judgement = encode_judgement(
            "urn:eigenius:eigentt:logic_kernel",
            &j,
            &typ,
            crate::testing::codec_names(),
        )
        .unwrap();

        let mut r = Resource::new(iri(conclusion_iri));
        r.set(
            iri(wk::IS_A),
            Value::Array(vec![Value::String(CONCLUSION_CLASS.to_string())]),
        );
        r.set(iri(CONCLUSION_GROUNDS_JUDGEMENT), judgement);

        let mut b = LayerBuilder::new("p3_gate", Some(head));
        b.add_resource(r).unwrap();
        let layer = b.build(LayerStorage::in_memory());

        let verified = WitnessKey::from_exp(
            WitnessCategory::Verified,
            iri(conclusion_iri),
            &prop,
            crate::testing::codec_names(),
        )
        .unwrap();
        assert!(
            !lookup_chain_witness(&layer, &verified),
            "a conclusion whose only ground is Declared must NOT be admitted as Verified — \
             the witness it mints is what a later `Certificate.verified(iri, P)` consumes, so \
             admitting it launders a declaration into a proof one citation downstream"
        );
    }

    #[test]
    fn skip_hint_short_circuits_the_lookup() {
        let target = "urn:eigenius:example:thing";
        let prop = Exp::sort(0);
        let mut b = LayerBuilder::new(
            "test",
            Some(std::sync::Arc::clone(crate::testing::term_chain())),
        );
        b.add_resource(target_resource_with_canonical_prop(target, &prop))
            .unwrap();
        b.add_resource(declaration_trace(
            target,
            "urn:eigenius:example:thing-decl-trace",
        ))
        .unwrap();
        let layer = b.build(LayerStorage::in_memory());
        let key = WitnessKey::from_exp(
            WitnessCategory::Declared,
            iri(target),
            &prop,
            crate::testing::codec_names(),
        )
        .unwrap();

        // Freshly built layers are conservatively `true`, so the witness is found.
        assert!(layer.has_witness_candidates());
        assert!(layer_admits_witness(&layer, &key));
    }

    // --- D66 slice 1 prerequisite: do the emit and check sides land on the same hash? ---

    /// Slice 1 moves the emit side from hashing the *stored* JSON to decoding it first. The
    /// property that has to hold is **not** "decode then encode reproduces the stored bytes" — that
    /// is neither necessary nor sufficient. What matters is that the two ends of the witness key
    /// compute the same hash:
    ///
    /// - **check side** — `decode → eval → readback → encode → hash` (`check_hooks.rs:76` receives
    ///   an already-evaluated `Val` and reads it back).
    /// - **emit side, after slice 1** — `decode → encode → hash`.
    ///
    /// They differ by `eval` + `readback`. Readback freshens binder names, which α-canonicalisation
    /// absorbs (D4). `eval` performs β/δ/ι — and on stored propositions there is nothing for it to
    /// do: parses are β-normal (measured: 0 `Lam`, 0 `App(Lam, _)` across the demo's 76 nodes) and
    /// no chain carries definitions until slice 2, after which decode unfolds them anyway.
    ///
    /// That reasoning is exactly what D66 says to verify rather than assume, so this asserts the
    /// agreement directly instead of arguing for it.
    /// The projection out of a judgement must hash IDENTICALLY to the same
    /// proposition stored flat.
    ///
    /// This is the one failure the collapse can produce silently. A citing
    /// certificate's `verified(iri, P)` supplies `P` directly, while the emit
    /// side now recovers `P` by walking `holds(kernel, c, Certificate(j, P))`.
    /// If those two ever disagree — a stray annotation, a different binder
    /// name, an encoding that does not round-trip — nothing errors: the
    /// witness-index lookup simply misses, no `IsVerifiedAs` is admitted, and
    /// a conclusion that should Hold reports an unsatisfied citation with no
    /// indication that the proposition was the problem.
    ///
    /// Asserting hash equality is what turns that into a test failure.
    #[test]
    fn a_projected_proposition_hashes_as_the_same_proposition_stored_flat() {
        use crate::program::eigentt_type_mirror::{
            certificate_indices, certificate_type, decode_judgement, encode_judgement, encode_type,
        };

        let head = std::sync::Arc::clone(crate::testing::bootstrap_context().head());
        let layer = LayerBuilder::new("projection", Some(head)).build(LayerStorage::in_memory());

        // Shapes with structure worth losing: binders, arrows, a literal.
        let cases: Vec<(&str, Exp)> = vec![
            ("bare sort", Exp::sort(0)),
            (
                "arrow",
                Exp::Arrow(Box::new(Exp::sort(0)), Box::new(Exp::sort(0))),
            ),
            (
                "pi with a named binder",
                Exp::Pi(
                    Patt::Var("x".into()),
                    Box::new(Exp::sort(1)),
                    Box::new(Exp::sort(0)),
                ),
            ),
        ];

        for (label, prop) in cases {
            // The check side: the proposition as a certificate would supply it.
            let flat = hash_proposition_exp(&prop, crate::testing::codec_names())
                .expect("flat proposition hashes");

            // The emit side: the same proposition, reached through a judgement.
            let p = encode_type(&prop, crate::testing::codec_names()).unwrap();
            let j = encode_type(
                &Exp::InductiveCtor(
                    iri("urn:eigenius:justification:Grounds"),
                    "declared".into(),
                    vec![
                        Exp::LitString("urn:eigenius:test:premise".into()),
                        prop.clone(),
                    ],
                ),
                crate::testing::codec_names(),
            )
            .unwrap();
            let typ = certificate_type(&p, crate::testing::codec_names())
                .expect("certificate type encodes");
            let stored = encode_judgement(
                "urn:eigenius:eigentt:logic_kernel",
                &j,
                &typ,
                crate::testing::codec_names(),
            )
            .expect("judgement encodes");

            let judgement = decode_judgement(&stored, &layer)
                .unwrap_or_else(|e| panic!("{label}: judgement must decode: {e}"));
            let projected = certificate_indices(&judgement.typ)
                .unwrap_or_else(|| panic!("{label}: judgement type must be a Certificate"));
            let via_judgement = hash_proposition_exp(projected, crate::testing::codec_names())
                .expect("projected proposition hashes");

            assert_eq!(
                flat, via_judgement,
                "{label}: a proposition projected out of a judgement must hash as the same \
                 proposition stored flat, or the emit and check sides drift and the witness \
                 silently fails to be admitted"
            );
        }
    }

    #[test]
    fn emit_and_check_sides_agree_on_the_hash() {
        use crate::nbe::env::Rho;
        use crate::nbe::eval::eval;
        use crate::nbe::readback::readback_val;
        use crate::program::eigentt_type_mirror::decode_type;

        let layer = layer_with_core_ontology();
        let s = || Exp::sort(0);
        let cls = |i: &str| Exp::EigonClass(iri(i));

        let cases: Vec<(&str, Exp)> = vec![
            ("bare sort", s()),
            ("Set", Exp::sort(1)),
            (
                "arrow — the negation shape",
                Exp::Arrow(Box::new(s()), Box::new(s())),
            ),
            (
                "pi with a named binder",
                Exp::Pi(Patt::Var("x".into()), Box::new(Exp::sort(1)), Box::new(s())),
            ),
            (
                "sigma — the `exists` binder",
                Exp::Sig(
                    Patt::Var("x0".into()),
                    Box::new(Exp::sort(1)),
                    Box::new(s()),
                ),
            ),
            // NB the definite description `Fst(the(Σx. …))` is deliberately absent: `the` is an
            // `ontology:` axiom, so the shape is not constructible against a core-only layer, and
            // `Fst` of a bare `Sig` is ill-typed (a projection of a *type*, not of a pair). That
            // shape is covered where parse-shaped propositions already exist —
            // the reasoning crate's `justification_routes.rs` (deleted at P7).
            ("class reference", cls(crate::ontology::well_known::CLASS)),
        ];

        let mut broken = Vec::new();
        for (label, exp) in &cases {
            let Ok(stored) = encode_type(exp, crate::testing::codec_names()) else {
                broken.push(format!("{label}: does not encode"));
                continue;
            };
            let decoded = match decode_type(&stored, &layer) {
                Ok(d) => d,
                Err(e) => {
                    broken.push(format!("{label}: does not decode: {e:?}"));
                    continue;
                }
            };
            // Emit side, after slice 1.
            let emit =
                crate::witness::hash_proposition_exp(&decoded, crate::testing::codec_names());
            // Check side, as it already behaves.
            let check = eval(&decoded, &Rho::Nil)
                .map_err(|e| format!("{e:?}"))
                .and_then(|v| {
                    crate::witness::hash_proposition_exp(
                        &readback_val(0, &v),
                        crate::testing::codec_names(),
                    )
                    .map_err(|e| format!("{e:?}"))
                });
            match (emit, check) {
                (Ok(a), Ok(b)) if a == b => {}
                (Ok(a), Ok(b)) => broken.push(format!(
                    "{label}: emit {} != check {}",
                    hex::encode(&a[..8]),
                    hex::encode(&b[..8])
                )),
                (Err(e), _) => broken.push(format!("{label}: emit side failed: {e:?}")),
                (_, Err(e)) => broken.push(format!("{label}: check side failed: {e}")),
            }
        }
        assert!(
            broken.is_empty(),
            "the two ends of the witness key disagree:\n  {}",
            broken.join("\n  ")
        );
    }

    /// The known exception, pinned so it is a documented boundary rather than a latent surprise.
    ///
    /// `Exp::Lam` carries no type slot, so decode **discards** a `Lam`'s domain annotation
    /// (`eigentt_type_mirror.rs:456`) and re-encoding a bare `Lam` is a hard error
    /// (`EncodeError::LamWithoutAnnotation`, `:129`). A stored proposition containing a `Lam` can
    /// therefore never round-trip.
    ///
    /// This does **not** regress under slice 1: `WitnessKey::from_exp` already routes through
    /// `encode_type`, so the *check* side already cannot form a key for such a proposition. Making
    /// the emit side decode too changes an asymmetric failure (emit succeeds, check fails) into a
    /// symmetric one (neither admits). Nothing that resolves today stops resolving.
    #[test]
    fn lam_bearing_propositions_cannot_round_trip_on_either_side() {
        let lam = Exp::Lam(Patt::Var("x".into()), Box::new(Exp::sort(0)));
        assert!(
            encode_type(&lam, crate::testing::codec_names()).is_err(),
            "a bare Lam must not encode — decode cannot recover its domain"
        );
        assert!(
            WitnessKey::from_exp(
                WitnessCategory::Declared,
                iri("urn:eigenius:example:l"),
                &lam,
                crate::testing::codec_names()
            )
            .is_err(),
            "so the CHECK side already cannot key a Lam-bearing proposition today"
        );
    }

    // --- Phase 6 foundation — synthesize_chain_witness ---

    #[test]
    fn synthesize_chain_witness_succeeds_when_admitted() {
        let mut b = LayerBuilder::new(
            "test",
            Some(std::sync::Arc::clone(crate::testing::term_chain())),
        );
        let target = "urn:eigenius:example:thing";
        let prop = Exp::sort(0);
        b.add_resource(target_resource_with_canonical_prop(target, &prop))
            .unwrap();
        b.add_resource(declaration_trace(
            target,
            "urn:eigenius:example:thing-decl-trace",
        ))
        .unwrap();
        let layer = b.build(LayerStorage::in_memory());
        let target_iri = iri(target);
        let val = synthesize_chain_witness(&layer, WitnessCategory::Declared, &target_iri, &prop)
            .expect("witness should be admissible");
        // The returned value carries the synthesised witness.
        match val {
            crate::nbe::val::Val::ChainWitness(k) => {
                assert_eq!(k.category, WitnessCategory::Declared);
                assert_eq!(k.iri, target_iri);
            }
            other => panic!("expected Val::ChainWitness, got {other:?}"),
        }
    }

    #[test]
    fn synthesize_chain_witness_fails_with_diagnostic_when_missing() {
        let layer = LayerBuilder::new(
            "test",
            Some(std::sync::Arc::clone(crate::testing::term_chain())),
        )
        .build(LayerStorage::in_memory());
        let target_iri = iri("urn:eigenius:example:unfounded");
        let prop = Exp::sort(0);
        let err = synthesize_chain_witness(&layer, WitnessCategory::Declared, &target_iri, &prop)
            .expect_err("witness must miss when nothing admits it");
        // Diagnostic shape — names the predicate family, the IRI, what
        // the user needs to do.
        assert!(err.contains("IsDeclaredAs"), "diagnostic: {err}");
        assert!(err.contains(target_iri.as_str()), "diagnostic: {err}");
        assert!(
            err.contains("canonical_proposition"),
            "diagnostic should hint at canonical_proposition: {err}"
        );
        assert!(
            err.contains("justification:Grounds.declared"),
            "diagnostic should name the consuming constructor: {err}"
        );
        assert!(
            err.contains("prov:DeclarationTrace"),
            "and the trace that admits it — a canonical_proposition alone admits nothing: {err}"
        );
    }

    /// The remedy a miss names is the one that works for THAT family.
    ///
    /// P7 calls this the system's most-used error message, and it stated one remedy for all
    /// three: commit a matching `eigentt:proposition`. That is the fix for two of
    /// them and no help at all for `Verified`, where no property an author can write reaches the
    /// grade — which is the point of the grade. A diagnostic that sends someone to edit a
    /// property they can edit, for a result only a checker can produce, costs more than saying
    /// nothing.
    #[test]
    fn a_verified_miss_does_not_send_the_author_to_edit_a_property() {
        let layer = LayerBuilder::new(
            "test",
            Some(std::sync::Arc::clone(crate::testing::term_chain())),
        )
        .build(LayerStorage::in_memory());
        let target_iri = iri("urn:eigenius:example:unproved");
        let err = synthesize_chain_witness(
            &layer,
            WitnessCategory::Verified,
            &target_iri,
            &Exp::sort(0),
        )
        .expect_err("witness must miss when nothing admits it");

        assert!(err.contains("IsVerifiedAs"), "names the family: {err}");
        assert!(err.contains(target_iri.as_str()), "names the IRI: {err}");
        assert!(
            err.contains("prov:VerificationTrace") && err.contains("prov:judgement"),
            "and points at what actually admits it: {err}"
        );
        assert!(
            err.contains("refused at commit"),
            "and says why writing one by hand will not work: {err}"
        );
    }

    #[test]
    fn synthesize_chain_witness_walks_parent_chain() {
        let mut parent = LayerBuilder::new(
            "parent",
            Some(std::sync::Arc::clone(crate::testing::term_chain())),
        );
        let target = "urn:eigenius:example:thing";
        let prop = Exp::sort(0);
        parent
            .add_resource(target_resource_with_canonical_prop(target, &prop))
            .unwrap();
        parent
            .add_resource(declaration_trace(
                target,
                "urn:eigenius:example:thing-decl-trace",
            ))
            .unwrap();
        let parent_layer = Arc::new(parent.build(LayerStorage::in_memory()));

        let child = LayerBuilder::new("child", Some(parent_layer.clone()));
        let child_layer = child.build(LayerStorage::in_memory());

        let target_iri = iri(target);
        assert!(
            synthesize_chain_witness(&child_layer, WitnessCategory::Declared, &target_iri, &prop,)
                .is_ok(),
            "synthesis must walk the parent chain to find the witness in parent layer"
        );
    }

    #[test]
    fn witness_categories_do_not_coerce_into_one_another() {
        // The categories are independent families. A `check_layer_with_coercion`
        // helper used to make a `Derived`-category lookup succeed on a `Verified`
        // entry at the same `(iri, prop_hash)`, justified by the reflection
        // ontology's `VerifiedResource subclass_of DerivedResource`. That was the
        // spend half of the laundering P3 closed the mint half of, and it is gone
        // along with the `Derived` category. What remains to assert is that no
        // OTHER pair coerces either — the property the removed helper's existence
        // made easy to lose sight of.
        //
        // A committed `justification:Conclusion` is admitted as a `Verified`
        // witness on its own IRI, so this runs against the real emission path.
        let target = "urn:eigenius:example:proof";
        let prop = Exp::sort(0);

        // Parented on the bootstrap: a conclusion's judgement names
        // `eigentt:logic_kernel` and `justification:Grounds` by reference,
        // and the emitter resolves both through the chain. A parent-less layer
        // could carry the old flat proposition (a bare `Sort`, resolving
        // nothing) but cannot carry a judgement.
        let head = std::sync::Arc::clone(crate::testing::bootstrap_context().head());
        let mut b = LayerBuilder::new("test", Some(head));
        b.add_resource(reasoning_sentence(target, &prop)).unwrap();
        let layer = b.build(LayerStorage::in_memory());

        // The witness that IS admitted.
        let verified_key = WitnessKey::from_exp(
            WitnessCategory::Verified,
            iri(target),
            &prop,
            crate::testing::codec_names(),
        )
        .unwrap();
        assert!(lookup_chain_witness(&layer, &verified_key));

        // Neither remaining category is reachable from it at the same
        // (iri, prop_hash).
        for category in [WitnessCategory::Declared, WitnessCategory::Observed] {
            let key =
                WitnessKey::from_exp(category, iri(target), &prop, crate::testing::codec_names())
                    .unwrap();
            assert!(
                !lookup_chain_witness(&layer, &key),
                "IsVerifiedAs must not coerce to {} — the families are independent",
                category.label()
            );
        }
    }

    // ─── Environment-blindness of proposition identity (see
    //     docs/design/d75-fusing-eigentt-and-the-knowledge-graph.md §3.4) ──────────────────────

    /// A class resource requiring the listed properties.
    fn class_requiring(class_iri: &str, requires: &[&str]) -> Resource {
        let mut r = Resource::new(iri(class_iri));
        r.set(
            iri(wk::IS_A),
            Value::Array(vec![Value::iri(&iri(wk::CLASS))]),
        );
        r.set(
            iri(wk::REQUIRES),
            Value::Array(requires.iter().map(|p| Value::iri(&iri(p))).collect()),
        );
        r
    }

    const SUBJECT_CLASS: &str = "urn:eigenius:example:Dog";

    /// Two versions of `Dog`, differing in *extension*. `WIDE` drops a required
    /// property, so strictly more things are Dogs under it.
    const NARROW: &[&str] = &["urn:eigenius:example:name", "urn:eigenius:example:owner"];
    const WIDE: &[&str] = &["urn:eigenius:example:name"];

    /// `Π(x : Dog). Prop` — a proposition quantifying over a class, so its
    /// meaning depends on what `Dog` is.
    fn quantified_over_subject_class() -> Exp {
        Exp::Pi(
            crate::nbe::term::Patt::Var("x".into()),
            Box::new(Exp::EigonClass(iri(SUBJECT_CLASS))),
            Box::new(Exp::sort(0)),
        )
    }

    #[test]
    fn redefining_a_class_does_not_change_the_hash_of_a_proposition_over_it() {
        // The defining layer is not an input to the hash: `hash_proposition_exp`
        // takes `&Exp`, and a class reference encodes as a bare `ConstRef(iri)`.
        // So a proposition quantifying over `Dog` hashes identically before and
        // after `Dog` is redefined — the term is unchanged while its meaning is
        // not.
        let prop = quantified_over_subject_class();
        let encoded = encode_type(&prop, crate::testing::codec_names()).unwrap();
        let owner = iri("urn:eigenius:example:claim");

        let mut b1 = LayerBuilder::new(
            "dog-v1",
            Some(std::sync::Arc::clone(crate::testing::term_chain())),
        );
        b1.add_resource(class_requiring(SUBJECT_CLASS, NARROW))
            .unwrap();
        let l1 = Arc::new(b1.build(LayerStorage::in_memory()));

        let mut b2 = LayerBuilder::new("dog-v2", Some(Arc::clone(&l1)));
        b2.add_resource(class_requiring(SUBJECT_CLASS, WIDE))
            .unwrap();
        let l2 = Arc::new(b2.build(LayerStorage::in_memory()));

        // Precondition: the redefinition is real — `Dog` resolves differently
        // in the two layers. Without this the hash comparison proves nothing.
        assert_ne!(
            l1.resolve(&iri(SUBJECT_CLASS))
                .unwrap()
                .get(&iri(wk::REQUIRES)),
            l2.resolve(&iri(SUBJECT_CLASS))
                .unwrap()
                .get(&iri(wk::REQUIRES)),
            "test setup: Dog must differ between the two layers"
        );

        let h1 = hash_stored_proposition(&l1, &owner, &encoded)
            .expect("proposition must hash against dog-v1");
        let h2 = hash_stored_proposition(&l2, &owner, &encoded)
            .expect("proposition must hash against dog-v2");

        assert_eq!(
            h1, h2,
            "proposition identity is environment-blind: `Π(x : Dog). Prop` hashes the same \
             after Dog is redefined. This is the current behaviour, not the desired one — see \
             docs/design/d75-fusing-eigentt-and-the-knowledge-graph.md §3.4. If this assertion starts failing, the \
             environment has become part of proposition identity and §6.2 needs revisiting."
        );
    }

    #[test]
    fn witness_credit_does_not_survive_a_rebinding_the_proposition_depends_on() {
        // The module doc USED TO argue first-hit-wins is sound "because Layer
        // immutability means a once-admitted witness stays admitted in all
        // descendants". Immutability makes the *record* stable; it does not
        // make the *meaning* of what was recorded stable, because a descendant
        // can rebind a name the proposition mentions. The doc now says so.
        //
        // The direction of the rebinding is what makes this unsound rather than
        // merely stale. `Dog` here is *widened* — a required property is
        // dropped, so more things are Dogs in v2 than in v1. `Π(x : Dog). P` is
        // therefore a strictly stronger claim in v2, and the credit was earned
        // against the weaker one. (Narrowing the class would shrink the domain
        // and leave the stale credit sound by accident, which is why this test
        // does not narrow.)
        let prop = quantified_over_subject_class();
        let target = "urn:eigenius:example:every-dog-claim";

        let mut b1 = LayerBuilder::new(
            "credit-v1",
            Some(std::sync::Arc::clone(crate::testing::term_chain())),
        );
        b1.add_resource(class_requiring(SUBJECT_CLASS, NARROW))
            .unwrap();
        b1.add_resource(target_resource_with_canonical_prop(target, &prop))
            .unwrap();
        b1.add_resource(declaration_trace(
            target,
            "urn:eigenius:example:every-dog-claim-decl-trace",
        ))
        .unwrap();
        let l1 = Arc::new(b1.build(LayerStorage::in_memory()));

        let key = WitnessKey::from_exp(
            WitnessCategory::Declared,
            iri(target),
            &prop,
            crate::testing::codec_names(),
        )
        .unwrap();
        assert!(
            layer_admits_witness(&l1, &key),
            "test setup: the witness must be admitted against Dog-v1"
        );

        // A descendant widens the class the proposition quantifies over.
        let mut b2 = LayerBuilder::new("credit-v2", Some(Arc::clone(&l1)));
        b2.add_resource(class_requiring(SUBJECT_CLASS, WIDE))
            .unwrap();
        let l2 = Arc::new(b2.build(LayerStorage::in_memory()));

        assert!(
            !lookup_chain_witness(&l2, &key),
            "credit earned under the narrower Dog must NOT be found from a layer where Dog \
             is wider: the quantified claim is strictly stronger there than the one that \
             earned it. The witness has to be re-earned against the new \
             binding."
        );

        // And the credit still carries where nothing it depends on moved. A descendant
        // rebinding an UNRELATED class leaves the proposition's meaning alone, so refusing
        // there would be over-invalidation rather than soundness.
        let mut b3 = LayerBuilder::new("credit-v3", Some(Arc::clone(&l1)));
        b3.add_resource(class_requiring("urn:eigenius:example:Cat", WIDE))
            .unwrap();
        let l3 = Arc::new(b3.build(LayerStorage::in_memory()));
        assert!(
            lookup_chain_witness(&l3, &key),
            "a rebinding of something the proposition does not name must not drop the credit"
        );
    }

    /// The rebinding is found however many layers up it sits.
    ///
    /// The widening test above has the admitting layer as the DIRECT parent, so the walk
    /// only ever checks the query layer itself. A defect confined to the accumulation —
    /// cleared each iteration, or only the immediate parent tracked — passes that test and
    /// this one catches it: the rebinding is two layers below the query point.
    #[test]
    fn a_rebinding_is_found_however_far_up_the_walk_it_sits() {
        let prop = quantified_over_subject_class();
        let target = "urn:eigenius:example:every-dog-multihop";

        let mut b1 = LayerBuilder::new(
            "multihop-v1",
            Some(std::sync::Arc::clone(crate::testing::term_chain())),
        );
        b1.add_resource(class_requiring(SUBJECT_CLASS, NARROW))
            .unwrap();
        b1.add_resource(target_resource_with_canonical_prop(target, &prop))
            .unwrap();
        b1.add_resource(declaration_trace(
            target,
            "urn:eigenius:example:every-dog-multihop-decl-trace",
        ))
        .unwrap();
        let l1 = Arc::new(b1.build(LayerStorage::in_memory()));

        let key = WitnessKey::from_exp(
            WitnessCategory::Declared,
            iri(target),
            &prop,
            crate::testing::codec_names(),
        )
        .unwrap();
        assert!(
            layer_admits_witness(&l1, &key),
            "setup: admitted against Dog-v1"
        );

        // L2 touches nothing. L3 widens. L4 is the query point and touches nothing.
        //
        // The widening is deliberately NOT in the layer nearest the admitting one: a walk
        // that keeps only the most recently visited layer still sees a rebinding there, so
        // placing it at L3 with a neutral L2 beneath is what distinguishes accumulating
        // from remembering one.
        let b2 = LayerBuilder::new("multihop-v2", Some(Arc::clone(&l1)));
        let l2 = Arc::new(b2.build(LayerStorage::in_memory()));
        let mut b3 = LayerBuilder::new("multihop-v3", Some(Arc::clone(&l2)));
        b3.add_resource(class_requiring(SUBJECT_CLASS, WIDE))
            .unwrap();
        let l3 = Arc::new(b3.build(LayerStorage::in_memory()));
        let b4 = LayerBuilder::new("multihop-v4", Some(Arc::clone(&l3)));
        let l4 = Arc::new(b4.build(LayerStorage::in_memory()));

        assert!(
            !lookup_chain_witness(&l4, &key),
            "the widening sits mid-walk, with a neutral layer on either side, and must still \
             be seen"
        );
    }

    /// Deleting the class is a rebinding too, and the most complete one.
    ///
    /// `defined_iris` and `tombstoned_iris` are disjoint sets, so a check that reads only
    /// the first is blind to a layer that removes a dependency — the one case where the
    /// proposition does not even resolve at the query point.
    #[test]
    fn tombstoning_a_dependency_drops_the_credit() {
        let prop = quantified_over_subject_class();
        let target = "urn:eigenius:example:every-dog-tombstone";

        let mut b1 = LayerBuilder::new(
            "tombstone-v1",
            Some(std::sync::Arc::clone(crate::testing::term_chain())),
        );
        b1.add_resource(class_requiring(SUBJECT_CLASS, NARROW))
            .unwrap();
        b1.add_resource(target_resource_with_canonical_prop(target, &prop))
            .unwrap();
        b1.add_resource(declaration_trace(
            target,
            "urn:eigenius:example:every-dog-tombstone-decl-trace",
        ))
        .unwrap();
        let l1 = Arc::new(b1.build(LayerStorage::in_memory()));

        let key = WitnessKey::from_exp(
            WitnessCategory::Declared,
            iri(target),
            &prop,
            crate::testing::codec_names(),
        )
        .unwrap();
        assert!(
            layer_admits_witness(&l1, &key),
            "setup: admitted against Dog-v1"
        );

        let mut b2 = LayerBuilder::new("tombstone-v2", Some(Arc::clone(&l1)));
        b2.tombstone(iri(SUBJECT_CLASS)).unwrap();
        let l2 = Arc::new(b2.build(LayerStorage::in_memory()));

        assert!(
            !lookup_chain_witness(&l2, &key),
            "the class the proposition quantifies over was deleted; the credit cannot carry"
        );
    }

    #[test]
    fn check_position_lam_proposition_admits_and_synthesizes_witness() {
        let boot = crate::bootstrap::bootstrap().expect("bootstrap");
        let src = r#"
            namespace core          = "urn:eigenius:core";
            namespace eigentt       = "urn:eigenius:eigentt";
            namespace prov          = "urn:eigenius:prov";
            namespace justification = "urn:eigenius:justification";
            namespace t             = "urn:test:witness-lam";

            class t:Item {
                description = "Test item.";
            }
            axiom t:pred : t:Item -> Prop
            axiom t:adv_for : forall (T : Set) => (T -> Prop) -> T -> Prop

            resource t:agent : prov:Agent {
                core:short_name = "agent";
            }
            resource t:src : prov:Source {
                prov:was_attributed_to = t:agent;
            }
            resource t:decl : justification:Declaration {
                prov:was_attributed_to  = t:agent;
                prov:had_primary_source = t:src;
                prov:rationale          = "DCG check-position lambda proposition";
                eigentt:proposition     = type_expr(
                    forall (x : t:Item) => t:adv_for(t:Item, (fun (y : t:Item) => t:pred(y)), x)
                );
            }
            resource t:decl_trace : prov:DeclarationTrace {
                prov:resource           = t:decl;
                prov:was_attributed_to  = t:agent;
                prov:had_primary_source = t:src;
                prov:timestamp          = "2026-11-30T18:00:00Z";
            }
            resource t:concl : justification:Conclusion {
                justification:grounds_judgement =
                    holds(eigentt:logic_kernel,
                          type_expr(declared("urn:test:witness-lam:decl",
                              forall (x : t:Item) => t:adv_for(t:Item, (fun (y : t:Item) => t:pred(y)), x))),
                          type_expr(justification:Grounds(
                              forall (x : t:Item) => t:adv_for(t:Item, (fun (y : t:Item) => t:pred(y)), x))));
            }
        "#;
        let compiled = crate::esl::compile(src, boot.head()).expect("compile ESL");
        let mut b = LayerBuilder::new("lam-witness-test", Some(Arc::clone(boot.head())));
        for r in compiled {
            b.add_resource(r).expect("add resource");
        }
        let layer = Arc::new(b.build(LayerStorage::in_memory()));
        let errs = crate::validation::Validator::new(layer).validate();
        assert!(
            errs.is_empty(),
            "expected 0 validation errors, got: {errs:?}"
        );
    }
}
