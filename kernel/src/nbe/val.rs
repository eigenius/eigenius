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

//! EigenTT semantic values.
//!
//! Ported from `Main.hs` lines 80-163 in the EigenTT reference.
//! Values are the result of evaluation. Neutral terms represent
//! computations blocked on an unknown variable.

use crate::nbe::env::Rho;
use crate::nbe::eval::EvalError;
use crate::nbe::term::{Exp, InductiveDecl, Name, Patt, PrimitiveType};
use crate::ontology::iri::Iri;
use crate::ontology::resource::Resource;
use std::sync::Arc;

/// Semantic values — the result of evaluation.
#[derive(Debug, Clone)]
pub enum Val {
    /// Lambda abstraction (closure)
    Lam(Clos),
    /// Pair value
    Pair(Box<Val>, Box<Val>),
    /// Constructor value: $c v
    Con(Name, Box<Val>),
    /// Unit value
    Unit,
    /// Universe at a level: `Sort(l)`. See [`Exp::Sort`](crate::nbe::term::Exp::Sort) —
    /// `Sort(Zero) = Prop`, `Sort(Succ(Zero)) = Set`. Carried a `usize` until universe
    /// polymorphism.
    Sort(crate::nbe::level::Level),
    /// Dependent function type: Π(A, x.B)
    Pi(Box<Val>, Clos),
    /// Dependent pair type: Σ(A, x.B)
    Sig(Box<Val>, Clos),
    /// Record type — the semantic counterpart of [`Exp::Record`] (D78 §1).
    ///
    /// A named dependent telescope in canonical order, carried as a flat field
    /// list plus one shared environment — the same shape [`Val::Data`] uses.
    ///
    /// A per-field `Clos` cannot express this: field *i*'s type may mention any
    /// earlier binder, not just the immediately preceding one, so each closure
    /// would need an environment that does not exist until the earlier fields
    /// are known. Sharing one `Rho` and extending it as the telescope is walked
    /// is what gives full dependency, exactly as `Sig`'s nesting does.
    ///
    /// The `Iri` is the field key projection matches on. Keying by IRI rather
    /// than by local name is what closes the collision `find_sigma_field` has
    /// today (D78 §9).
    Record(Vec<(crate::ontology::iri::Iri, Patt, Exp)>, Rho),
    /// Refinement — the semantic counterpart of [`Exp::Refine`] (D78 §3).
    Refine(Box<Val>, std::collections::BTreeSet<Iri>),
    /// Unit type
    One,
    /// Case function (from Sum): maps constructor names to branches
    Fun(Vec<(Name, Exp)>, Rho),
    /// Sum type: maps constructor names to their types
    Data(Vec<(Name, Exp)>, Rho),
    /// Neutral term — blocked on an unknown
    Nt(Neut),

    // --- Eigenius extensions ---
    /// Identity type: Id(A, x, y)
    Id(Box<Val>, Box<Val>, Box<Val>),
    /// Reflexivity proof: refl(a) inhabits Id(A, a, a)
    Refl(Box<Val>),

    /// Eigon class ground type (resolved from layer chain)
    EigonClass(Iri),
    /// Eigon primitive type
    EigonPrimitive(PrimitiveType),
    /// Concrete Eigon resource value
    ResourceVal(Box<Resource>),
    /// Literal string value (D49). Type:
    /// `Val::EigonPrimitive(PrimitiveType::String)`. Mirrors
    /// `Exp::LitString` at the value level; values normalise to
    /// themselves (no reduction; no neutral substructure).
    LitString(String),
    /// Literal integer value. Type:
    /// `Val::EigonPrimitive(PrimitiveType::Integer)`.
    LitInt(i64),
    /// Literal floating-point value. Type:
    /// `Val::EigonPrimitive(PrimitiveType::Float)`.
    LitFloat(f64),
    /// Literal boolean value. Type:
    /// `Val::EigonPrimitive(PrimitiveType::Boolean)`.
    LitBool(bool),
    /// `Exp::LitRat` at the value level (D94) — canonical, so two of
    /// these compare structurally and `conv` does no arithmetic.
    LitRat(crate::numeric::Rational),
    /// `Exp::LitUnit` at the value level (D93) — canonical for the same
    /// reason, and distinct from [`Val::Unit`], which is `()`.
    LitUnit(crate::units::Unit),
    /// Template value with resolved property type requirements.
    /// Template("literal", [(iri, resolved_type)])
    TemplateVal(String, Vec<(Iri, Val)>),

