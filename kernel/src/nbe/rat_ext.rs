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

//! Closed exact-rational, comparison, and boolean NbE reductions (`ontologies/rational/rational.esl`).
//!
//! Follows the same `nanoda` axiom-head reduction pattern as [`crate::nbe::unit_ext`]: operators
//! are ordinary declared ESL `axiom`s recognised by IRI when their application spine completes in
//! [`Val::app_impl`].
//!
//! Soundness & termination invariants:
//! - Every rational result goes through [`Rational::new`] (or [`Rational::from_integer`]), which
//!   checks the 4096-bit [`crate::numeric::MAX_BITS`] bound on numerators and denominators both
//!   before and after GCD canonicalisation; overflow raises [`EvalError::RationalOverflow`].
//! - Division by zero (`rat:div(x, 0r)`) returns `Ok(None)` — leaving the application neutral
//!   rather than manufacturing a bogus value.
//! - Open arguments (any non-literal operand, or a neutral boolean condition in `rat:ite`) return
//!   `Ok(None)` so partial evaluation stays stuck on the neutral spine.

use num_bigint::BigInt;
use num_traits::Zero;

use crate::nbe::eval::EvalError;
use crate::nbe::readback::try_readback_val;
use crate::nbe::val::{Neut, Val};
use crate::numeric::{Rational, RationalError};
use crate::ontology::iri::Iri;
use crate::ontology::well_known as wk;

/// Readback level above every free variable — identical to [`crate::nbe::unit_ext`]'s
/// `ATOM_KEY_LEVEL`, so two values read back to equal `Exp`s iff they are definitionally equal.
const ATOM_KEY_LEVEL: usize = usize::MAX / 2;

fn same_term(a: &Val, b: &Val) -> bool {
    match (
        try_readback_val(ATOM_KEY_LEVEL, a),
        try_readback_val(ATOM_KEY_LEVEL, b),
    ) {
        (Ok(ta), Ok(tb)) => ta == tb,
        _ => false,
    }
}

/// Reduce `n` when it is a complete application of a `rat:*` axiom to closed literal arguments.
/// Returns `Ok(None)` when `n` is not a `rat:*` spine, is under-applied, has open arguments, or
/// divides by zero.
pub(crate) fn try_reduce_rational(n: &Neut) -> Result<Option<Val>, EvalError> {
    if let Some((op, a)) = unary_spine(n) {
        return reduce_unary(op, a);
    }
    if let Some((op, a, b)) = binary_spine(n) {
        return reduce_binary(op, a, b);
    }
    if let Some((op, _ty, cond, then_v, else_v)) = quaternary_spine(n) {
        if op.as_str() == wk::RAT_ITE {
            return match cond {
                Val::LitBool(true) => Ok(Some(then_v.clone())),
                Val::LitBool(false) => Ok(Some(else_v.clone())),
                _ if same_term(then_v, else_v) => Ok(Some(then_v.clone())),
                _ => Ok(None),
            };
        }
    }
    Ok(None)
}

fn overflow(op: &str, err: RationalError) -> EvalError {
    EvalError::RationalOverflow(format!("{op}: {err}"))
}

fn reduce_unary(op: &Iri, a: &Val) -> Result<Option<Val>, EvalError> {
    match op.as_str() {
        wk::RAT_NEG => {
            let Val::LitRat(r) = a else { return Ok(None) };
            Ok(Some(Val::LitRat(r.neg())))
        }
        wk::RAT_ABS => {
            let Val::LitRat(r) = a else { return Ok(None) };
            Ok(Some(Val::LitRat(r.abs())))
        }
        wk::RAT_OF_INT => {
            let Val::LitInt(n) = a else { return Ok(None) };
            let r =
                Rational::from_integer(BigInt::from(*n)).map_err(|e| overflow(op.as_str(), e))?;
            Ok(Some(Val::LitRat(r)))
        }
        wk::RAT_BOOL_NOT => {
            let Val::LitBool(b) = a else { return Ok(None) };
            Ok(Some(Val::LitBool(!b)))
        }
        _ => Ok(None),
    }
}

