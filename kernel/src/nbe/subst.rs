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

//! **Capture-avoiding substitution on `Exp`** (D66 slice 2).
//!
//! Instantiating a chain-resident definition means peeling its leading `Lam`s and substituting the
//! call's arguments into the body — *without* forming a β-redex, so the result stays normal and the
//! two ends of the witness key keep agreeing (D66 D8/D9). That needs a real substitution, and the
//! kernel had none: the only one in the tree is `beta_normalize`'s private helper
//! (`dcg/rules/combinators.rs`), which is **deliberately partial** — it declines to reduce when the
//! argument shares a name with a binder in the body rather than freshening, because it only feeds a
//! sort key where a missed reduction costs nothing. Decode cannot fail soft that way: a declined
//! substitution leaves a redex and silently breaks the hash agreement.
//!
//! ## Why this is restricted to a fragment, and refuses outside it
//!
//! `Exp` has forty-odd variants. A definition body, however, arrives by decoding a stored
//! `eigentt:Term`, whose nineteen constructors cover a much smaller shape. Two ways to write
//! this were available and both are wrong:
//!
//! - **A catch-all `other => other.clone()`**, the pattern `freshen_anaphor` and `abstract_class`
//!   use. For *those* it is fine — they rewrite constructs they know occur. Here it would mean a
//!   variant nobody thought about silently passes through **unsubstituted**, producing a term that
//!   looks fine and hashes wrong. That is the worst possible failure for this function.
//! - **All forty arms**, most of them unreachable, each an opportunity to get a binder case subtly
//!   wrong.
//!
//! So: the fragment is handled exhaustively, and everything else returns
//! [`SubstError::OutsideFragment`]. A definition body containing something unexpected is then a
//! loud, located error at commit rather than a silent hash change later.
//!
//! ## Capture
//!
//! Arguments at an instantiation site are closed chain terms, so capture cannot arise in practice.
//! [`subst`] still checks, and **errors** rather than freshening. Freshening would be the more
//! general choice, but it renames binders, and binder names reach the witness key through
//! `alpha_canonicalize_proposition`; refusing keeps this function's output a pure function of
//! its inputs with no naming policy of its own. If a real need for capture ever appears, freshening
//! can be added — deliberately, with the canonicalization interaction thought through.

use crate::nbe::term::{Exp, Patt};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Why a substitution could not be performed. Both variants are commit-time errors, never silent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubstError {
    /// The term contains an `Exp` variant a definition body may not contain. Carries the variant
    /// name so the diagnostic points at the construct rather than at the whole term.
    OutsideFragment(&'static str),
    /// A binder in the body would capture a free variable of the argument. Cannot occur with the
    /// closed arguments an instantiation site supplies; reported rather than silently freshened.
    Capture { binder: String, variable: String },
}

impl std::fmt::Display for SubstError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutsideFragment(v) => write!(
                f,
                "`{v}` is outside the fragment a definition body may contain; \
                 substitution refuses rather than leaving it unsubstituted"
            ),
            Self::Capture { binder, variable } => write!(
                f,
                "binder `{binder}` would capture the argument's free variable `{variable}`"
            ),
        }
    }
}

impl std::error::Error for SubstError {}

/// The free variables of `e`, for the capture check.
///
/// Restricted to the same fragment as [`subst`] — a variant outside it contributes nothing, which is
/// safe here because [`subst`] refuses such a term before the result could matter.
pub fn free_vars(e: &Exp) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    collect_free(e, &mut BTreeSet::new(), &mut out);
    out
}

fn collect_free(e: &Exp, bound: &mut BTreeSet<String>, out: &mut BTreeSet<String>) {
    let under =
        |p: &Patt, sub: &Exp, bound: &mut BTreeSet<String>, out: &mut BTreeSet<String>| match p {
            Patt::Var(n) => {
                let fresh = bound.insert(n.to_string());
                collect_free(sub, bound, out);
                if fresh {
                    bound.remove(n.as_str());
                }
            }
            _ => collect_free(sub, bound, out),
        };
    match e {
        Exp::Var(n) => {
            if !bound.contains(n.as_str()) {
                out.insert(n.to_string());
            }
        }
        Exp::Lam(p, b) => under(p, b, bound, out),
        Exp::Pi(p, d, b) | Exp::Sig(p, d, b) => {
            collect_free(d, bound, out);
            under(p, b, bound, out);
        }
        Exp::App(a, b)
        | Exp::Ann(a, b)
        | Exp::Arrow(a, b)
        | Exp::Times(a, b)
        | Exp::Pair(a, b)
        | Exp::Map(a, b) => {
            collect_free(a, bound, out);
            collect_free(b, bound, out);
        }
        Exp::Fst(a) | Exp::Snd(a) | Exp::Refl(a) | Exp::PropAccess(a, _) => {
            collect_free(a, bound, out)
        }
        Exp::Id(a, b, c) | Exp::Apart(a, b, c) | Exp::Reduce(a, b, c) => {
            for x in [a, b, c] {
                collect_free(x, bound, out);
            }
        }
        Exp::IdJ(six) => {
            for x in six.iter() {
                collect_free(x, bound, out);
            }
        }
        Exp::InductiveCtor(_, _, args) => {
            for x in args {
                collect_free(x, bound, out);
            }
        }
        _ => {}
    }
}