    // --- Map/Reduce (Phase 11a) ---
    /// Finite list (array). Primary representation for resource arrays
    /// and the result of Map. Phase 11b's inductive List evaluates to
    /// this at runtime.
    List(Vec<Val>),

    // --- Inductive types (Phase 11b, D19) ---
    /// Inductive type former applied to evaluated parameters: `I(p₁, …, pₙ)`
    /// and (D48) evaluated indices: `I(p₁, …, pₙ)(i₁, …, iₘ)`. Indices are
    /// empty for non-indexed inductives — the D19 default.
    InductiveType {
        decl: Arc<InductiveDecl>,
        params: Vec<Val>,
        indices: Vec<Val>,
    },
    /// Constructor value: `c(args)` on the **named** inductive.
    ///
    /// D76 Phase B: the IRI, matching `Exp::InductiveCtor`. Holding the declaration
    /// made evaluating a constructor application a *lookup*, which fails without an
    /// environment — and readback applies closures with none, deliberately, since
    /// it must not unfold. The alternative was threading an environment through all
    /// 114 `readback_val` call sites to serve four consumers that read the
    /// declaration; the four get it from `Γ_env`, and eval becomes total again.
    ///
    /// `iota_reduce` is unaffected: it takes the declaration from the *recursor*,
    /// which resolves it where the environment is in hand.
    InductiveVal {
        iri: Iri,
        ctor_name: Name,
        args: Vec<Val>,
    },

    // --- D49 ChainWitness (kernel-internal opaque value) ---
    /// An admitted `ChainWitness` inhabitant — **decided by the kernel**, not a term anyone wrote.
    ///
    /// The types it inhabits (`witness:IsDeclaredAs` and its two
    /// siblings, declared in `ontologies/core/core-ontology.json`) are `Prop`-valued
    /// inductives with **zero constructors**, so nothing in the term
    /// language can inhabit them. That emptiness is the enforcement
    /// mechanism, not an omission: it is what makes the kernel the only
    /// possible source of a witness. ESL cannot construct one, and if
    /// these types had constructors an author could write one and bypass
    /// the check below entirely.
    ///
    /// What the type *says* is a proposition about the **chain**, not
    /// about the world: `IsDeclaredAs(iri, P)` means "the chain contains
    /// evidence that `iri` is declared as `P`". So a `justification:Grounds`
    /// certificate stacks three levels — `P` (about the world), the
    /// witness type (about the chain's relation to `P`), and
    /// `justification:Grounds(j, P)` (Artemov's `t:F`), which cannot be formed
    /// without an inhabitant of the second. A witness therefore never
    /// asserts that `P` is true; it licenses forming the certificate.
    ///
    /// The kernel synthesises one during `justification:Grounds.*` constructor
    /// type-checking, via `CheckHooks::synthesize_chain_witness` →
    /// `layer::witness_admission::layer_admits_witness`, which reads
    /// `DeclarationTrace` / `ObservationTrace` / `VerificationTrace`
    /// resources by **direct lookup on the key's IRI**.
    /// There is no materialised index — the `OnceLock<BTreeMap<..>>`
    /// this comment used to describe was removed in D66 slice 0; see
    /// `witness_admission.rs`'s module docs.
    ///
    /// **It used to be a trust boundary and no longer is** (the P7 closeout, `2026-09-05`). This
    /// comment read: *"the witness itself is postulated, so `layer_admits_witness` is inside the
    /// TCB and an incorrect admission is undetectable downstream — an axiom has no proof to
    /// re-check."* What `layer_admits_witness` does is recompute a deterministic function of the
    /// layer's Trace resources and the propositions they name, storing nothing, so an incorrect
    /// admission IS detectable: run it again. The last family for which that was not true was
    /// `Verified`, whose trace recorded only that a check had happened; it now carries the
    /// checker's judgement and the inputs the verdict is a function of, so the verdict is
    /// re-derivable by any party from the chain (D87 §5).
    ///
    /// The type is still zero-constructor and the kernel is still the only source, because that is
    /// what keeps the grade off an author's pen. What changed is that being the only source no
    /// longer means being unaccountable.
    ///
    /// `WitnessKey` records the category, the IRI and a hash of
    /// the proposition, but not *which relation* it establishes, which is
    /// how a well-formed witness for a wrongly-encoded subject passed
    /// (D81 §5; D82 §3.5).
    ///
    /// The witness has no eliminator and no readback into surface syntax
    /// — it exists only at value time, in the `Prop`-typed predicate
    /// position of a `justification:Grounds` grounding constructor's argument list.
    ///
    /// Per D49 §8, definitional equality on `ChainWitness` values is
    /// key-based (two witnesses with the same key are equal); D46 proof
    /// irrelevance further collapses *any* two witnesses of the same
    /// `Prop`-typed predicate type to definitionally equal at that type,
    /// so the key comparison is the conservative fast path used when the
    /// proof-irrelevance shortcut isn't reachable.
    ChainWitness(crate::witness::WitnessKey),
}

