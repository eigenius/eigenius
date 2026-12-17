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

//! EigenTT evaluator: terms → values.
//!
//! Ported from `Main.hs` lines 198-217 in the EigenTT reference.
//! Extended with capability modes (Pure/Read/IO) per D9.

mod hooks;
mod iota;
mod mapreduce;
mod marshal;
#[cfg(test)]
mod testutil;
mod tracer;

pub use hooks::{Decision, EffectHooks};
use iota::iota_reduce_impl;
use mapreduce::{eval_map_impl, eval_reduce_impl};
pub use marshal::{
    literal_as_resource, resource_value_to_val, resource_value_to_val_in, string_role_of,
    val_to_resource_value, StringRole,
};
pub(crate) use tracer::{NoTrace, Tracer, TreeTracer};

/// Evaluation error — replaces panics in the NbE evaluator.
///
/// Covers all error conditions that previously caused `panic!` in
/// `eval_ctx`, `eval_traced`, and the Val/Clos methods in `val.rs`.
#[derive(Debug, Clone)]
pub enum EvalError {
    /// Variable not found in the evaluation environment.
    UnboundVariable(String),
    /// Constructor name not found in a case/Fun dispatch.
    ConstructorNotFound(String),
    /// Case function applied to a non-constructor, non-neutral value.
    InvalidCaseTarget(String),
    /// Application of a non-function value.
    NotAFunction(String),
    /// First/second projection on a non-pair value.
    NotAPair(String),
    /// Observation on a non-corecord value.
    NotACorecord(String),
    /// Named observation not found in a corecord.
    ObservationNotFound(String),
    /// Function called outside its required capability mode.
    ModeError(String),
    /// A code path is acknowledged but not yet implemented.
    /// Used while incrementally landing larger features (e.g. the
    /// inductive recursor stub during Phase 11b).
    NotImplemented(String),
    /// An IO or deterministic component dispatch errored out.
    /// `dispatch_component` previously masked these by returning an
    /// empty embedded resource, which then flowed silently into
    /// downstream `Construct` fields and surfaced (at best) as a
    /// chain-validation error with no link back to the actual dispatch
    /// failure. Propagating the original error gives the user a
    /// useful diagnostic.
    ComponentDispatchFailed {
        component_iri: String,
        message: String,
    },
    /// A `units:mul` or `units:pow` whose result leaves the unit exponents' fixed width (D93) —
    /// refused rather than wrapped, since a wrapped exponent is a different unit.
    UnitOverflow(String),
    /// A `rat:*` operation whose numerator or denominator exceeds [`crate::numeric::MAX_BITS`] (D94).
    RationalOverflow(String),
    /// A `PropAccess` (`eigentt:field`) whose target is not a resource or does not carry the
    /// requested property. Returning an error rather than `Val::Unit` prevents two invalid or
    /// unresolvable projections from becoming definitionally equal.
    PropertyAccessFailed(String),
}

impl std::fmt::Display for EvalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnboundVariable(s) => write!(f, "unbound variable: {s}"),
            Self::ConstructorNotFound(s) => write!(f, "constructor not found: {s}"),
            Self::InvalidCaseTarget(s) => write!(f, "invalid case target: {s}"),
            Self::NotAFunction(s) => write!(f, "not a function: {s}"),
            Self::NotAPair(s) => write!(f, "not a pair: {s}"),
            Self::NotACorecord(s) => write!(f, "not a corecord: {s}"),
            Self::ObservationNotFound(s) => write!(f, "observation not found: {s}"),
            Self::ModeError(s) => write!(f, "mode error: {s}"),
            Self::NotImplemented(s) => write!(f, "not yet implemented: {s}"),
            Self::ComponentDispatchFailed {
                component_iri,
                message,
            } => write!(f, "component '{component_iri}' failed: {message}"),
            Self::UnitOverflow(s) => write!(f, "unit exponent out of range: {s}"),
            Self::RationalOverflow(s) => write!(f, "rational arithmetic overflow: {s}"),
            Self::PropertyAccessFailed(s) => write!(f, "property access failed: {s}"),
        }
    }
}

impl std::error::Error for EvalError {}

use crate::layer::Layer;
use crate::nbe::env::Rho;
use crate::nbe::term::{Constraint, Exp, Patt};
use crate::nbe::val::{Clos, Neut, Val};
use crate::ontology::iri::Iri;
use crate::program::trace::Trace;
use std::sync::Arc;

/// Evaluation context: the environment the evaluator reads, plus whatever
/// effect capability it was given.
///
/// **The environment is not part of the capability tier.** This was an enum —
/// `Pure` with nothing, `Effectful { layer, hooks }` — which filed chain access
/// under effects and left the type checker's `Pure` evaluator unable to resolve a
/// name. The two are independent: a pure evaluation needs `Γ_env` exactly as much
/// as an effectful one, and what `Effectful` adds is IO. So `env` is a field of
/// every context and `hooks` is the optional part (D76 §8 Phase B audit, the Q1
/// correction's second surface).
///
/// `hooks` is an [`EffectHooks`] implementation
/// ([`crate::institution::eval_hooks::InstitutionEngine`]) that the three
/// effectful expression forms delegate to; the capability tier (full IO vs.
/// check-time institution deciding) is a property of the hooks impl, not of this
/// type.
#[derive(Clone, Default)]
pub struct EvalCtx {
    env: crate::nbe::env_global::Env,
    hooks: Option<Arc<dyn EffectHooks>>,
}

impl EvalCtx {
    /// No environment, no effects — for a closed term with no global references.
    ///
    /// Prefer [`EvalCtx::in_env`] wherever an environment is in hand: a name this
    /// context cannot resolve evaluates to a neutral rather than an error, so an
    /// environment omitted by accident is silent.
    pub fn pure() -> Self {
        Self::default()
    }

    /// Effect-free evaluation in an environment. The type checker's context.
    pub fn in_env(env: crate::nbe::env_global::Env) -> Self {
        Self { env, hooks: None }
    }

    /// Construct an effectful context from a hooks implementation.
    pub fn effectful(layer: Option<Arc<Layer>>, hooks: Arc<dyn EffectHooks>) -> Self {
        Self {
            env: layer.map_or_else(
                crate::nbe::env_global::Env::empty,
                crate::nbe::env_global::Env::of,
            ),
            hooks: Some(hooks),
        }
    }

    /// The environment this context reads.
    pub fn env(&self) -> &crate::nbe::env_global::Env {
        &self.env
    }

    /// Layer for this evaluation context, if any. For consumers that still want
    /// the chain itself rather than the environment over it.
    pub fn layer(&self) -> Option<&Arc<Layer>> {
        self.env.layer()
    }

    /// Effect hooks for this context, if effectful.
    pub fn hooks(&self) -> Option<&Arc<dyn EffectHooks>> {
        self.hooks.as_ref()
    }
}

/// Evaluate an expression in an environment to produce a semantic value.
/// Pure mode — no IO, no layer access. Used by the type checker.
pub fn eval(exp: &Exp, rho: &Rho) -> Result<Val, EvalError> {
    eval_ctx(exp, rho, &EvalCtx::pure())
}

/// Evaluate in an environment, with no effects — the form most callers want.
///
/// `eval(exp, rho)` resolves no names: a `Const` it cannot look up stays a
/// neutral, silently. Reach for that only when the term is closed by
/// construction (D76 Phase B).
pub fn eval_env(exp: &Exp, rho: &Rho, env: &crate::nbe::env_global::Env) -> Result<Val, EvalError> {
    eval_ctx(exp, rho, &EvalCtx::in_env(env.clone()))
}

/// Evaluate an expression with a capability mode.
pub fn eval_ctx(exp: &Exp, rho: &Rho, ctx: &EvalCtx) -> Result<Val, EvalError> {
    eval_impl::<NoTrace>(exp, rho, ctx).map(|(v, ())| v)
}

/// Evaluate an expression with tracing.
///
/// Same evaluator as [`eval_ctx`] (`eval_impl` instantiated with
/// [`TreeTracer`] instead of [`NoTrace`]); additionally returns the
/// tree-structured provenance trace used to build ProgramTraces at the
/// IO run boundary (D6b §2). Pure subtrees carry `None`.
pub fn eval_traced(exp: &Exp, rho: &Rho, ctx: &EvalCtx) -> Result<(Val, Option<Trace>), EvalError> {
    eval_impl::<TreeTracer>(exp, rho, ctx)
}

