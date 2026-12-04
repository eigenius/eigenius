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

/**
 * CBOR ↔ Eigon-JSON bridge.
 *
 * The kernel speaks Eigon-CBOR (kernel's `eigon_cbor` module, ciborium
 * under the hood) on the component-executor and runtime-substrate wire.
 * TS component handlers speak plain JS objects keyed by IRI strings.
 * cbor-x's default encoding round-trips these cleanly: a CBOR map with
 * text keys decodes to `Record<string, any>` and vice versa.
 *
 * The kernel encoder sorts keys for deterministic encoding; cbor-x preserves
 * insertion order. That's fine — the decoder on both sides is order-agnostic
 * per ciborium's `cbor_to_resource`.
 */

import {
  addExtension,
  decode as cborDecode,
  encode as cborEncode,
} from "cbor-x";

/**
 * CBOR tag the kernel uses to mark `Value::Json` payloads on the wire
 * so they decode back to `Value::Json` rather than `Value::Embedded(Resource)`.
 * See `kernel/src/ontology/eigon_cbor.rs`'s `EIGENIUS_JSON_TAG` const —
 * the values must match exactly. Without this tag on encode, opaque JSON /
 * inductive objects (e.g. `{"ctor": ..., "args": [...]}`) sent from JS to
 * the kernel fail CBOR decoding with `invalid IRI for key 'ctor'`.
 */
const EIGENIUS_JSON_TAG = 27182;

class EigeniusJsonBox {
  constructor(public readonly value: unknown) {}
}

addExtension({
  Class: EigeniusJsonBox,
  tag: EIGENIUS_JSON_TAG,
  encode(
    box: EigeniusJsonBox,
    encodeFn: (v: unknown) => Uint8Array,
  ): Uint8Array {
    return encodeFn(box.value);
  },
  // Decode hook: unwrap to the inner JS value. Handlers reading
  // JSON-typed properties expect plain objects, not wrapper boxes.
  decode(value: unknown) {
    return value;
  },
});

const IRI_SCHEME_RE = /^[A-Za-z][A-Za-z0-9+.-]*:\S+$/;

function isPlainObject(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v) &&
    !(v instanceof Uint8Array) && !(v instanceof EigeniusJsonBox);
}

/**
 * Mirror of `kernel/src/ontology/eigon_json.rs`'s `resource_shaped` predicate:
 * an object is Resource-shaped if it carries `@id` or is non-empty with every
 * key looking like an IRI (`scheme:...`). Any other plain object inside a
 * property value (such as D47 `{"ctor": ..., "args": [...]}` payloads) is
 * opaque JSON and must carry CBOR tag 27182 on the wire.
 */
function isResourceShaped(obj: Record<string, unknown>): boolean {
  if ("@id" in obj) return true;
  const keys = Object.keys(obj);
  return keys.length > 0 && keys.every((k) => IRI_SCHEME_RE.test(k));
}

function preparePropertyValue(v: unknown): unknown {
  if (Array.isArray(v)) {
    return v.map(preparePropertyValue);
  }
  if (!isPlainObject(v)) return v;
  if (isResourceShaped(v)) {
    const out: Record<string, unknown> = {};
    for (const [k, val] of Object.entries(v)) {
      out[k] = k === "@id" ? val : preparePropertyValue(val);
    }
    return out;
  }
  return new EigeniusJsonBox(v);
}

function prepareTopLevel(resource: unknown): unknown {
  if (Array.isArray(resource)) {
    return resource.map(prepareTopLevel);
  }
  if (!isPlainObject(resource)) return resource;
  const out: Record<string, unknown> = {};
  for (const [k, val] of Object.entries(resource)) {
    out[k] = k === "@id" ? val : preparePropertyValue(val);
  }
  return out;
}

// deno-lint-ignore no-explicit-any
export type EigonResource = Record<string, any>;

/** Encode a plain JS resource (or resource array) to Eigon-CBOR bytes. */
export function encodeResource(
  resource: EigonResource | EigonResource[],
): Uint8Array {
  return cborEncode(prepareTopLevel(resource));
}

/** Decode Eigon-CBOR bytes to a plain JS object. */
export function decodeResource(bytes: Uint8Array): EigonResource {
  if (bytes.length === 0) return {};
  return cborDecode(bytes) as EigonResource;
}