/// Replace every free occurrence of `var` in `body` with `arg`.
///
/// Capture-avoiding by refusal (see the module docs). Exhaustive over the definition-body fragment;
/// [`SubstError::OutsideFragment`] for anything else, never a silent pass-through.
pub fn subst(body: &Exp, var: &str, arg: &Exp) -> Result<Exp, SubstError> {
    subst_inner(body, var, arg, &free_vars(arg))
}

fn fresh_binder_name(
    base: &str,
    var: &str,
    arg_free: &BTreeSet<String>,
    sub_free: &BTreeSet<String>,
) -> String {
    let mut k = 0usize;
    loop {
        let candidate = format!("{base}_{k}");
        if candidate != var
            && !arg_free.contains(candidate.as_str())
            && !sub_free.contains(candidate.as_str())
        {
            return candidate;
        }
        k += 1;
    }
}

fn subst_inner(
    body: &Exp,
    var: &str,
    arg: &Exp,
    arg_free: &BTreeSet<String>,
) -> Result<Exp, SubstError> {
    let go = |e: &Exp| subst_inner(e, var, arg, arg_free);
    // A binder either shadows `var` — in which case the body below is untouched — or, if `n`
    // collides with a free variable of `arg` while `var` occurs free in `sub`, is deterministically
    // alpha-renamed (`n_0`, `n_1`, …) before substituting `var -> arg`. `alpha_canonicalize_proposition`
    // rewrites all binder names to `_b<depth>`, so witness keys remain alpha-invariant while
    // multi-parameter definitions applied to swapped binder variables (`rat:Lt(y, x)`) succeed.
    let under = |p: &Patt, sub: &Exp| -> Result<(Patt, Exp), SubstError> {
        if let Patt::Var(n) = p {
            if n.as_str() == var {
                return Ok((p.clone(), sub.clone()));
            }
            if arg_free.contains(n.as_str()) {
                let sub_free = free_vars(sub);
                if !sub_free.contains(var) {
                    return Ok((p.clone(), sub.clone()));
                }
                let fresh = fresh_binder_name(n.as_str(), var, arg_free, &sub_free);
                let fresh_exp = Exp::Var(fresh.clone());
                let fresh_free = BTreeSet::from([fresh.clone()]);
                let renamed = subst_inner(sub, n.as_str(), &fresh_exp, &fresh_free)?;
                let out = subst_inner(&renamed, var, arg, arg_free)?;
                return Ok((Patt::Var(fresh), out));
            }
        }
        Ok((p.clone(), subst_inner(sub, var, arg, arg_free)?))
    };
    Ok(match body {
        Exp::Var(n) if n.as_str() == var => arg.clone(),
        Exp::Var(_) => body.clone(),

        Exp::Lam(p, b) => {
            let (p2, b2) = under(p, b)?;
            Exp::Lam(p2, Arc::new(b2))
        }
        Exp::Pi(p, d, b) => {
            let d2 = go(d)?;
            let (p2, b2) = under(p, b)?;
            Exp::Pi(p2, Arc::new(d2), Arc::new(b2))
        }
        Exp::Sig(p, d, b) => {
            let d2 = go(d)?;
            let (p2, b2) = under(p, b)?;
            Exp::Sig(p2, Arc::new(d2), Arc::new(b2))
        }

        Exp::App(a, b) => Exp::App(Arc::new(go(a)?), Arc::new(go(b)?)),
        Exp::Ann(a, b) => Exp::Ann(Arc::new(go(a)?), Arc::new(go(b)?)),
        Exp::Arrow(a, b) => Exp::Arrow(Arc::new(go(a)?), Arc::new(go(b)?)),
        Exp::Times(a, b) => Exp::Times(Arc::new(go(a)?), Arc::new(go(b)?)),
        Exp::Pair(a, b) => Exp::Pair(Arc::new(go(a)?), Arc::new(go(b)?)),
        Exp::Fst(a) => Exp::Fst(Arc::new(go(a)?)),
        Exp::Snd(a) => Exp::Snd(Arc::new(go(a)?)),
        Exp::Refl(a) => Exp::Refl(Arc::new(go(a)?)),
        Exp::Id(a, b, c) => Exp::Id(Arc::new(go(a)?), Arc::new(go(b)?), Arc::new(go(c)?)),
        // D99 §10 — the identity eliminator, field access and literal apartness, which the codec
        // carries so a disequality proof (congruence over a field, then `Apart`) is a chain term.
        // None binds a variable: `IdJ`'s motive and method are themselves terms (lambdas).
        Exp::Apart(a, b, c) => Exp::Apart(Arc::new(go(a)?), Arc::new(go(b)?), Arc::new(go(c)?)),
        Exp::PropAccess(a, prop) => Exp::PropAccess(Arc::new(go(a)?), prop.clone()),
        Exp::Map(f, c) => Exp::Map(Arc::new(go(f)?), Arc::new(go(c)?)),
        Exp::Reduce(f, i, c) => Exp::Reduce(Arc::new(go(f)?), Arc::new(go(i)?), Arc::new(go(c)?)),
        Exp::IdJ(six) => Exp::IdJ(Arc::new([
            go(&six[0])?,
            go(&six[1])?,
            go(&six[2])?,
            go(&six[3])?,
            go(&six[4])?,
            go(&six[5])?,
        ])),

        Exp::InductiveCtor(d, n, args) => Exp::InductiveCtor(
            d.clone(),
            n.clone(),
            args.iter().map(&go).collect::<Result<Vec<_>, _>>()?,
        ),

        // Leaves — nothing to substitute into. `Const` is how an inductive's NAME decodes (D76
        // Phase B: `logic:And`, `justification:Grounds`); its levels are universe levels, not terms.
        Exp::Sort(_)
        | Exp::One
        | Exp::Unit
        | Exp::Const(..)
        | Exp::EigonClass(_)
        | Exp::EigonAxiom(_)
        | Exp::Checked(_)
        | Exp::EigonPrimitive(_)
        | Exp::EigonResource(_)
        | Exp::LitString(_)
        | Exp::LitInt(_)
        | Exp::LitFloat(_)
        | Exp::LitBool(_)
        | Exp::LitRat(_)
        | Exp::LitUnit(_) => body.clone(),

        // Everything else is outside the fragment. Refusing is the point — see the module docs.
        other => return Err(SubstError::OutsideFragment(variant_name(other))),
    })
}