/// The evaluator, generic over the tracing strategy `T`.
///
/// Every arm returns the value plus a `T::Node` describing the
/// provenance of its computation. With `T = NoTrace` the node is `()`
/// and the whole tracing dimension compiles away — this instantiation
/// is the type checker's hot path. With `T = TreeTracer` the nodes
/// form the D6b trace tree; structural arms combine their children's
/// nodes so nested effects are never dropped (F-5, NbE analysis §3.2).
pub(crate) fn eval_impl<T: Tracer>(
    exp: &Exp,
    rho: &Rho,
    ctx: &EvalCtx,
) -> Result<(Val, T::Node), EvalError> {
    // Shorthand for recursive calls in the same env/ctx.
    let ev = |e: &Exp| -> Result<(Val, T::Node), EvalError> { eval_impl::<T>(e, rho, ctx) };

    match exp {
        Exp::Sort(n) => Ok((Val::Sort(n.clone()), T::leaf())),
        Exp::One => Ok((Val::One, T::leaf())),
        Exp::Unit => Ok((Val::Unit, T::leaf())),

        // D49 — literals normalise to themselves; no
        // reduction, no neutral substructure.
        Exp::LitString(s) => Ok((Val::LitString(s.clone()), T::leaf())),
        Exp::LitInt(n) => Ok((Val::LitInt(*n), T::leaf())),
        Exp::LitFloat(f) => Ok((Val::LitFloat(*f), T::leaf())),
        Exp::LitBool(b) => Ok((Val::LitBool(*b), T::leaf())),
        Exp::LitRat(r) => Ok((Val::LitRat(r.clone()), T::leaf())),
        Exp::LitUnit(u) => Ok((Val::LitUnit(u.clone()), T::leaf())),

        Exp::Dec(d, e) => {
            // Branching on the *capability*, not on the environment (D76 Phase B):
            // effect-free evaluation is lazy via `UpDec`; an effectful one forces
            // the declaration so dispatch happens in the right context.
            match ctx.hooks() {
                None => {
                    // No effects: lazy evaluation via UpDec (standard
                    // EigenTT). No Let node — the value is not forced here.
                    eval_impl::<T>(e, &Rho::UpDec(Box::new(rho.clone()), d.clone()), ctx)
                }
                Some(_) => {
                    // Effectful: eagerly evaluate the declaration value
                    // so that effect dispatch happens in the correct context.
                    match d {
                        crate::nbe::term::Decl::Def(patt, _typ, body) => {
                            let (val, value_node) = eval_impl::<T>(body, rho, ctx)?;
                            let rho2 = rho.clone().extend(patt.clone(), val);
                            let (body_val, body_node) = eval_impl::<T>(e, &rho2, ctx)?;
                            Ok((body_val, T::let_node(patt, value_node, body_node)))
                        }
                        crate::nbe::term::Decl::Drec(patt, _typ, body) => {
                            // Recursive: evaluate in extended env
                            let rho_ext = Rho::UpDec(Box::new(rho.clone()), d.clone());
                            let (val, value_node) = eval_impl::<T>(body, &rho_ext, ctx)?;
                            let rho2 = rho.clone().extend(patt.clone(), val);
                            let (body_val, body_node) = eval_impl::<T>(e, &rho2, ctx)?;
                            Ok((body_val, T::let_node(patt, value_node, body_node)))
                        }
                    }
                }
            }
        }

        Exp::Lam(p, e) => Ok((
            Val::Lam(Clos::in_env(
                p.clone(),
                (**e).clone(),
                rho.clone(),
                ctx.env().clone(),
            )),
            T::leaf(),
        )),

        Exp::Pi(p, a, b) => {
            let (a_val, a_node) = ev(a)?;
            Ok((
                Val::Pi(
                    Box::new(a_val),
                    Clos::in_env(p.clone(), (**b).clone(), rho.clone(), ctx.env().clone()),
                ),
                a_node,
            ))
        }

        // D78 §1 — a record type is inert at evaluation, like `Data`: the field
        // list plus the environment its types are read in. Field types are
        // evaluated lazily, as the telescope is walked, because field `i`'s type
        // may mention any earlier binder.
        // D76 Phase B1 — a named reference to a chain-resident declaration.
        //
        // Resolves through the environment when there is one, and otherwise
        // stays a neutral. That is the Q1 correction (D76 §1) in the one place
        // it bites: an inductive reference must reach its declaration for
        // `iota_reduce` to have `decl.ctors`, so evaluation is a consumer of the
        // environment and not exempt from it.
        //
        // Without an environment this is inert rather than an error — the same
        // treatment `EigonClass` and `EigonAxiom` get, and what lets a
        // declaration's own constructor types mention it before it is committed.
        Exp::Const(iri, levels) => {
            // Through the context's OWN environment. This rebuilt one from
            // `ctx.layer()`, which discards everything the environment knows that a
            // layer does not — the intrinsic declarations, and any declaration in
            // progress (`Env::declaring`). A name it could not find degrades to a
            // neutral, so the loss was silent: `Nat.zero` inferred as
            // `Nt(Const(Nat))` instead of its inductive type.
            let resolved = match ctx.env().lookup(iri) {
                crate::nbe::env_global::Global::Inductive(decl) => {
                    // **Universe instantiation** (D76 Phase E2). The
                    // reference's level arguments replace the declaration's
                    // `uparams`, by position. Both empty is every shipped
                    // declaration, and `instantiate_levels` returns the declaration
                    // untouched in that case.
                    //
                    // An arity mismatch is left to `check`, which can name the
                    // reference; silently padding here would make `List.{}` and
                    // `List.{0}` the same value and lose the distinction the slot
                    // exists for (`nbe::positivity::level_slot`).
                    let decl = if decl.uparams.len() == levels.len() && !levels.is_empty() {
                        std::sync::Arc::new(decl.instantiate_levels(levels))
                    } else {
                        decl
                    };
                    Some(Val::InductiveType {
                        decl,
                        params: Vec::new(),
                        indices: Vec::new(),
                    })
                }
                crate::nbe::env_global::Global::Definition(v) => Some(v),
                // **A rigid name has ONE value form.** An axiom — or a definition
                // its author flagged opaque, which `lookup` classifies as one —
                // is `Neut::EigonAxiom`, the form `Exp::EigonAxiom` already
                // evaluates to. Falling through to `Neut::Const` below would mint
                // a *second* neutral meaning "rigid name, compare by IRI", and the
                // two do not compare equal: they read back as `EigonAxiom(x)` and
                // `Const(x, [])`. Which one a term got would then depend on
                // whether it reached the kernel through `resolve_const_ref` (which
                // emits `EigonAxiom`) or named the same thing as a `Const`.
                // Found by D76 Phase D's audit; two forms for one thing is the
                // stub's own failure mode.
                crate::nbe::env_global::Global::Axiom => {
                    Some(Val::Nt(crate::nbe::val::Neut::EigonAxiom(iri.clone())))
                }
                crate::nbe::env_global::Global::Constraint(_)
                | crate::nbe::env_global::Global::Absent => None,
            };
            Ok((
                resolved.unwrap_or_else(|| {
                    Val::Nt(crate::nbe::val::Neut::Const(iri.clone(), levels.clone()))
                }),
                T::leaf(),
            ))
        }

        Exp::Record(fields) => Ok((Val::Record(fields.clone(), rho.clone()), T::leaf())),

        // D78 §3 — `Refine(R, ∅)` degenerates to `R`, so the empty set has one
        // representation rather than two.
        Exp::Refine(carrier, classes) => {
            let (r, node) = ev(carrier)?;
            if classes.is_empty() {
                Ok((r, node))
            } else {
                Ok((Val::Refine(Box::new(r), classes.clone()), node))
            }
        }

        Exp::Sig(p, a, b) => {
            let (a_val, a_node) = ev(a)?;
            Ok((
                Val::Sig(
                    Box::new(a_val),
                    Clos::in_env(p.clone(), (**b).clone(), rho.clone(), ctx.env().clone()),
                ),
                a_node,
            ))
        }

        Exp::Fst(e) => {
            let (v, node) = ev(e)?;
            Ok((v.vfst()?, node))
        }
        Exp::Snd(e) => {
            let (v, node) = ev(e)?;
            Ok((v.vsnd()?, node))
        }

        Exp::App(e1, e2) => {
            // In effectful mode, intercept component-call-shaped
            // applications: when the LHS is a Var naming a registered
            // Component, dispatch through the effect hooks. A component
            // call evaluates its argument first (then dispatches); an
            // ordinary application evaluates the function first — the
            // `is_component` predicate lets us pick the branch before
            // evaluating either side, preserving evaluation order.
            // Institution capabilities don't appear here — programs
            // reach institutions only via `Exp::InstitutionInvoke`
            // (comorphisms) and `Exp::NativeDecide` (Decidable
            // QueryClasses).
            if let (Some(hooks), Exp::Var(name)) = (ctx.hooks(), e1.as_ref()) {
                if hooks.is_component(name) {
                    let (arg_val, arg_node) = ev(e2)?;
                    let (val, comp_trace) = hooks.dispatch_component(name, &arg_val)?;
                    let node = T::combine(vec![arg_node, T::component(comp_trace)]);
                    return Ok((val, node));
                }
                // Not registered. The `Exp::Var` arm below yields a neutral rather than
                // an error for an unbound name in effectful mode, and its reason is this
                // interception — "unbound variables may be component IRIs that will be
                // intercepted at the App level". The interception did not happen, so the
                // name is a component IRI naming no component, and letting it through
                // produces `Nt(App(Gen(_, iri), arg))`: a stuck neutral that flows into
                // downstream `Construct` fields and commits with a `ProgramTrace` over a
                // step that never ran. A certificate discharging `derived(output, P)`
                // against that trace earns its grade from nothing.
                //
                // Gated on the name being unbound, so an ordinary lambda-bound function
                // in head position is untouched.
                if rho.get(name).is_err() {
                    return Err(EvalError::ComponentDispatchFailed {
                        component_iri: name.clone(),
                        message: "component is not registered — it is in neither the \
                                  builtin registry nor the remote set, and the name is \
                                  not bound in the environment"
                            .to_string(),
                    });
                }
            }
            let (f_val, f_node) = ev(e1)?;
            let (arg_val, arg_node) = ev(e2)?;
            let (result, app_node) = f_val.app_impl::<T>(arg_val, arg_node, ctx)?;
            Ok((result, T::combine(vec![f_node, app_node])))
        }

        // Type annotations are runtime-erased: `⟦(e : T)⟧ = ⟦e⟧`. (The
        // annotation only matters to `check_infer` — see check.rs.)
        Exp::Ann(e, _t) => ev(e),

        Exp::Var(x) => match rho.get(x) {
            Ok(val) => Ok((val, T::leaf())),
            Err(e) => match ctx.hooks() {
                None => Err(EvalError::UnboundVariable(e)),
                Some(_) => {
                    // Effectful: unbound variables may be component IRIs
                    // that will be intercepted at the App level.
                    Ok((Val::Nt(Neut::Gen(usize::MAX, x.clone())), T::leaf()))
                }
            },
        },

        Exp::Pair(e1, e2) => {
            let (v1, n1) = ev(e1)?;
            let (v2, n2) = ev(e2)?;
            Ok((
                Val::Pair(Box::new(v1), Box::new(v2)),
                T::combine(vec![n1, n2]),
            ))
        }

        Exp::Con(c, e) => {
            let (v, node) = ev(e)?;
            Ok((Val::Con(c.clone(), Box::new(v)), node))
        }

        Exp::Data(summands) => Ok((
            Val::Data(
                summands
                    .iter()
                    .map(|s| (s.name.clone(), s.typ.clone()))
                    .collect(),
                rho.clone(),
            ),
            T::leaf(),
        )),

        Exp::Case(branches) => Ok((
            Val::Fun(
                branches
                    .iter()
                    .map(|b| (b.name.clone(), b.body.clone()))
                    .collect(),
                rho.clone(),
            ),
            T::leaf(),
        )),

        // Sugar: A → B = Π _ : A. B  (direct construction, Phase 10c)
        Exp::Arrow(a, b) => {
            let (a_val, a_node) = ev(a)?;
            Ok((
                Val::Pi(
                    Box::new(a_val),
                    Clos::in_env(Patt::Unit, (**b).clone(), rho.clone(), ctx.env().clone()),
                ),
                a_node,
            ))
        }
        // Sugar: A × B = Σ _ : A. B  (direct construction, Phase 10c)
        Exp::Times(a, b) => {
            let (a_val, a_node) = ev(a)?;
            Ok((
                Val::Sig(
                    Box::new(a_val),
                    Clos::in_env(Patt::Unit, (**b).clone(), rho.clone(), ctx.env().clone()),
                ),
                a_node,
            ))
        }

        // Identity type
        Exp::Id(a, x, y) => {
            let (a_val, an) = ev(a)?;
            let (x_val, xn) = ev(x)?;
            let (y_val, yn) = ev(y)?;
            Ok((
                Val::Id(Box::new(a_val), Box::new(x_val), Box::new(y_val)),
                T::combine(vec![an, xn, yn]),
            ))
        }
        Exp::Refl(a) => {
            let (v, node) = ev(a)?;
            Ok((Val::Refl(Box::new(v)), node))
        }
        Exp::IdJ(args) => {
            let [_a, _c, d, _x, _y, p] = args.as_ref();
            let (p_val, p_node) = ev(p)?;
            match p_val {
                Val::Refl(a_val) => {
                    let (d_val, d_node) = ev(d)?;
                    let (result, app_node) = d_val.app_impl::<T>(*a_val, T::leaf(), ctx)?;
                    Ok((result, T::combine(vec![p_node, d_node, app_node])))
                }
                Val::Nt(n) => {
                    // Blocked on a neutral proof: a normal form that keeps every argument, so
                    // readback reconstructs the J (D99 §10).
                    let [a, c, d, x, y, _] = args.as_ref();
                    let (a_val, a_node) = ev(a)?;
                    let (c_val, c_node) = ev(c)?;
                    let (d_val, d_node) = ev(d)?;
                    let (x_val, x_node) = ev(x)?;
                    let (y_val, y_node) = ev(y)?;
                    Ok((
                        Val::Nt(Neut::IdJ(
                            Box::new([a_val, c_val, d_val, x_val, y_val]),
                            Box::new(n),
                        )),
                        T::combine(vec![p_node, a_node, c_node, d_node, x_node, y_node]),
                    ))
                }
                _ => {
                    // Stuck — proof argument is neither Refl nor neutral.
                    // Return a stuck neutral rather than panicking (Phase 10c).
                    Ok((
                        Val::Nt(Neut::Gen(usize::MAX, "__j_stuck".to_string())),
                        p_node,
                    ))
                }
            }
        }

        // Cross-institution translation via declared comorphism.
        //
        // D14 §9.3 four-step pipeline: resolve the Comorphism resource
        // in the InstitutionIndex, extract a typed payload via the
        // source institution's ExportFormat procedure, apply the
        // transformation Component, reify a target-class resource via
        // the target institution's ImportFormat procedure. The
        // post-translation validation invariant (D14 §9.3 step 5)
        // runs as part of [`try_institution_invoke`].
        //
        // When the evaluator has no institution backing attached (bare Pure
        // mode used during type-check / conversion), the call reduces
        // to a passthrough neutral so the conversion checker can
        // compare two `InstitutionInvoke`s structurally. When the
        // backing IS attached but the comorphism cannot be resolved,
        // the dispatch surfaces a typed error.
        Exp::InstitutionInvoke {
            comorphism_iri,
            source,
        } => {
            let (source_val, source_node) = ev(source)?;
            // No effect hooks (Pure), or hooks with no institution
            // backing → passthrough neutral so the conversion checker
            // can compare two `InstitutionInvoke`s structurally.
            let passthrough = || {
                Val::Nt(Neut::Gen(
                    usize::MAX,
                    format!("__institution_invoke_no_registry:{comorphism_iri}"),
                ))
            };
            match ctx.hooks() {
                None => Ok((passthrough(), source_node)),
                Some(hooks) => match hooks.institution_invoke(comorphism_iri, &source_val)? {
                    Some(translated) => {
                        let node = T::comorphism(comorphism_iri, source_node, &translated);
                        Ok((translated, node))
                    }
                    None => Ok((passthrough(), source_node)),
                },
            }
        }

        // Native constraint checking. Structural constraints reduce in
        // the pure core (available in any mode); institution-bound ones
        // dispatch through the effect hooks (Undecidable without them).
        Exp::NativeDecide(constraint, val) => {
            let (v, node) = ev(val)?;
            let decision = match constraint {
                Constraint::Institution { .. } => match ctx.hooks() {
                    Some(hooks) => hooks.decide_institution(constraint, &v, rho, ctx)?,
                    None => Decision::Undecidable,
                },
                structural => decide_structural(structural, &v),
            };
            let result = match decision {
                Decision::Holds => Val::Refl(Box::new(v)),
                Decision::Fails => {
                    Val::Nt(Neut::Gen(usize::MAX, "__constraint_failed".to_string()))
                }
                Decision::Undecidable => Val::Nt(Neut::Gen(
                    usize::MAX,
                    "__constraint_undecidable".to_string(),
                )),
            };
            Ok((result, node))
        }

        // Literal apartness (D99 §10): a proof of `Id(A, x, y) -> logic:False`, with no
        // reduction rule. Whether `x` and `y` ARE apart is the type rule's question, not this one.
        Exp::Apart(a, x, y) => {
            let (a_val, an) = ev(a)?;
            let (x_val, xn) = ev(x)?;
            let (y_val, yn) = ev(y)?;
            Ok((
                Val::Nt(Neut::Apart(
                    Box::new(a_val),
                    Box::new(x_val),
                    Box::new(y_val),
                )),
                T::combine(vec![an, xn, yn]),
            ))
        }

        // Template literal — evaluate type expressions for each reference
        Exp::Template(s, refs) => {
            let mut resolved = Vec::new();
            let mut nodes = Vec::new();
            for (iri, typ) in refs {
                let (v, node) = ev(typ)?;
                resolved.push((iri.clone(), v));
                nodes.push(node);
            }
            Ok((Val::TemplateVal(s.clone(), resolved), T::combine(nodes)))
        }

        // Eigenius extensions
        Exp::EigonClass(iri) => Ok((Val::EigonClass(iri.clone()), T::leaf())),
        // Axiom references evaluate to a neutral spine head — the
        // existing `Neut::App` machinery then handles applications
        // (`stats:lt(a, b)` → `Val::Nt(Neut::App(Neut::App(Neut::EigonAxiom(lt), a), b))`).
        Exp::EigonAxiom(iri) => Ok((
            Val::Nt(crate::nbe::val::Neut::EigonAxiom(iri.clone())),
            T::leaf(),
        )),
        // D87 §4.2 — a reference to an externally checked proof. Nothing to reduce, so it is its
        // own neutral head. It never reaches here through a judgement, because `check_infer`
        // refuses it before evaluation; eval is total, so the arm exists.
        Exp::Checked(iri) => Ok((
            Val::Nt(crate::nbe::val::Neut::Checked(iri.clone())),
            T::leaf(),
        )),
        Exp::EigonPrimitive(p) => Ok((Val::EigonPrimitive(*p), T::leaf())),
        Exp::EigonResource(r) => Ok((Val::ResourceVal(r.clone()), T::leaf())),

        Exp::PropAccess(e, prop) => {
            let (v, source_node) = ev(e)?;
            let layer_ref = ctx.layer().map(|l| l.as_ref());
            match v {
                Val::ResourceVal(r) => {
                    // Direct property access on a known resource.
                    //
                    // Whether a string value is a reference is decided by the property's declared
                    // `core:data_type`, not by whether the text starts with `urn:`. With no layer
                    // there is no declaration to read, and the strict answer is text.
                    let role = layer_ref.map_or(StringRole::Text, |l| string_role_of(l, prop));
                    let val = r.get(prop).ok_or_else(|| {
                        EvalError::PropertyAccessFailed(format!(
                            "property '{prop}' not found on resource {:?}",
                            r.id()
                        ))
                    })?;
                    let result = resource_value_to_val_in(val, role, layer_ref);
                    Ok((result, T::project(source_node, prop)))
                }
                Val::EigonClass(ref iri) => {
                    let layer = layer_ref.ok_or_else(|| {
                        EvalError::PropertyAccessFailed(format!(
                            "cannot project '{prop}' from reference '{iri}' without a chain layer"
                        ))
                    })?;
                    let r = layer.resolve(iri).ok_or_else(|| {
                        EvalError::PropertyAccessFailed(format!(
                            "referenced resource '{iri}' could not be resolved for property '{prop}'"
                        ))
                    })?;
                    if !marshal::is_individual_resource(&r) {
                        return Err(EvalError::PropertyAccessFailed(format!(
                            "'{iri}' is not a term-level resource instance; cannot project '{prop}'"
                        )));
                    }
                    let role = string_role_of(layer, prop);
                    let val = r.get(prop).ok_or_else(|| {
                        EvalError::PropertyAccessFailed(format!(
                            "property '{prop}' not found on referenced resource '{iri}'"
                        ))
                    })?;
                    let result = resource_value_to_val_in(val, role, Some(layer));
                    Ok((result, T::project(source_node, prop)))
                }
                Val::Nt(n) => Ok((
                    Val::Nt(Neut::PropAccess(Box::new(n), prop.clone())),
                    T::project(source_node, prop),
                )),
                other => Err(EvalError::PropertyAccessFailed(format!(
                    "cannot project '{prop}' from non-resource value {other:?}"
                ))),
            }
        }

        Exp::Construct(class_iri, fields) => {
            use crate::ontology::resource::{Resource, Value};
            let mut r = Resource::new_embedded();
            r.set(
                Iri::parse("urn:eigenius:core:is_a").unwrap(),
                Value::Array(vec![Value::iri(class_iri)]),
            );
            let mut field_nodes = Vec::with_capacity(fields.len());
            for (prop_iri, expr) in fields {
                let (val, node) = ev(expr)?;
                let rval = val_to_resource_value(&val);
                r.set(prop_iri.clone(), rval);
                field_nodes.push((prop_iri.clone(), node));
            }
            Ok((Val::ResourceVal(Box::new(r)), T::construct(field_nodes)))
        }

        // Map/Reduce (Phase 11a)
        Exp::Map(f, coll) => {
            let (f_val, f_node) = ev(f)?;
            let (coll_val, coll_node) = ev(coll)?;
            let (result, map_node) = eval_map_impl::<T>(f_val, coll_val, ctx)?;
            Ok((result, T::combine(vec![f_node, coll_node, map_node])))
        }
        Exp::Reduce(f, init, coll) => {
            let (f_val, f_node) = ev(f)?;
            let (acc, init_node) = ev(init)?;
            let (coll_val, coll_node) = ev(coll)?;
            let (result, reduce_node) = eval_reduce_impl::<T>(f_val, acc, coll_val, ctx)?;
            Ok((
                result,
                T::combine(vec![f_node, init_node, coll_node, reduce_node]),
            ))
        }

        // Inductive types (Phase 11b, D19; D48 adds indices)
        // Step 1 lands the AST and value shells; Step 2 will add iota
        // reduction for the recursor. Pre-D48 callers always have
        // `indices: Vec::new()` (non-indexed default).
        // D76 Phase B — `Exp::Inductive` and `Exp::InductiveType` are gone. A
        // reference evaluates through the `Const` arm above, which resolves it in
        // `Γ_env`; its arguments fold on one at a time through `App`, whose
        // `Val::InductiveType` case in `Val::app_impl` performs the
        // `params ++ indices` split this arm did in one step.
        Exp::InductiveCtor(iri, ctor_name, args) => {
            let mut vals = Vec::with_capacity(args.len());
            let mut nodes = Vec::with_capacity(args.len());
            for a in args {
                let (v, n) = ev(a)?;
                vals.push(v);
                nodes.push(n);
            }
            // D76 Phase B: the value names its inductive too, so there is nothing
            // to resolve here and evaluation stays total. Holding the declaration
            // made this a lookup, which fails without an environment — and readback
            // applies closures with none, deliberately, since it must not unfold.
            Ok((
                Val::InductiveVal {
                    iri: iri.clone(),
                    ctor_name: ctor_name.clone(),
                    args: vals,
                },
                T::combine(nodes),
            ))
        }
        Exp::InductiveRec {
            iri,
            motive,
            minors,
            major,
        } => {
            let decl = match ctx.env().lookup(iri) {
                crate::nbe::env_global::Global::Inductive(d) => d,
                _ => {
                    return Err(EvalError::InvalidCaseTarget(format!(
                        "recursor on `{iri}`, which this environment does not \
                         declare as an inductive"
                    )))
                }
            };
            let decl = &decl;
            let (motive_val, motive_node) = ev(motive)?;
            let mut minor_vals = Vec::with_capacity(minors.len());
            let mut nodes = vec![motive_node];
            for m in minors {
                let (v, n) = ev(m)?;
                minor_vals.push(v);
                nodes.push(n);
            }
            let (major_val, major_node) = ev(major)?;
            nodes.push(major_node);
            match major_val {
                Val::Nt(n) => Ok((
                    Val::Nt(Neut::NtRec {
                        decl: decl.clone(),
                        motive: Box::new(motive_val),
                        minors: minor_vals,
                        major: Box::new(n),
                    }),
                    T::combine(nodes),
                )),
                Val::InductiveVal {
                    ctor_name, args, ..
                } => {
                    let (result, iota_node) = iota_reduce_impl::<T>(
                        decl,
                        &motive_val,
                        &minor_vals,
                        &ctor_name,
                        &args,
                        ctx,
                    )?;
                    nodes.push(iota_node);
                    Ok((result, T::combine(nodes)))
                }
                other => Err(EvalError::InvalidCaseTarget(format!(
                    "InductiveRec: expected inductive value, got {other:?}"
                ))),
            }
        }

        // Pattern-match elimination (Phase 11b step 12, D19 §10).
        // Motive-free: dispatches on a constructor scrutinee directly to
        // the matching arm, binding the constructor's arguments to the
        // arm's binding patterns. IHs from the recursor are deliberately
        // not exposed to user code (a future "IH-aware match" extension
        // would expose them).
        Exp::Match { scrutinee, arms } => {
            let (scrutinee_val, scrutinee_node) = ev(scrutinee)?;
            match scrutinee_val {
                Val::InductiveVal {
                    ctor_name, args, ..
                } => {
                    let (result, body_node) =
                        match_dispatch::<T>(arms, &ctor_name, &args, rho, ctx)?;
                    Ok((result, T::case(scrutinee_node, &ctor_name, body_node)))
                }
                Val::Nt(n) => Ok((
                    Val::Nt(Neut::NtMatch {
                        scrutinee: Box::new(n),
                        arms: arms.clone(),
                        env: rho.clone(),
                    }),
                    scrutinee_node,
                )),
                other => Err(EvalError::InvalidCaseTarget(format!(
                    "Match: expected inductive value, got {other:?}"
                ))),
            }
        }
    }
}