/// Identifier for unification metavariables (D48 Phase C).
///
/// Globally unique integers allocated by a `MetaCtx`. Each metavariable
/// represents a yet-unsolved value the unifier may instantiate to a
/// concrete `Val`. Solved metavariables are looked up through the
/// `MetaCtx`; reading back a solved meta substitutes the solution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MetaId(pub u32);

impl std::fmt::Display for MetaId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "?{}", self.0)
    }
}

/// Neutral terms — computations that cannot reduce further.
#[derive(Debug, Clone)]
pub enum Neut {
    /// D76 Phase B — an unresolved named reference. A `Const` whose IRI the
    /// environment cannot resolve stays neutral rather than erroring, which is
    /// what lets a declaration's constructor types mention it before it is
    /// committed.
    ///
    /// **Carries its levels.** Without them readback reconstructs
    /// `Exp::Const(iri, vec![])` and the level arguments are silently gone —
    /// harmless while nothing produces non-empty levels, wrong the moment E2
    /// does. Phase B is what makes `Const` load-bearing, so the field belongs
    /// here rather than left as a trap for the phase that fills it.
    Const(crate::ontology::iri::Iri, Vec<crate::nbe::level::Level>),
    /// Generated variable (de Bruijn level + name for readback)
    Gen(usize, Name),
    /// Unification metavariable (D48 Phase C) optionally applied to a
    /// spine of bound-variable arguments. `Meta(id, spine)` represents
    /// `?id v₁ v₂ … vₙ` — the metavar `?id` applied to the values in
    /// `spine` (typically `Val::Nt(Neut::Gen(_, _))` for pattern-style
    /// unification). The unifier solves the meta against the rest of
    /// the equation and stores the solution in a `MetaCtx`.
    Meta(MetaId, Vec<Val>),
    /// Application of a neutral to a value
    App(Box<Neut>, Box<Val>),
    /// First projection of a neutral pair
    Fst(Box<Neut>),
    /// Second projection of a neutral pair
    Snd(Box<Neut>),
    /// Case split on a neutral value
    NtFun(Vec<(Name, Exp)>, Rho, Box<Neut>),

