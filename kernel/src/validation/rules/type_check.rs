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

//! Rule 3: Type checking — a property's value must match its declared
//! `data_type`. Splits primitive types (string/integer/float/boolean)
//! from the carrier shapes for resource references, value arrays and
//! inductive trees. The deeper structural type-checks (class membership,
//! inductive ctor matching) live in their own rule files; this one is
//! the wire-level gate.

use super::super::{ValidationError, ValidationRule, Validator};
use crate::ontology::iri::Iri;
use crate::ontology::resource::{Resource, Value};
use crate::ontology::well_known as wk;

impl Validator {
    /// Rule 3: Type checking — value must match property's data_type.
    pub(in crate::validation) fn check_type(
        &self,
        prop_def: &Resource,
        value: &Value,
        prop_iri: &Iri,
        res_id: &Option<Iri>,
    ) -> Vec<ValidationError> {
        let dt = match self.get_data_type_str(prop_def) {
            Some(dt) => dt,
            None => return vec![], // No data_type defined, skip
        };

        let ok = match dt.as_str() {
            wk::RESOURCE_ARRAY => match value {
                Value::Array(arr) => arr.iter().all(|v| match v {
                    Value::Embedded(_) => true,
                    Value::String(_) => v.as_iri().is_some(),
                    _ => false,
                }),
                _ => false,
            },
            wk::VALUE_ARRAY => match value {
                Value::Array(arr) => {
                    let elem_dt = Iri::parse(wk::ELEMENT_TYPE)
                        .ok()
                        .and_then(|k| prop_def.get(&k))
                        .and_then(|v| v.as_str());
                    match elem_dt {
                        Some(edt) => arr.iter().all(|v| Self::scalar_value_matches(edt, v)),
                        None => true,
                    }
                }
                _ => false,
            },
            other => Self::scalar_value_matches(other, value),
        };

        if ok {
            vec![]
        } else {
            vec![ValidationError {
                resource_id: res_id.clone(),
                property: Some(prop_iri.clone()),
                rule: ValidationRule::TypeMismatch,
                message: format!("expected data_type '{dt}', got incompatible value"),
            }]
        }
    }

    fn scalar_value_matches(dt: &str, value: &Value) -> bool {
        match dt {
            wk::STRING => matches!(value, Value::String(_)),
            wk::INTEGER => matches!(value, Value::Integer(_)),
            wk::FLOAT => matches!(value, Value::Float(_) | Value::Integer(_)),
            wk::BOOLEAN => matches!(value, Value::Boolean(_)),
            // An exact rational is a STRING in canonical form, because a JSON number is an IEEE
            // double and an exact value does not survive one (D94).
            //
            // The string has to PARSE, for the same reason `core:resource` below insists on it:
            // accepting any string would leave a malformed rational detectable only by accident.
            // Canonical form is stricter than parseable — `2/4` and `01` parse as numbers and are
            // refused here, because two spellings of one value would hash differently.
            wk::RATIONAL => {
                matches!(value, Value::String(s)
                    if crate::numeric::Rational::parse_canonical(s).is_ok())
            }
            // `core:bigint` refines `core:rational` by requiring `den == 1` — the shape `core:iri`
            // has to `core:string`. Checking VERIFIES the refinement; it never truncates.
            wk::BIGINT => {
                matches!(value, Value::String(s)
                    if crate::numeric::Rational::parse_canonical(s)
                        .is_ok_and(|r| r.is_integer()))
            }
            // D93. Canonical unit form, for the same reason as `core:rational`: `m·s^-1·m` denotes
            // `s^-1·m^2`, and accepting both spellings would put two hashes on one value.
            wk::UNIT => {
                matches!(value, Value::String(s)
                    if crate::units::Unit::parse_canonical(s).is_ok())
            }
            wk::RESOURCE => match value {
                Value::Embedded(_) => true,
                Value::String(_) => value.as_iri().is_some(),
                _ => false,
            },
            wk::JSON => true, // Any value is valid for JSON
            // An inductive value is a resource whose `is_a` names the constructor's class
            // (D85 §6.1), so it lands `Embedded` and nothing else. Which constructor, and
            // whether its arguments type-check, is Rule 6's and Rule 23's to say.
            wk::INDUCTIVE => matches!(value, Value::Embedded(_)),
            _ => true, // Unknown data type, skip
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::{build_core_layer, make_resource};
    use super::super::super::{ValidationRule, Validator};
    use crate::layer::LayerBuilder;
    use crate::ontology::resource::Value;
    use crate::ontology::well_known as wk;
    use std::sync::Arc;

    #[test]
    fn type_mismatch() {
        let core = build_core_layer();
        let mut builder = LayerBuilder::new("test", Some(core));
        // description should be a string, give it an integer
        builder
            .add_resource(make_resource(
                "urn:eigenius:test:bad_type",
                vec![
                    (
                        wk::IS_A,
                        Value::Array(vec![Value::String(wk::CLASS.to_string())]),
                    ),
                    (wk::DESCRIPTION, Value::Integer(42)), // Wrong type!
                    (wk::SHORT_NAME, Value::String("bad".into())),
                ],
            ))
            .unwrap();
        let layer = Arc::new(builder.build(crate::layer::LayerStorage::in_memory()));

        let validator = Validator::new(Arc::clone(&layer));
        let errors = validator.validate();
        assert!(
            errors
                .iter()
                .any(|e| e.rule == ValidationRule::TypeMismatch),
            "expected TypeMismatch error; got: {errors:?}"
        );
    }
}