fn reduce_binary(op: &Iri, a: &Val, b: &Val) -> Result<Option<Val>, EvalError> {
    match op.as_str() {
        wk::RAT_ADD => {
            let (Val::LitRat(x), Val::LitRat(y)) = (a, b) else {
                return Ok(None);
            };
            let r = x.checked_add(y).map_err(|e| overflow(op.as_str(), e))?;
            Ok(Some(Val::LitRat(r)))
        }
        wk::RAT_SUB => {
            if let (Val::LitRat(x), Val::LitRat(y)) = (a, b) {
                let r = x.checked_sub(y).map_err(|e| overflow(op.as_str(), e))?;
                return Ok(Some(Val::LitRat(r)));
            }
            // (Q, +, -, 0) is an Abelian group with no NaN/infinity: x - x = 0 for every rational x.
            if same_term(a, b) {
                let zero = Rational::from_integer(BigInt::from(0))
                    .map_err(|e| overflow(op.as_str(), e))?;
                return Ok(Some(Val::LitRat(zero)));
            }
            Ok(None)
        }
        wk::RAT_MUL => {
            let (Val::LitRat(x), Val::LitRat(y)) = (a, b) else {
                return Ok(None);
            };
            let r = x.checked_mul(y).map_err(|e| overflow(op.as_str(), e))?;
            Ok(Some(Val::LitRat(r)))
        }
        wk::RAT_DIV => {
            let (Val::LitRat(x), Val::LitRat(y)) = (a, b) else {
                return Ok(None);
            };
            if y.numer().is_zero() {
                // Division by zero has no value — stay neutral rather than manufacturing one.
                return Ok(None);
            }
            let r = x.checked_div(y).map_err(|e| overflow(op.as_str(), e))?;
            Ok(Some(Val::LitRat(r)))
        }
        wk::RAT_EQ_B => {
            if let (Val::LitRat(x), Val::LitRat(y)) = (a, b) {
                return Ok(Some(Val::LitBool(x == y)));
            }
            if same_term(a, b) {
                return Ok(Some(Val::LitBool(true)));
            }
            Ok(None)
        }
        wk::RAT_LT_B => {
            if let (Val::LitRat(x), Val::LitRat(y)) = (a, b) {
                return Ok(Some(Val::LitBool(x < y)));
            }
            if same_term(a, b) {
                return Ok(Some(Val::LitBool(false)));
            }
            Ok(None)
        }
        wk::RAT_LE_B => {
            if let (Val::LitRat(x), Val::LitRat(y)) = (a, b) {
                return Ok(Some(Val::LitBool(x <= y)));
            }
            if same_term(a, b) {
                return Ok(Some(Val::LitBool(true)));
            }
            Ok(None)
        }
        wk::RAT_INT_EQ_B => {
            let (Val::LitInt(x), Val::LitInt(y)) = (a, b) else {
                return Ok(None);
            };
            Ok(Some(Val::LitBool(x == y)))
        }
        wk::RAT_INT_LT_B => {
            let (Val::LitInt(x), Val::LitInt(y)) = (a, b) else {
                return Ok(None);
            };
            Ok(Some(Val::LitBool(x < y)))
        }
        wk::RAT_INT_LE_B => {
            let (Val::LitInt(x), Val::LitInt(y)) = (a, b) else {
                return Ok(None);
            };
            Ok(Some(Val::LitBool(x <= y)))
        }
        wk::RAT_STR_EQ_B => {
            let (Val::LitString(x), Val::LitString(y)) = (a, b) else {
                return Ok(None);
            };
            Ok(Some(Val::LitBool(x == y)))
        }
        wk::RAT_BOOL_AND => {
            let (Val::LitBool(x), Val::LitBool(y)) = (a, b) else {
                return Ok(None);
            };
            Ok(Some(Val::LitBool(*x && *y)))
        }
        wk::RAT_BOOL_OR => {
            let (Val::LitBool(x), Val::LitBool(y)) = (a, b) else {
                return Ok(None);
            };
            Ok(Some(Val::LitBool(*x || *y)))
        }
        _ => Ok(None),
    }
}

fn unary_spine(n: &Neut) -> Option<(&Iri, &Val)> {
    let Neut::App(head, a) = n else {
        return None;
    };
    let Neut::EigonAxiom(iri) = head.as_ref() else {
        return None;
    };
    Some((iri, a))
}

fn binary_spine(n: &Neut) -> Option<(&Iri, &Val, &Val)> {
    let Neut::App(inner, b) = n else {
        return None;
    };
    let (iri, a) = unary_spine(inner)?;
    Some((iri, a, b))
}

fn quaternary_spine(n: &Neut) -> Option<(&Iri, &Val, &Val, &Val, &Val)> {
    let Neut::App(inner3, d) = n else {
        return None;
    };
    let Neut::App(inner2, c) = inner3.as_ref() else {
        return None;
    };
    let (iri, a, b) = binary_spine(inner2)?;
    Some((iri, a, b, c, d))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nbe::readback::readback_val;

    fn rat(n: i64, d: i64) -> Val {
        Val::LitRat(Rational::new(BigInt::from(n), BigInt::from(d)).unwrap())
    }

    fn ax(iri: &str) -> Val {
        Val::Nt(Neut::EigonAxiom(wk::iri(iri)))
    }

    #[test]
    fn exact_rational_field_ops_reduce() {
        let sum = ax(wk::RAT_ADD)
            .app(rat(37, 1))
            .unwrap()
            .app(rat(14, 1))
            .unwrap();
        assert_eq!(readback_val(0, &sum), readback_val(0, &rat(51, 1)));

        let ratio = ax(wk::RAT_DIV)
            .app(rat(28, 1))
            .unwrap()
            .app(rat(31, 1))
            .unwrap();
        assert_eq!(readback_val(0, &ratio), readback_val(0, &rat(28, 31)));

        let gt_90 = ax(wk::RAT_LT_B)
            .app(rat(9, 10))
            .unwrap()
            .app(ratio)
            .unwrap();
        assert_eq!(
            readback_val(0, &gt_90),
            readback_val(0, &Val::LitBool(true))
        );
    }

    #[test]
    fn division_by_zero_stays_neutral() {
        let div0 = ax(wk::RAT_DIV)
            .app(rat(1, 1))
            .unwrap()
            .app(rat(0, 1))
            .unwrap();
        assert!(matches!(div0, Val::Nt(_)));
    }

    #[test]
    fn conditional_reduces_on_closed_booleans() {
        let ty = Val::sort(1);
        let t = ax(wk::RAT_ITE)
            .app(ty.clone())
            .unwrap()
            .app(Val::LitBool(true))
            .unwrap()
            .app(rat(1, 1))
            .unwrap()
            .app(rat(0, 1))
            .unwrap();
        assert_eq!(readback_val(0, &t), readback_val(0, &rat(1, 1)));
    }
}