    // --- Eigenius extension ---
    /// Reference to a chain-resident `eigentt:Axiom` (D46 §10) — an
    /// opaque typed constant identified by IRI. Wrapped as `Neut`
    /// (not bare `Val`) so the existing `Neut::App` spine machinery
    /// handles applications uniformly: `axiom_a x y` evaluates to
    /// `Val::Nt(Neut::App(Neut::App(Neut::EigonAxiom(iri), x), y))`,
    /// a normal form that compares structurally with another such
    /// spine via IRI equality + arg equality. Without the Neut
    /// wrapping, `Val::EigonAxiom(iri).app(arg)` would error with
    /// `NotAFunction` — axioms have no reduction rules and there's
    /// no `Val::Lam` to apply.
    EigonAxiom(Iri),
    /// A reference to an externally checked proof (D87 §4.2) — `Exp::Checked`'s value form.
    ///
    /// A `Neut` for the same reason `EigonAxiom` is one: it has no reduction rule, so it is a
    /// normal form that compares by IRI. It is a SEPARATE variant so the distinction survives a
    /// round-trip — reading a `Checked` back as an `EigonAxiom` would put "asserted without
    /// proof" and "checked by nanoda" in one form, which is exactly what D87 §4.1 withdrew.
    Checked(Iri),
    /// `Exp::Apart(A, x, y)`'s value: a proof of `Id(A, x, y) -> logic:False` (D99 §10).
    ///
    /// A `Neut` for the reason `EigonAxiom` is one: it has no reduction rule. It is only ever
    /// applied to a proof of `Id(A, x, y)`, which cannot exist for apart literals, so the
    /// application stays a normal form of type `logic:False`. The indices are kept so readback
    /// reconstructs the term and two of these compare by them.
    Apart(Box<Val>, Box<Val>, Box<Val>),
    /// `J(A, C, d, x, y, p)` blocked on a neutral proof `p` of `Id(A, x, y)` — the first five
    /// arguments as values, then the blocked proof. It reduces once `p` is `refl`; until then it
    /// is a normal form of type `C(x, y, p)`, and reads back to the `Exp::IdJ` it came from. A
    /// blocked J used to evaluate to `p` applied to `()`, which reads back ill-typed.
    IdJ(Box<[Val; 5]>, Box<Neut>),
    /// Property access on a neutral resource
    PropAccess(Box<Neut>, Iri),

    // --- Codata (D11, Phase 9b-i) ---
    /// Observation on a neutral codata value: (neut).obs

    // --- Map/Reduce (Phase 11a) ---
    /// Map blocked on a neutral collection.
    NtMap(Box<Val>, Box<Neut>),
    /// Reduce blocked on a neutral collection.
    NtReduce(Box<Val>, Box<Val>, Box<Neut>),

    // --- Inductive types (Phase 11b, D19) ---
    /// Recursor application blocked on a neutral major premise.
    /// `I.rec params motive minors major` where `major` has not yet
    /// reduced to a constructor.
    NtRec {
        decl: Arc<InductiveDecl>,
        motive: Box<Val>,
        minors: Vec<Val>,
        major: Box<Neut>,
    },

    /// `match` blocked on a neutral scrutinee (Phase 11b step 12).
    ///
    /// Carries the original arms verbatim — they are not yet
    /// pre-evaluated because we don't know which one will run, and
    /// some arms may safely diverge until their constructor is
    /// matched. The captured `Rho` is the environment in effect at
    /// the match site, used when the neutral eventually unblocks.
    ///
    /// Type-level: a neutral `Match` does not yet know its motive
    /// (motive inference happens in checking mode). Readback emits
    /// `Exp::Match` rather than `Exp::InductiveRec`, preserving the
    /// motive-free shape.
    NtMatch {
        scrutinee: Box<Neut>,
        arms: Vec<crate::nbe::term::MatchArm>,
        env: Rho,
    },
}

// --- Sized types (Phase 11b step 14, D19 §8) ---
//
// Size values live as their own subset of `Val` rather than going
// through Sigma/Pi. They form a partial order under `SizeSucc`
// applications, with `SizeInf` as the top element. Constraint-
// generation logic (Phase 11b step 15+) inspects these forms when
// type-checking sized inductive/coinductive applications.

/// Global environment handle captured by a [`Clos`].
///
/// Holds a strong [`crate::nbe::env_global::Env`] during ordinary evaluation so standalone
/// `Val`s outlive temporary [`crate::nbe::eval::EvalCtx`] instances, and downgrades to
/// [`std::sync::Weak`] when a [`Val`] is stored inside a cache owned by [`crate::layer::Layer`]
/// (specifically `Layer::axiom_env`), preventing an `Arc<Layer>` reference cycle.
#[derive(Debug, Clone)]
pub enum ClosEnv {
    Strong(crate::nbe::env_global::Env),
    Weak {
        layer: std::sync::Weak<crate::layer::Layer>,
        locals: std::collections::BTreeMap<Iri, Arc<InductiveDecl>>,
    },
}

impl ClosEnv {
    pub fn to_env(&self) -> crate::nbe::env_global::Env {
        match self {
            Self::Strong(env) => env.clone(),
            Self::Weak { layer, locals } => {
                crate::nbe::env_global::Env::from_parts(layer.upgrade(), locals.clone())
            }
        }
    }