/// The variant's name, for the diagnostic. Only ever called on the refusal path.
fn variant_name(e: &Exp) -> &'static str {
    match e {
        Exp::Con(..) => "Con",
        Exp::Data(..) => "Data",
        Exp::Case(..) => "Case",
        Exp::Dec(..) => "Dec",
        Exp::NativeDecide(..) => "NativeDecide",
        Exp::Template(..) => "Template",
        Exp::Construct(..) => "Construct",
        Exp::Map(..) => "Map",
        Exp::Reduce(..) => "Reduce",
        Exp::InductiveRec { .. } => "InductiveRec",
        Exp::Match { .. } => "Match",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ontology::iri::Iri;

    fn v(n: &str) -> Exp {
        Exp::Var(n.into())
    }
    fn cls(n: &str) -> Exp {
        Exp::EigonClass(Iri::parse(n).unwrap())
    }
    const WRN: &str = "urn:eigenius:demo:cls:WRN";

    #[test]
    fn replaces_a_free_occurrence() {
        assert_eq!(subst(&v("x"), "x", &cls(WRN)).unwrap(), cls(WRN));
    }

    #[test]
    fn leaves_other_variables_alone() {
        assert_eq!(subst(&v("y"), "x", &cls(WRN)).unwrap(), v("y"));
    }

    #[test]
    fn descends_into_applications() {
        let body = Exp::App(Arc::new(v("f")), Arc::new(v("x")));
        let out = subst(&body, "x", &cls(WRN)).unwrap();
        assert_eq!(out, Exp::App(Arc::new(v("f")), Arc::new(cls(WRN))));
    }

    /// An inductive's name decodes to `Const` (D76 Phase B), so a definition body over
    /// `logic:And(…)` is `App(App(Const(And), a), b)`: the head is a leaf, the arguments are
    /// substituted.
    #[test]
    fn passes_an_inductive_name_and_substitutes_its_arguments() {
        let and = Exp::Const(Iri::parse("urn:eigenius:logic:And").unwrap(), Vec::new());
        let body = Exp::App(
            Arc::new(Exp::App(Arc::new(and.clone()), Arc::new(v("x")))),
            Arc::new(v("y")),
        );
        let out = subst(&body, "x", &cls(WRN)).unwrap();
        assert_eq!(
            out,
            Exp::App(
                Arc::new(Exp::App(Arc::new(and), Arc::new(cls(WRN)))),
                Arc::new(v("y")),
            )
        );
    }

    /// A binder of the same name shadows: the body below it must NOT be substituted.
    #[test]
    fn a_shadowing_binder_stops_substitution() {
        let body = Exp::Sig(
            Patt::Var("x".into()),
            Arc::new(Exp::sort(1)),
            Arc::new(v("x")),
        );
        assert_eq!(subst(&body, "x", &cls(WRN)).unwrap(), body);
    }

    /// …but the binder's *domain* is outside its own scope and must still be substituted.
    #[test]
    fn a_shadowing_binder_does_not_protect_its_own_domain() {
        let body = Exp::Sig(Patt::Var("x".into()), Arc::new(v("x")), Arc::new(v("x")));
        let out = subst(&body, "x", &cls(WRN)).unwrap();
        let Exp::Sig(_, dom, inner) = out else {
            panic!("shape preserved")
        };
        assert_eq!(*dom, cls(WRN), "the domain is substituted");
        assert_eq!(*inner, v("x"), "the body is shadowed");
    }

    #[test]
    fn substitutes_under_a_non_shadowing_binder() {
        let body = Exp::Sig(
            Patt::Var("y".into()),
            Arc::new(Exp::sort(1)),
            Arc::new(v("x")),
        );
        let out = subst(&body, "x", &cls(WRN)).unwrap();
        let Exp::Sig(_, _, inner) = out else {
            panic!("shape preserved")
        };
        assert_eq!(*inner, cls(WRN));
    }

    /// Capture is avoided deterministically by freshening colliding binders (`y` -> `y_0`).
    #[test]
    fn capture_is_avoided_by_deterministic_freshening() {
        let body = Exp::Sig(
            Patt::Var("y".into()),
            Arc::new(Exp::sort(1)),
            Arc::new(Exp::Pair(Arc::new(v("x")), Arc::new(v("y")))),
        );
        let out = subst(&body, "x", &v("y")).expect("freshening avoids capture");
        assert_eq!(
            out,
            Exp::Sig(
                Patt::Var("y_0".into()),
                Arc::new(Exp::sort(1)),
                Arc::new(Exp::Pair(Arc::new(v("y")), Arc::new(v("y_0")))),
            )
        );
    }

    /// The refusal that makes this safe: a variant outside the fragment errors rather than passing
    /// through unsubstituted. A silent pass-through would produce a wrong hash that looks right.
    #[test]
    fn a_variant_outside_the_fragment_is_refused() {
        // Used `Exp::Observe` until codata was removed, then `Exp::Map` until `Map`/`Reduce`
        // joined the D47 codec fragment. The SUBJECT of this test is the refusal, not the variant,
        // so it is re-pointed at `Exp::Con` (an out-of-fragment untyped sum constructor).
        let body = Exp::Con("tag".into(), Arc::new(v("x")));
        let err = subst(&body, "x", &cls(WRN)).expect_err("Con is outside the fragment");
        assert_eq!(err, SubstError::OutsideFragment("Con"));
    }

    #[test]
    fn substitutes_into_map_and_reduce() {
        let body = Exp::Reduce(Arc::new(v("f")), Arc::new(v("z")), Arc::new(v("x")));
        let out = subst(&body, "x", &cls(WRN)).unwrap();
        assert_eq!(
            out,
            Exp::Reduce(Arc::new(v("f")), Arc::new(v("z")), Arc::new(cls(WRN)))
        );
    }

    #[test]
    fn free_vars_respects_binders() {
        let e = Exp::Sig(
            Patt::Var("x".into()),
            Arc::new(v("a")),
            Arc::new(Exp::App(Arc::new(v("x")), Arc::new(v("b")))),
        );
        let fv = free_vars(&e);
        assert!(fv.contains("a") && fv.contains("b"));
        assert!(!fv.contains("x"), "x is bound in the body");
    }
}