/// Dispatch a constructor-shaped scrutinee to the matching arm's body.
///
/// Locates the arm whose `ctor_name` matches, binds each constructor
/// argument to the corresponding arm binding pattern, and evaluates
/// the body in the extended environment.
///
/// Mismatch between the constructor's arity and the arm's binding
/// count is a build-time invariant violation (the type checker should
/// have caught it), so we surface a clear runtime error rather than
/// silently truncate.
fn match_dispatch<T: Tracer>(
    arms: &[crate::nbe::term::MatchArm],
    ctor_name: &str,
    args: &[Val],
    rho: &Rho,
    ctx: &EvalCtx,
) -> Result<(Val, T::Node), EvalError> {
    let arm = arms
        .iter()
        .find(|a| a.ctor_name == ctor_name)
        .ok_or_else(|| {
            EvalError::InvalidCaseTarget(format!(
                "Match: no arm for constructor `{ctor_name}` (non-exhaustive — this should \
             have been caught at type-check time)"
            ))
        })?;
    if arm.bindings.len() != args.len() {
        return Err(EvalError::InvalidCaseTarget(format!(
            "Match arm `{ctor_name}` expects {} bindings, got {} args (this should have \
             been caught at type-check time)",
            arm.bindings.len(),
            args.len()
        )));
    }
    let mut env = rho.clone();
    for (patt, val) in arm.bindings.iter().zip(args.iter()) {
        env = env.extend(patt.clone(), val.clone());
    }
    eval_impl::<T>(&arm.body, &env, ctx)
}