    pub fn downgrade(&self) -> Self {
        match self {
            Self::Strong(env) => match env.layer() {
                Some(layer) => Self::Weak {
                    layer: Arc::downgrade(layer),
                    locals: env.locals().clone(),
                },
                None => Self::Strong(env.clone()),
            },
            Self::Weak { .. } => self.clone(),
        }
    }
}

/// Heap-shared payload of [`Clos`].
///
/// Wrapping the closure body and environments in [`Arc`] keeps `sizeof(Clos) == 8` bytes (shrinking
/// [`Val`] across every NbE / type-checker stack frame) and makes cloning a fold step closure
/// across hundreds of rows `O(1)` rather than deep-cloning its AST on every element.
#[derive(Debug, Clone)]
pub struct ClosInner {
    pub patt: Patt,
    pub body: Exp,
    pub env: Rho,
    pub global_env: ClosEnv,
}

/// A closure: a pattern, body expression, captured value environment, and captured global environment.
///
/// Carrying `global_env` ensures that instantiating the closure during readback or conversion
/// (`Clos::apply`) retains the chain layer under which the binder was evaluated, so `Const` and
/// `PropAccess` inside binders resolve identically to top-level evaluation.
#[derive(Debug, Clone)]
pub struct Clos(Arc<ClosInner>);

impl std::ops::Deref for Clos {
    type Target = ClosInner;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Clos {
    pub fn new(patt: Patt, body: Exp, env: Rho) -> Self {
        Self::in_env(patt, body, env, crate::nbe::env_global::Env::empty())
    }

    pub fn in_env(
        patt: Patt,
        body: Exp,
        env: Rho,
        global_env: crate::nbe::env_global::Env,
    ) -> Self {
        Self(Arc::new(ClosInner {
            patt,
            body,
            env,
            global_env: ClosEnv::Strong(global_env),
        }))
    }

    pub(crate) fn downgrade_layer_refs(&mut self) {
        let mut inner = (*self.0).clone();
        inner.env.downgrade_layer_refs();
        inner.global_env = inner.global_env.downgrade();
        self.0 = Arc::new(inner);
    }

    /// Instantiate the closure with a value in its captured global environment (no IO hooks).
    pub fn apply(&self, v: Val) -> Result<Val, EvalError> {
        self.apply_ctx(
            v,
            &crate::nbe::eval::EvalCtx::in_env(self.global_env.to_env()),
        )
    }

    /// Instantiate the closure with a value and capability context.
    pub fn apply_ctx(&self, v: Val, ctx: &crate::nbe::eval::EvalCtx) -> Result<Val, EvalError> {
        self.apply_impl::<crate::nbe::eval::NoTrace>(v, ctx)
            .map(|(val, ())| val)
    }

    /// Instantiate the closure, generic over the tracing strategy.
    pub(crate) fn apply_impl<T: crate::nbe::eval::Tracer>(
        &self,
        v: Val,
        ctx: &crate::nbe::eval::EvalCtx,
    ) -> Result<(Val, T::Node), EvalError> {
        let fallback_ctx;
        let effective_ctx = if ctx.layer().is_none() && ctx.hooks().is_none() {
            let captured = self.global_env.to_env();
            if captured.layer().is_some() || !captured.is_empty() {
                fallback_ctx = crate::nbe::eval::EvalCtx::in_env(captured);
                &fallback_ctx
            } else {
                ctx
            }
        } else {
            ctx
        };
        crate::nbe::eval::eval_impl::<T>(
            &self.body,
            &self.env.clone().extend(self.patt.clone(), v),
            effective_ctx,
        )
    }
}

// --- Operations on values (reference lines 147-163) ---

impl Val {
    /// `Sort` at the numeral level `n` — `sort(0)` is `Prop`, `sort(1)` is `Set`.
    /// See [`Exp::sort`](crate::nbe::term::Exp::sort).
    pub fn sort(n: usize) -> Val {
        Val::Sort(crate::nbe::level::Level::of_nat(n))
    }

    /// Function application: (λ f) v = f * v; (fun ...) ($c v) = ...; neutral app
    pub fn app(self, v: Val) -> Result<Val, EvalError> {
        self.app_ctx(v, &crate::nbe::eval::EvalCtx::pure())
    }