/// Whether two values are DISTINCT canonical literals — the side condition of `Exp::Apart`
/// (D99 §10), so the soundness of that rule rests on this function.
///
/// True only for two literals of one carrier whose canonical forms differ: strings, integers,
/// booleans, exact rationals (canonical by construction, D94) and units (canonical by
/// construction, D93). Everything else is `false`, which refuses the proof rather than admitting
/// it:
///
/// - **floats** — `NaN != NaN` and `0.0 == -0.0`, so `!=` on `f64` is not apartness;
/// - **resources and classes** — two IRIs may name one thing, and nothing assumes unique names;
///   two resources are apart through a field (`PropAccess`), never by their names;
/// - **neutrals and anything structured** — not yet a value, or not a literal.
pub fn literals_apart(x: &Val, y: &Val) -> bool {
    match (x, y) {
        (Val::LitString(a), Val::LitString(b)) => a != b,
        (Val::LitInt(a), Val::LitInt(b)) => a != b,
        (Val::LitBool(a), Val::LitBool(b)) => a != b,
        (Val::LitRat(a), Val::LitRat(b)) => a != b,
        (Val::LitUnit(a), Val::LitUnit(b)) => a != b,
        _ => false,
    }
}

/// Extract the payload value from a single-property wrapper resource.
///
/// The wrapper is keyed on the type IRI and is built by
/// [`crate::nbe::eval::literal_as_resource`] at the IO and component boundaries, and by
/// components that return a single-value Resource (Lean's `extract_typed`). It is NOT
/// built by `resource_value_to_val` any more: that direction used to produce one for all
/// four literal kinds, and strings were the last to stop.
/// Multi-property resources fall back to the first value.
fn resource_payload(
    r: &crate::ontology::resource::Resource,
) -> Option<&crate::ontology::resource::Value> {
    r.properties().values().next()
}