    /// Function application with capability context.
    pub fn app_ctx(self, v: Val, ctx: &crate::nbe::eval::EvalCtx) -> Result<Val, EvalError> {
        self.app_impl::<crate::nbe::eval::NoTrace>(v, (), ctx)
            .map(|(val, ())| val)
    }

    /// Function application, generic over the tracing strategy.
    ///
    /// `arg_node` is the trace node of the already-evaluated argument;
    /// a `Fun` applied to a `Con` records it as the case's scrutinee
    /// (D6b `CaseTrace`), a `Lam` folds it into the body's node.
    pub(crate) fn app_impl<T: crate::nbe::eval::Tracer>(
        self,
        v: Val,
        arg_node: T::Node,
        ctx: &crate::nbe::eval::EvalCtx,
    ) -> Result<(Val, T::Node), EvalError> {
        match self {
            Val::Lam(f) => {
                let (result, body_node) = f.apply_impl::<T>(v, ctx)?;
                Ok((result, T::combine(vec![arg_node, body_node])))
            }
            Val::Fun(cases, rho) => {
                if let Val::Con(c, cv) = v {
                    for (name, exp) in &cases {
                        if *name == c {
                            let (branch_fn, branch_node) =
                                crate::nbe::eval::eval_impl::<T>(exp, &rho, ctx)?;
                            let (result, app_node) =
                                branch_fn.app_impl::<T>(*cv, T::leaf(), ctx)?;
                            let body_node = T::combine(vec![branch_node, app_node]);
                            return Ok((result, T::case(arg_node, &c, body_node)));
                        }
                    }
                    Err(EvalError::ConstructorNotFound(c))
                } else if let Val::Nt(k) = v {
                    Ok((Val::Nt(Neut::NtFun(cases, rho, Box::new(k))), arg_node))
                } else {
                    Err(EvalError::InvalidCaseTarget(format!("{v:?}")))
                }
            }
            // D76 Phase B — a type former applied to one argument.
            //
            // Fused, `Exp::InductiveType(decl, args)` evaluated the whole
            // argument vector at once and split it into `params ++ indices` in a
            // single step. De-fused, the arguments arrive one at a time through
            // `App`, so the split happens here and a partially applied former is
            // a legitimate intermediate value rather than an error.
            //
            // **D76 Phase B2 — over-application is refused for every declaration.**
            // The guard was `decl.indices.is_empty()`, which is not a test for
            // "indexed" but the stub-detection hack: a stub had empty indices and so
            // does a genuine un-indexed inductive, so every shipped inductive took
            // the lenient path and `Nat(x, y, z)` evaluated happily. The stub is
            // gone, so the conflation goes with it.
            //
            // UNDER-application is still fine here and is checked by
            // `check_inductive_type_args`: arguments arrive one at a time, so a
            // partially applied former is an ordinary intermediate value and eval
            // has no point at which it knows no more are coming.
            Val::InductiveType {
                decl,
                mut params,
                mut indices,
            } => {
                if params.len() < decl.params.len() {
                    params.push(v);
                } else if indices.len() < decl.indices.len() {
                    indices.push(v);
                } else {
                    return Err(EvalError::InvalidCaseTarget(format!(
                        "inductive `{}`: over-applied past {} arg(s) \
                         (params + indices: {} + {})",
                        decl.name,
                        decl.params.len() + decl.indices.len(),
                        decl.params.len(),
                        decl.indices.len()
                    )));
                }
                Ok((
                    Val::InductiveType {
                        decl,
                        params,
                        indices,
                    },
                    arg_node,
                ))
            }
            Val::Nt(k) => {
                let n = Neut::App(Box::new(k), Box::new(v));
                // D93 / D94: complete `units:*` and `rat:*` axiom applications reduce here — the
                // place nanoda's `try_reduce_nat` sits relative to its `whnf`.
                if let Some(reduced) = crate::nbe::unit_ext::try_reduce_unit(&n)? {
                    return Ok((reduced, arg_node));
                }
                if let Some(reduced) = crate::nbe::rat_ext::try_reduce_rational(&n)? {
                    return Ok((reduced, arg_node));
                }
                Ok((Val::Nt(n), arg_node))
            }
            other => Err(EvalError::NotAFunction(format!("{other:?}"))),
        }
    }

    /// First projection: fst (a, b) = a; fst (neutral) = neutral
    pub fn vfst(self) -> Result<Val, EvalError> {
        match self {
            Val::Pair(u1, _) => Ok(*u1),
            Val::Nt(k) => Ok(Val::Nt(Neut::Fst(Box::new(k)))),
            other => Err(EvalError::NotAPair(format!("vfst: {other:?}"))),
        }
    }

    /// Second projection: snd (a, b) = b; snd (neutral) = neutral
    pub fn vsnd(self) -> Result<Val, EvalError> {
        match self {
            Val::Pair(_, u2) => Ok(*u2),
            Val::Nt(k) => Ok(Val::Nt(Neut::Snd(Box::new(k)))),
            other => Err(EvalError::NotAPair(format!("vsnd: {other:?}"))),
        }
    }

    /// Downgrade strong `Arc<Layer>` handles inside nested closures/environments to `Weak<Layer>`
    /// so caching a [`Val`] on [`crate::layer::Layer`] does not form a reference cycle.
    pub(crate) fn downgrade_layer_refs(&mut self) {
        match self {
            Val::Lam(clos) => clos.downgrade_layer_refs(),
            Val::Pair(a, b) => {
                a.downgrade_layer_refs();
                b.downgrade_layer_refs();
            }
            Val::Con(_, v) | Val::Refine(v, _) | Val::Refl(v) => v.downgrade_layer_refs(),
            Val::Pi(a, clos) | Val::Sig(a, clos) => {
                a.downgrade_layer_refs();
                clos.downgrade_layer_refs();
            }
            Val::Record(_, rho) | Val::Fun(_, rho) | Val::Data(_, rho) => {
                rho.downgrade_layer_refs();
            }
            Val::Nt(n) => n.downgrade_layer_refs(),
            Val::Id(a, x, y) => {
                a.downgrade_layer_refs();
                x.downgrade_layer_refs();
                y.downgrade_layer_refs();
            }
            Val::TemplateVal(_, fields) => {
                for (_, v) in fields {
                    v.downgrade_layer_refs();
                }
            }
            Val::List(items) => {
                for v in items {
                    v.downgrade_layer_refs();
                }
            }
            Val::InductiveType {
                params, indices, ..
            } => {
                for v in params {
                    v.downgrade_layer_refs();
                }
                for v in indices {
                    v.downgrade_layer_refs();
                }
            }
            Val::InductiveVal { args, .. } => {
                for v in args {
                    v.downgrade_layer_refs();
                }
            }
            Val::Unit
            | Val::Sort(_)
            | Val::One
            | Val::EigonClass(_)
            | Val::EigonPrimitive(_)
            | Val::ResourceVal(_)
            | Val::LitString(_)
            | Val::LitInt(_)
            | Val::LitFloat(_)
            | Val::LitBool(_)
            | Val::LitRat(_)
            | Val::LitUnit(_)
            | Val::ChainWitness(_) => {}
        }
    }
}

impl Neut {
    pub(crate) fn downgrade_layer_refs(&mut self) {
        match self {
            Neut::Const(_, _) | Neut::Gen(_, _) | Neut::EigonAxiom(_) | Neut::Checked(_) => {}
            Neut::Meta(_, spine) => {
                for v in spine {
                    v.downgrade_layer_refs();
                }
            }
            Neut::App(n, v) => {
                n.downgrade_layer_refs();
                v.downgrade_layer_refs();
            }
            Neut::Fst(n) | Neut::Snd(n) | Neut::PropAccess(n, _) => n.downgrade_layer_refs(),
            Neut::NtFun(_, rho, n) => {
                rho.downgrade_layer_refs();
                n.downgrade_layer_refs();
            }
            Neut::Apart(a, x, y) => {
                a.downgrade_layer_refs();
                x.downgrade_layer_refs();
                y.downgrade_layer_refs();
            }
            Neut::IdJ(vals, n) => {
                for v in vals.iter_mut() {
                    v.downgrade_layer_refs();
                }
                n.downgrade_layer_refs();
            }
            Neut::NtMap(f, n) => {
                f.downgrade_layer_refs();
                n.downgrade_layer_refs();
            }
            Neut::NtReduce(step, init, n) => {
                step.downgrade_layer_refs();
                init.downgrade_layer_refs();
                n.downgrade_layer_refs();
            }
            Neut::NtRec {
                motive,
                minors,
                major,
                ..
            } => {
                motive.downgrade_layer_refs();
                for m in minors {
                    m.downgrade_layer_refs();
                }
                major.downgrade_layer_refs();
            }
            Neut::NtMatch { scrutinee, env, .. } => {
                scrutinee.downgrade_layer_refs();
                env.downgrade_layer_refs();
            }
        }
    }
}

/// Convert a cons-pair list value to a `Vec`.
///
/// Recognises the `Con("nil", _)` / `Con("cons", Pair(head, tail))` encoding
/// used by `Exp::list()`. Returns `None` if the value is not a well-formed
/// cons list.
pub fn cons_to_vec(val: &Val) -> Option<Vec<Val>> {
    let mut items = Vec::new();
    let mut current = val;
    loop {
        match current {
            Val::Con(name, _) if name == "nil" => return Some(items),
            Val::Con(name, inner) if name == "cons" => {
                if let Val::Pair(head, tail) = inner.as_ref() {
                    items.push(head.as_ref().clone());
                    current = tail.as_ref();
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }
}

/// Convert a canonical-`List` inductive value to a `Vec`.
///
/// Recognises `Val::InductiveVal { iri, ctor_name, args }` where
/// `decl.name == "List"` and `ctor_name` is `nil` or `cons`. The `cons`
/// case expects exactly two args: head and tail (where tail is itself
/// a list value to recurse into).
///
/// Closes the runtime gap left open by Phase 11b step 6: list types
/// migrated to the canonical inductive `List(A)`, but list values
/// remained in the legacy `Val::List(Vec)` and `Val::Con` forms.
/// Step 7+ producers (ESL `data` syntax compilation, direct
/// `Exp::InductiveCtor(list_decl(), …)` use) will produce
/// `InductiveVal`-backed lists; Map/Reduce dispatch on this helper
/// to keep them working uniformly.
/// Whether `iri` names the canonical kernel `core:List` inductive (`urn:eigenius:core:List`).
pub fn is_core_list_iri(iri: &Iri) -> bool {
    iri.as_str() == crate::ontology::well_known::LIST
}

pub fn inductive_list_to_vec(val: &Val) -> Option<Vec<Val>> {
    let mut items = Vec::new();
    let mut current = val;
    loop {
        match current {
            Val::InductiveVal {
                iri,
                ctor_name,
                args,
            } if is_core_list_iri(iri) && ctor_name == "nil" => {
                if !args.is_empty() {
                    return None;
                }
                return Some(items);
            }
            Val::InductiveVal {
                iri,
                ctor_name,
                args,
            } if is_core_list_iri(iri) && ctor_name == "cons" => {
                if args.len() != 2 {
                    return None;
                }
                items.push(args[0].clone());
                current = &args[1];
            }
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nbe::eval::EvalError;

    #[test]
    fn vfst_pair() -> Result<(), EvalError> {
        let p = Val::Pair(Box::new(Val::Unit), Box::new(Val::sort(1)));
        assert!(matches!(p.vfst()?, Val::Unit));
        Ok(())
    }

    #[test]
    fn vsnd_pair() -> Result<(), EvalError> {
        let p = Val::Pair(Box::new(Val::Unit), Box::new(Val::sort(1)));
        assert!(matches!(&p.vsnd()?, Val::Sort(l) if l.is_nat(1)));
        Ok(())
    }

    #[test]
    fn vfst_neutral() -> Result<(), EvalError> {
        let n = Val::Nt(Neut::Gen(0, "x".to_string()));
        assert!(matches!(n.vfst()?, Val::Nt(Neut::Fst(_))));
        Ok(())
    }

    #[test]
    fn vsnd_neutral() -> Result<(), EvalError> {
        let n = Val::Nt(Neut::Gen(0, "x".to_string()));
        assert!(matches!(n.vsnd()?, Val::Nt(Neut::Snd(_))));
        Ok(())
    }

    #[test]
    fn app_neutral() -> Result<(), EvalError> {
        let n = Val::Nt(Neut::Gen(0, "f".to_string()));
        let result = n.app(Val::Unit)?;
        assert!(matches!(result, Val::Nt(Neut::App(_, _))));
        Ok(())
    }
}