/// Decide a structural (kernel-hardcoded) constraint against a value,
/// three-valued. Pure — available in any evaluation mode, so
/// `NativeDecide` reduces in `Pure` context too. `Constraint::Institution`
/// is dispatched through the effect hooks instead and never reaches here.
fn decide_structural(constraint: &Constraint, val: &Val) -> Decision {
    let dec = |b: bool| {
        if b {
            Decision::Holds
        } else {
            Decision::Fails
        }
    };
    let as_int = |v: &Val| match v {
        Val::ResourceVal(r) => resource_payload(r).and_then(|x| x.as_integer()),
        // An integer property value now marshals to
        // `Val::LitInt`, not to an empty `ResourceVal` whose payload was
        // `None`, so `MinValue` / `MaxValue` can decide at all.
        Val::LitInt(n) => Some(*n),
        _ => None,
    };
    let as_str = |v: &Val| match v {
        Val::ResourceVal(r) => resource_payload(r).and_then(|x| x.as_str().map(str::to_owned)),
        Val::LitString(s) => Some(s.clone()),
        _ => None,
    };
    match constraint {
        Constraint::MinValue(min) => dec(as_int(val).is_some_and(|n| n >= *min)),
        Constraint::MaxValue(max) => dec(as_int(val).is_some_and(|n| n <= *max)),
        Constraint::MinLength(min) => dec(as_str(val).is_some_and(|s| s.len() as i64 >= *min)),
        Constraint::MaxLength(max) => dec(as_str(val).is_some_and(|s| s.len() as i64 <= *max)),
        Constraint::Pattern(pattern) => dec(as_str(val).is_some_and(|s| {
            let full = format!("^(?:{pattern})$");
            regex::Regex::new(&full).is_ok_and(|re| re.is_match(&s))
        })),
        Constraint::Format(fmt) => dec(as_str(val).is_some_and(|s| match fmt.as_str() {
            "date" => s.len() == 10 && s.chars().nth(4) == Some('-'),
            "uuid" => s.len() == 36 && s.chars().filter(|c| *c == '-').count() == 4,
            _ => true,
        })),
        // Dispatched through the hooks, not here.
        Constraint::Institution { .. } => Decision::Undecidable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nbe::term::PrimitiveType;

    #[test]
    fn eval_set() -> Result<(), EvalError> {
        let v = eval(&Exp::sort(1), &Rho::Nil)?;
        assert!(matches!(&v, Val::Sort(l) if l.is_nat(1)));
        Ok(())
    }

    /// D94 — canonical form is what makes rationals comparable structurally: `1/2` and `50/100`
    /// are one value, so they are not apart, while `1/2` and `1/3` are.
    #[test]
    fn equal_rationals_are_not_apart_however_written() -> Result<(), EvalError> {
        let rat = |n: i64, d: i64| {
            Exp::LitRat(crate::numeric::Rational::new(n.into(), d.into()).expect("admissible"))
        };
        let half = eval(&rat(1, 2), &Rho::Nil)?;
        let also_half = eval(&rat(50, 100), &Rho::Nil)?;
        let third = eval(&rat(1, 3), &Rho::Nil)?;
        assert!(!literals_apart(&half, &also_half));
        assert!(literals_apart(&half, &third));
        Ok(())
    }

    /// D93 — `units::Unit` canonicalises on construction, so `m·s⁻¹·m` and `m²·s⁻¹` are one
    /// value and must not be apart; `m·s⁻¹·m` and `m` are.
    #[test]
    fn equal_units_are_not_apart_however_written() -> Result<(), EvalError> {
        use crate::units::{BaseDimension, Exponent, Unit};
        let m = Unit::base(BaseDimension::Length);
        let s_ = Unit::base(BaseDimension::Time);

        // `m · s⁻¹ · m` against `m² · s⁻¹`.
        let long = m.mul(&s_.recip().unwrap()).unwrap().mul(&m).unwrap();
        let short = m
            .pow(Exponent::integer(2))
            .unwrap()
            .mul(&s_.recip().unwrap())
            .unwrap();

        let a = eval(&Exp::LitUnit(long), &Rho::Nil)?;
        let b = eval(&Exp::LitUnit(short), &Rho::Nil)?;
        let c = eval(&Exp::LitUnit(m.clone()), &Rho::Nil)?;
        assert!(!literals_apart(&a, &b));
        assert!(literals_apart(&a, &c));
        Ok(())
    }

    /// A literal normalises to itself: no reduction, no neutral substructure.
    #[test]
    fn a_rational_literal_normalises_to_itself() -> Result<(), EvalError> {
        let r = crate::numeric::Rational::new(1.into(), 2.into()).unwrap();
        let v = eval(&Exp::LitRat(r.clone()), &Rho::Nil)?;
        assert!(matches!(&v, Val::LitRat(got) if got == &r));
        Ok(())
    }

    #[test]
    fn eval_unit() -> Result<(), EvalError> {
        let v = eval(&Exp::Unit, &Rho::Nil)?;
        assert!(matches!(v, Val::Unit));
        Ok(())
    }

    #[test]
    fn eval_one() -> Result<(), EvalError> {
        let v = eval(&Exp::One, &Rho::Nil)?;
        assert!(matches!(v, Val::One));
        Ok(())
    }

    #[test]
    fn eval_var() -> Result<(), EvalError> {
        let rho = Rho::Nil.extend(Patt::Var("x".to_string()), Val::Unit);
        let v = eval(&Exp::Var("x".to_string()), &rho)?;
        assert!(matches!(v, Val::Unit));
        Ok(())
    }

    #[test]
    fn eval_pair() -> Result<(), EvalError> {
        let v = eval(
            &Exp::Pair(Arc::new(Exp::Unit), Arc::new(Exp::sort(1))),
            &Rho::Nil,
        )?;
        assert!(matches!(v, Val::Pair(_, _)));
        Ok(())
    }

    #[test]
    fn eval_fst() -> Result<(), EvalError> {
        let v = eval(
            &Exp::Fst(Arc::new(Exp::Pair(
                Arc::new(Exp::Unit),
                Arc::new(Exp::sort(1)),
            ))),
            &Rho::Nil,
        )?;
        assert!(matches!(v, Val::Unit));
        Ok(())
    }

    #[test]
    fn eval_snd() -> Result<(), EvalError> {
        let v = eval(
            &Exp::Snd(Arc::new(Exp::Pair(
                Arc::new(Exp::Unit),
                Arc::new(Exp::sort(1)),
            ))),
            &Rho::Nil,
        )?;
        assert!(matches!(&v, Val::Sort(l) if l.is_nat(1)));
        Ok(())
    }

    #[test]
    fn eval_lambda_app() -> Result<(), EvalError> {
        // (λx. x) () = ()
        let lam = Exp::Lam(
            Patt::Var("x".to_string()),
            Arc::new(Exp::Var("x".to_string())),
        );
        let v = eval(&Exp::App(Arc::new(lam), Arc::new(Exp::Unit)), &Rho::Nil)?;
        assert!(matches!(v, Val::Unit));
        Ok(())
    }

    #[test]
    fn eval_constructor() -> Result<(), EvalError> {
        let v = eval(&Exp::Con("ok".to_string(), Arc::new(Exp::Unit)), &Rho::Nil)?;
        assert!(matches!(v, Val::Con(ref c, _) if c == "ok"));
        Ok(())
    }

    #[test]
    fn eval_let() -> Result<(), EvalError> {
        // let x : 1 = (); x
        let d = crate::nbe::term::Decl::Def(
            Patt::Var("x".to_string()),
            Arc::new(Exp::One),
            Arc::new(Exp::Unit),
        );
        let v = eval(&Exp::Dec(d, Arc::new(Exp::Var("x".to_string()))), &Rho::Nil)?;
        assert!(matches!(v, Val::Unit));
        Ok(())
    }

    #[test]
    fn eval_neutral_var() -> Result<(), EvalError> {
        // An unbound variable in the environment produces a neutral
        let rho = Rho::Nil.extend(
            Patt::Var("x".to_string()),
            Val::Nt(Neut::Gen(0, "x".to_string())),
        );
        let v = eval(&Exp::Var("x".to_string()), &rho)?;
        assert!(matches!(v, Val::Nt(Neut::Gen(0, _))));
        Ok(())
    }

    #[test]
    fn eval_neutral_app() -> Result<(), EvalError> {
        // f x where f is neutral — produces neutral application
        let rho = Rho::Nil
            .extend(
                Patt::Var("f".to_string()),
                Val::Nt(Neut::Gen(0, "f".to_string())),
            )
            .extend(Patt::Var("x".to_string()), Val::Unit);
        let v = eval(
            &Exp::App(
                Arc::new(Exp::Var("f".to_string())),
                Arc::new(Exp::Var("x".to_string())),
            ),
            &rho,
        )?;
        assert!(matches!(v, Val::Nt(Neut::App(_, _))));
        Ok(())
    }

    #[test]
    fn eval_eigon_primitive() -> Result<(), EvalError> {
        let v = eval(&Exp::EigonPrimitive(PrimitiveType::String), &Rho::Nil)?;
        assert!(matches!(v, Val::EigonPrimitive(PrimitiveType::String)));
        Ok(())
    }

    // --- eval_traced tests (Phase 10b) ---

    use crate::ontology::iri::Iri;
    use crate::ontology::resource::{Resource, Value};
    use crate::program::component::ComponentRegistry;
    use crate::program::trace::Trace;

    /// Build a minimal IO evaluation context for traced tests.
    fn io_ctx() -> EvalCtx {
        let layer = std::sync::Arc::new(
            crate::layer::LayerBuilder::new("empty", None)
                .build(crate::layer::LayerStorage::in_memory()),
        );
        let engine = crate::institution::eval_hooks::InstitutionEngine::for_io(
            std::sync::Arc::clone(&layer),
            std::sync::Arc::new(ComponentRegistry::default()),
            None,
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            None,
            None,
            None,
        );
        EvalCtx::effectful(Some(layer), std::sync::Arc::new(engine))
    }

    #[test]
    fn eval_traced_let_produces_trace() -> Result<(), EvalError> {
        // let x : 1 = resource.prop; x
        // The inner PropAccess should produce a Trace::Project,
        // and the Let should produce a Trace::Let wrapping it.
        let ctx = io_ctx();

        let mut r = Resource::new_embedded();
        r.set(
            Iri::parse("urn:eigenius:test:name").unwrap(),
            Value::String("Alice".into()),
        );

        let rho = Rho::Nil.extend(Patt::Var("r".to_string()), Val::ResourceVal(Box::new(r)));

        // let x : 1 = r.name; x
        let prop_access = Exp::PropAccess(
            Arc::new(Exp::Var("r".to_string())),
            Iri::parse("urn:eigenius:test:name").unwrap(),
        );
        let decl = crate::nbe::term::Decl::Def(
            Patt::Var("x".to_string()),
            Arc::new(Exp::One),
            Arc::new(prop_access),
        );
        let body = Exp::Var("x".to_string());
        let exp = Exp::Dec(decl, Arc::new(body));

        let (val, trace) = eval_traced(&exp, &rho, &ctx)?;

        // Value should be the extracted property. A string property extracts as
        // `Val::LitString`, like the other three literal kinds; it used to be a one-property
        // wrapper resource.
        assert!(
            matches!(val, Val::LitString(ref s) if s == "Alice"),
            "got {val:?}"
        );

        // Trace should be Let with a Project in value_trace
        let trace = trace.expect("Let with PropAccess should produce a trace");
        match trace {
            Trace::Let {
                name,
                value_trace,
                body_trace,
            } => {
                assert_eq!(name, "x");
                assert!(
                    matches!(value_trace.as_deref(), Some(Trace::Project { .. })),
                    "value_trace should be a Project"
                );
                // body is just Var, no trace
                assert!(body_trace.is_none());
            }
            other => panic!("expected Trace::Let, got {:?}", other),
        }
        Ok(())
    }

    #[test]
    fn eval_traced_prop_access_produces_project() -> Result<(), EvalError> {
        let ctx = io_ctx();

        let mut r = Resource::new_embedded();
        r.set(
            Iri::parse("urn:eigenius:test:color").unwrap(),
            Value::String("blue".into()),
        );

        let rho = Rho::Nil.extend(Patt::Var("item".to_string()), Val::ResourceVal(Box::new(r)));

        let exp = Exp::PropAccess(
            Arc::new(Exp::Var("item".to_string())),
            Iri::parse("urn:eigenius:test:color").unwrap(),
        );

        let (_val, trace) = eval_traced(&exp, &rho, &ctx)?;
        let trace = trace.expect("PropAccess should always produce a Project trace");
        match trace {
            Trace::Project {
                source_trace,
                property,
            } => {
                assert_eq!(property.as_str(), "urn:eigenius:test:color");
                // source is Var — no sub-trace
                assert!(source_trace.is_none());
            }
            other => panic!("expected Trace::Project, got {:?}", other),
        }
        Ok(())
    }

    #[test]
    fn eval_traced_component_dispatch_produces_component_trace() -> Result<(), EvalError> {
        // Use the built-in Identity component
        let ctx = io_ctx();

        let mut input = Resource::new_embedded();
        input.set(
            Iri::parse("urn:eigenius:test:val").unwrap(),
            Value::String("hello".into()),
        );

        let rho = Rho::Nil.extend(
            Patt::Var("inp".to_string()),
            Val::ResourceVal(Box::new(input)),
        );

        // Identity(inp)
        let exp = Exp::App(
            Arc::new(Exp::Var(
                "urn:eigenius:program:components:Identity".to_string(),
            )),
            Arc::new(Exp::Var("inp".to_string())),
        );

        let (val, trace) = eval_traced(&exp, &rho, &ctx)?;

        // Value should be the same resource
        assert!(matches!(val, Val::ResourceVal(_)));

        // Trace should be Component
        let trace = trace.expect("Component dispatch should produce a trace");
        match trace {
            Trace::Component(ct) => {
                assert_eq!(ct.component, "urn:eigenius:program:components:Identity");
                assert!(!ct.cached);
            }
            other => panic!("expected Trace::Component, got {:?}", other),
        }
        Ok(())
    }

    /// Shared setup for the F-5 trace-completeness tests: an IO ctx and
    /// an env binding `inp` to a resource, plus the Identity call exp.
    fn f5_setup() -> (EvalCtx, Rho, Exp) {
        let ctx = io_ctx();
        let mut input = Resource::new_embedded();
        input.set(
            Iri::parse("urn:eigenius:test:val").unwrap(),
            Value::String("hello".into()),
        );
        let rho = Rho::Nil.extend(
            Patt::Var("inp".to_string()),
            Val::ResourceVal(Box::new(input)),
        );
        let identity_call = Exp::App(
            Arc::new(Exp::Var(
                "urn:eigenius:program:components:Identity".to_string(),
            )),
            Arc::new(Exp::Var("inp".to_string())),
        );
        (ctx, rho, identity_call)
    }

    /// F-5 regression (NbE analysis §3.2): a component dispatch nested
    /// inside a structural expression (`Pair`) must appear in the trace
    /// tree. Pre-consolidation, `Pair` fell through the untraced
    /// catch-all and the dispatch was invisible in the tree.
    #[test]
    fn f5_component_inside_pair_appears_in_trace() -> Result<(), EvalError> {
        let (ctx, rho, identity_call) = f5_setup();
        let exp = Exp::Pair(Arc::new(identity_call), Arc::new(Exp::Unit));
        let (_, trace) = eval_traced(&exp, &rho, &ctx)?;
        match trace.expect("nested dispatch must be visible in the tree") {
            Trace::Component(ct) => {
                assert_eq!(ct.component, "urn:eigenius:program:components:Identity");
            }
            other => panic!("expected Trace::Component, got {other:?}"),
        }
        Ok(())
    }

    /// F-5 regression: two effectful children of one structural node
    /// combine into a `Trace::Seq` — neither is dropped.
    #[test]
    fn f5_components_in_both_pair_legs_produce_seq() -> Result<(), EvalError> {
        let (ctx, rho, identity_call) = f5_setup();
        let exp = Exp::Pair(Arc::new(identity_call.clone()), Arc::new(identity_call));
        let (_, trace) = eval_traced(&exp, &rho, &ctx)?;
        match trace.expect("both dispatches must be visible") {
            Trace::Seq(children) => {
                assert_eq!(children.len(), 2);
                assert!(children.iter().all(|c| matches!(c, Trace::Component(_))));
                // The metrics walker sees both executions.
                let metrics =
                    crate::program::trace::ProgramMetrics::from_trace(&Some(Trace::Seq(children)));
                assert_eq!(metrics.executed_steps, 2);
            }
            other => panic!("expected Trace::Seq of two Components, got {other:?}"),
        }
        Ok(())
    }

    /// F-5 regression: a component dispatch inside a `Match` arm shows
    /// up as a `Trace::Case` with the branch's dispatch nested (Match
    /// previously fell through the untraced catch-all).
    #[test]
    fn f5_component_inside_match_arm_appears_as_case() -> Result<(), EvalError> {
        use super::testutil::nat_decl;
        let (ctx, rho, identity_call) = f5_setup();
        let nat = nat_decl();
        let exp = Exp::Match {
            scrutinee: Arc::new(Exp::InductiveCtor(
                nat.iri.clone(),
                "zero".to_string(),
                vec![],
            )),
            arms: vec![
                crate::nbe::term::MatchArm {
                    ctor_name: "zero".to_string(),
                    bindings: vec![],
                    body: identity_call,
                },
                crate::nbe::term::MatchArm {
                    ctor_name: "succ".to_string(),
                    bindings: vec![Patt::Var("n".to_string())],
                    body: Exp::Unit,
                },
            ],
        };
        let (_, trace) = eval_traced(&exp, &rho, &ctx)?;
        match trace.expect("dispatch in the taken arm must be visible") {
            Trace::Case {
                branch_taken,
                branch_trace,
                ..
            } => {
                assert_eq!(branch_taken, "zero");
                assert!(matches!(branch_trace.as_deref(), Some(Trace::Component(_))));
            }
            other => panic!("expected Trace::Case, got {other:?}"),
        }
        Ok(())
    }

    /// F-5 regression: a `Reduce` step whose BOTH curried applications
    /// carry traces keeps both (pre-consolidation: `t1.or(t2)` dropped
    /// one).
    #[test]
    fn f5_reduce_step_keeps_both_application_traces() -> Result<(), EvalError> {
        let (ctx, rho, identity_call) = f5_setup();
        // f = λacc. let _ = Identity(inp) in λx. Identity(inp)
        // First application (f acc) dispatches once; the resulting
        // lambda's application (· x) dispatches again.
        let f = Exp::Lam(
            Patt::Var("acc".to_string()),
            Arc::new(Exp::Dec(
                crate::nbe::term::Decl::Def(
                    Patt::Var("_ignored".to_string()),
                    Arc::new(Exp::One),
                    Arc::new(identity_call.clone()),
                ),
                Arc::new(Exp::Lam(
                    Patt::Var("x".to_string()),
                    Arc::new(identity_call),
                )),
            )),
        );
        let rho = rho.extend(Patt::Var("coll".to_string()), Val::List(vec![Val::Unit]));
        let exp = Exp::Reduce(
            Arc::new(f),
            Arc::new(Exp::Unit),
            Arc::new(Exp::Var("coll".to_string())),
        );
        let (_, trace) = eval_traced(&exp, &rho, &ctx)?;
        match trace.expect("reduce step dispatches must be visible") {
            Trace::Reduce { step_traces } => {
                assert_eq!(step_traces.len(), 1);
                let step = step_traces[0].as_ref().expect("step must carry traces");
                let metrics =
                    crate::program::trace::ProgramMetrics::from_trace(&Some(step.clone()));
                assert_eq!(
                    metrics.executed_steps, 2,
                    "both curried applications' dispatches must be kept, got {step:?}"
                );
            }
            other => panic!("expected Trace::Reduce, got {other:?}"),
        }
        Ok(())
    }

    #[test]
    fn prop_access_missing_property_errors() {
        let ctx = io_ctx();
        let mut r = Resource::new_embedded();
        r.set(
            Iri::parse("urn:eigenius:test:exists").unwrap(),
            Value::String("yes".into()),
        );
        let rho = Rho::Nil.extend(Patt::Var("r".to_string()), Val::ResourceVal(Box::new(r)));
        let exp = Exp::PropAccess(
            Arc::new(Exp::Var("r".to_string())),
            Iri::parse("urn:eigenius:test:missing").unwrap(),
        );
        let err = eval_traced(&exp, &rho, &ctx).expect_err("missing property must error");
        assert!(
            matches!(err, EvalError::PropertyAccessFailed(_)),
            "expected PropertyAccessFailed, got {err:?}"
        );
    }

    #[test]
    fn prop_access_on_non_resource_errors() {
        let ctx = io_ctx();
        let rho = Rho::Nil.extend(Patt::Var("x".to_string()), Val::sort(1));
        let exp = Exp::PropAccess(
            Arc::new(Exp::Var("x".to_string())),
            Iri::parse("urn:eigenius:test:prop").unwrap(),
        );
        let err = eval_traced(&exp, &rho, &ctx).expect_err("non-resource projection must error");
        assert!(
            matches!(err, EvalError::PropertyAccessFailed(_)),
            "expected PropertyAccessFailed, got {err:?}"
        );
    }

    #[test]
    fn arrow_times_direct_evaluation() -> Result<(), EvalError> {
        // Phase 10c: Arrow/Times should produce identical results to Pi/Sig
        // with Patt::Unit, but without the re-recursion overhead.
        let arrow_val = eval(
            &Exp::Arrow(Arc::new(Exp::One), Arc::new(Exp::sort(1))),
            &Rho::Nil,
        )?;
        let pi_val = eval(
            &Exp::Pi(Patt::Unit, Arc::new(Exp::One), Arc::new(Exp::sort(1))),
            &Rho::Nil,
        )?;
        // Both should be Val::Pi
        assert!(
            matches!(arrow_val, Val::Pi(_, _)),
            "Arrow should produce Val::Pi"
        );
        assert!(matches!(pi_val, Val::Pi(_, _)), "Pi should produce Val::Pi");

        let times_val = eval(
            &Exp::Times(Arc::new(Exp::One), Arc::new(Exp::sort(1))),
            &Rho::Nil,
        )?;
        let sig_val = eval(
            &Exp::Sig(Patt::Unit, Arc::new(Exp::One), Arc::new(Exp::sort(1))),
            &Rho::Nil,
        )?;
        assert!(
            matches!(times_val, Val::Sig(_, _)),
            "Times should produce Val::Sig"
        );
        assert!(
            matches!(sig_val, Val::Sig(_, _)),
            "Sig should produce Val::Sig"
        );
        Ok(())
    }

    #[test]
    fn eval_traced_pure_leaf_returns_none() -> Result<(), EvalError> {
        // Pure leaf forms (Var, Unit, etc.) should return None trace
        let ctx = io_ctx();
        let rho = Rho::Nil.extend(Patt::Var("x".to_string()), Val::Unit);
        let (_val, trace) = eval_traced(&Exp::Var("x".to_string()), &rho, &ctx)?;
        assert!(trace.is_none(), "Var should produce no trace");

        let (_val, trace) = eval_traced(&Exp::Unit, &Rho::Nil, &ctx)?;
        assert!(trace.is_none(), "Unit should produce no trace");
        Ok(())
    }

    #[test]
    fn idj_stuck_returns_neutral() -> Result<(), EvalError> {
        // Phase 10c: J with a non-refl, non-neutral proof should return a
        // stuck neutral instead of panicking.
        let ctx = io_ctx();
        // IdJ(A, C, d, x, y, p) where p = Unit (not Refl or neutral)
        let args = Arc::new([
            Exp::One,                                                  // A
            Exp::One,                                                  // C
            Exp::Lam(Patt::Var("z".to_string()), Arc::new(Exp::Unit)), // d
            Exp::Unit,                                                 // x
            Exp::Unit,                                                 // y
            Exp::Unit, // p — not Refl, not neutral → stuck
        ]);
        let (val, _trace) = eval_traced(&Exp::IdJ(args), &Rho::Nil, &ctx)?;
        match val {
            Val::Nt(Neut::Gen(_, name)) => {
                assert_eq!(name, "__j_stuck", "should produce __j_stuck neutral");
            }
            other => panic!("expected stuck neutral, got {:?}", other),
        }
        Ok(())
    }

    #[test]
    fn native_decide_constraint_check() -> Result<(), EvalError> {
        // Phase 10c: Verify check_native_constraint works correctly through
        // the resource_payload helper after the refactor.
        use crate::nbe::term::Constraint;

        let ctx = io_ctx();

        // Build a string wrapper resource — the shape `literal_as_resource` produces
        // and `resource_payload` reads back out.
        let mut r = Resource::new_embedded();
        r.set(
            Iri::parse("urn:eigenius:core:string").unwrap(),
            Value::String("hello".into()),
        );
        let rho = Rho::Nil.extend(Patt::Var("s".to_string()), Val::ResourceVal(Box::new(r)));

        // MinLength(3) should pass for "hello" (len=5)
        let exp = Exp::NativeDecide(
            Constraint::MinLength(3),
            Arc::new(Exp::Var("s".to_string())),
        );
        let (val, _) = eval_traced(&exp, &rho, &ctx)?;
        assert!(
            matches!(val, Val::Refl(_)),
            "MinLength(3) should pass for 'hello', got {:?}",
            val
        );

        // MaxLength(3) should fail for "hello" (len=5)
        let exp = Exp::NativeDecide(
            Constraint::MaxLength(3),
            Arc::new(Exp::Var("s".to_string())),
        );
        let (val, _) = eval_traced(&exp, &rho, &ctx)?;
        assert!(
            matches!(val, Val::Nt(_)),
            "MaxLength(3) should fail for 'hello', got {:?}",
            val
        );
        Ok(())
    }

    #[test]
    fn eval_traced_construct_produces_construct_trace() -> Result<(), EvalError> {
        let ctx = io_ctx();

        let mut r = Resource::new_embedded();
        r.set(
            Iri::parse("urn:eigenius:test:src").unwrap(),
            Value::String("data".into()),
        );
        let rho = Rho::Nil.extend(Patt::Var("s".to_string()), Val::ResourceVal(Box::new(r)));

        // Construct ex:Out { ex:val = s.src }
        let class_iri = Iri::parse("urn:eigenius:test:Out").unwrap();
        let prop_iri = Iri::parse("urn:eigenius:test:val").unwrap();
        let field_expr = Exp::PropAccess(
            Arc::new(Exp::Var("s".to_string())),
            Iri::parse("urn:eigenius:test:src").unwrap(),
        );
        let exp = Exp::Construct(class_iri, vec![(prop_iri.clone(), Arc::new(field_expr))]);

        let (val, trace) = eval_traced(&exp, &rho, &ctx)?;

        // Value should be a ResourceVal
        assert!(matches!(val, Val::ResourceVal(_)));

        // Trace should be Construct with a Project sub-trace
        let trace = trace.expect("Construct with PropAccess field should produce a trace");
        match trace {
            Trace::Construct { field_traces } => {
                assert_eq!(field_traces.len(), 1);
                let field_trace = field_traces.get(&prop_iri).unwrap();
                assert!(
                    matches!(field_trace, Some(Trace::Project { .. })),
                    "field should have a Project trace"
                );
            }
            other => panic!("expected Trace::Construct, got {:?}", other),
        }
        Ok(())
    }

    // --- Sized types primitives (Phase 11b step 14) ---
}
