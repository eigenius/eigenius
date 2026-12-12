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
 * Phase 18e codec branching tests for `executeComponentRequest`.
 *
 * The kernel ↔ orchestrator path is end-to-end Eigon-CBOR by default,
 * with a JSON fallback for backward compatibility during a rolling
 * deploy where the kernel and orchestrator might be at different
 * Phase-18e adoption levels. These tests pin both branches:
 *
 * - **CBOR happy path** — `content_type = "application/eigon+cbor"`
 *   round-trips through `encodeResource` / `decodeResource`.
 * - **JSON fallback** — `content_type = "application/eigon+json"`
 *   round-trips through `JSON.parse` / `JSON.stringify`.
 * - **Empty content_type** — pre-18e clients didn't set the field;
 *   treated as JSON for safety.
 *
 * The third one is the load-bearing regression guard: if a future
 * refactor removes the JSON branch, an unupgraded kernel suddenly
 * sees decode failures in production. This test fires first.
 */

import { assertEquals } from "@std/assert";
import { encode as rawCborEncode } from "cbor-x";
import { create } from "@bufbuild/protobuf";
import {
  type ComponentRequest,
  ComponentRequestSchema,
} from "../src/gen/eigenius_pb.ts";
import { executeComponentRequest } from "../src/server/component_executor.ts";
import {
  type ComponentHandler,
  type ComponentInput,
  ComponentRegistry,
} from "../src/components/registry.ts";
import {
  CALL_RUNTIME_METHOD_IRI,
  createCallRuntimeMethodHandler,
} from "../src/components/call_runtime_method.ts";
import {
  createRunRuntimeScriptHandler,
  RUN_RUNTIME_SCRIPT_IRI,
} from "../src/components/run_runtime_script.ts";
import type { RuntimeSubstrateAddon } from "../src/runtime/loadAddon.ts";
import { decodeResource, encodeResource } from "../src/codec/cbor.ts";

const ECHO_IRI = "urn:test:components:CodecEcho";
const TEXT_DECODER = new TextDecoder();
const TEXT_ENCODER = new TextEncoder();

/** Test handler: surfaces the input + argument shape so the test can
 * confirm what the executor handed it. */
function echoHandler(): ComponentHandler {
  return (req: ComponentInput) =>
    Promise.resolve({
      output: {
        "urn:test:saw_input": req.input,
        "urn:test:saw_argument": req.argument,
      },
    });
}

function buildRegistry(): ComponentRegistry {
  const registry = new ComponentRegistry();
  registry.register(ECHO_IRI, echoHandler());
  return registry;
}

const noopMark = { fail(_: string) {} };

function buildRequest(
  contentType: string,
  input: Uint8Array,
  argument: Uint8Array,
): ComponentRequest {
  return create(ComponentRequestSchema, {
    componentIri: ECHO_IRI,
    contentType,
    input,
    argument,
  });
}

Deno.test("executeComponentRequest CBOR path round-trips", async () => {
  const registry = buildRegistry();
  const inputObj = { "urn:test:k": "input-value" };
  const argumentObj = { "urn:test:k": "arg-value" };
  const req = buildRequest(
    "application/eigon+cbor",
    encodeResource(inputObj),
    encodeResource(argumentObj),
  );

  const resp = await executeComponentRequest(req, registry, noopMark);
  assertEquals(resp.success, true);
  const decoded = decodeResource(resp.output);
  assertEquals(decoded["urn:test:saw_input"], inputObj);
  assertEquals(decoded["urn:test:saw_argument"], argumentObj);
});

Deno.test(
  "executeComponentRequest JSON fallback decodes/encodes via JSON when content_type is application/eigon+json",
  async () => {
    const registry = buildRegistry();
    const inputObj = { "urn:test:k": "input-value" };
    const argumentObj = { "urn:test:k": "arg-value" };
    const req = buildRequest(
      "application/eigon+json",
      TEXT_ENCODER.encode(JSON.stringify(inputObj)),
      TEXT_ENCODER.encode(JSON.stringify(argumentObj)),
    );

    const resp = await executeComponentRequest(req, registry, noopMark);
    assertEquals(resp.success, true);
    // JSON branch encodes output as JSON, not CBOR.
    const decoded = JSON.parse(TEXT_DECODER.decode(resp.output));
    assertEquals(decoded["urn:test:saw_input"], inputObj);
    assertEquals(decoded["urn:test:saw_argument"], argumentObj);
  },
);

Deno.test(
  "executeComponentRequest treats empty content_type as JSON (pre-18e clients)",
  async () => {
    const registry = buildRegistry();
    const inputObj = { "urn:test:k": "v" };
    const argumentObj = {};
    const req = buildRequest(
      "",
      TEXT_ENCODER.encode(JSON.stringify(inputObj)),
      TEXT_ENCODER.encode(JSON.stringify(argumentObj)),
    );

    const resp = await executeComponentRequest(req, registry, noopMark);
    assertEquals(resp.success, true);
    // Should be JSON-encoded since fallback path was taken.
    const decoded = JSON.parse(TEXT_DECODER.decode(resp.output));
    assertEquals(decoded["urn:test:saw_input"], inputObj);
    assertEquals(decoded["urn:test:saw_argument"], argumentObj);
  },
);

Deno.test(
  "executeComponentRequest returns success=false for an unknown component",
  async () => {
    const registry = new ComponentRegistry();
    let failedKind: string | undefined;
    const captureMark = {
      fail(kind: string) {
        failedKind = kind;
      },
    };
    const req = buildRequest(
      "application/eigon+cbor",
      new Uint8Array(),
      new Uint8Array(),
    );

    const resp = await executeComponentRequest(req, registry, captureMark);
    assertEquals(resp.success, false);
    assertEquals(failedKind, "unknown_component");
  },
);

/** Count occurrences of CBOR tag 27182 (0x6a2e → 0xd9 0x6a 0x2e) on the wire. */
function countJsonTags(bytes: Uint8Array): number {
  let count = 0;
  for (let i = 0; i + 2 < bytes.length; i++) {
    if (bytes[i] === 0xd9 && bytes[i + 1] === 0x6a && bytes[i + 2] === 0x2e) {
      count++;
    }
  }
  return count;
}

Deno.test(
  "encodeResource stamps CBOR tag 27182 on core:json payloads without double-tagging or tagging embedded resources",
  () => {
    const problem = {
      "@id": "urn:eigenius:demo:assay:pk_decay",
      "urn:eigenius:core:is_a": ["urn:eigenius:julia:diffeq:OdeProblem"],
      "urn:eigenius:julia:diffeq:parameters_kv": {
        k_elim: 0.5,
        nested: { solver: "Tsit5", flags: ["fma", "det"] },
      },
      "urn:test:embedded": {
        "urn:eigenius:core:is_a": ["urn:test:Sub"],
        "urn:test:label": "nested-resource",
        "urn:eigenius:runtime:numerical_metadata": {
          host_kernel: "linux-6.6",
          fma_enabled: true,
        },
      },
    };

    const bytes = encodeResource([problem]);
    // Exactly two tagged values: `parameters_kv` (outer only, never double-tagged
    // on `nested`) and `numerical_metadata` inside the untagged embedded resource.
    assertEquals(
      countJsonTags(bytes),
      2,
      "expected exactly two CBOR tag 27182 markers",
    );

    const decoded = decodeResource(bytes);
    assertEquals(decoded, [problem]);
  },
);

Deno.test(
  "encodeResource tags opaque JSON elements inside arrays while leaving embedded resource elements untagged",
  () => {
    const doc = {
      "@id": "urn:test:arrays",
      "urn:test:json_items": [
        { name: "alpha", weight: 1 },
        { name: "beta", weight: 2 },
      ],
      "urn:test:embedded_items": [
        { "urn:test:label": "first" },
        { "urn:test:label": "second" },
      ],
    };

    const bytes = encodeResource(doc);
    assertEquals(countJsonTags(bytes), 2);
    assertEquals(decodeResource(bytes), doc);
  },
);

Deno.test(
  "encodeResource leaves empty property objects and top-level empty objects untagged",
  () => {
    const withEmptyProp = {
      "@id": "urn:test:empty-prop",
      "urn:test:empty": {},
    };
    assertEquals(
      countJsonTags(encodeResource(withEmptyProp)),
      0,
      "empty property object must stay untagged for EmptyObject parity with eigon_json",
    );
    assertEquals(countJsonTags(encodeResource({})), 0);
  },
);

Deno.test(
  "encodeResource treats IRI-shaped keys over 512 UTF-8 bytes as opaque JSON",
  () => {
    const asciiTooLong = "urn:test:" + "a".repeat(504); // 513 UTF-8 bytes
    const utf8TooLong = "urn:test:" + "é".repeat(260); // 269 chars, 529 UTF-8 bytes
    const doc = {
      "@id": "urn:test:long-keys",
      "urn:test:ascii_long": { [asciiTooLong]: 1 },
      "urn:test:utf8_long": { [utf8TooLong]: 2 },
    };

    const bytes = encodeResource(doc);
    assertEquals(countJsonTags(bytes), 2);
    assertEquals(decodeResource(bytes), doc);
  },
);

Deno.test(
  "executeComponentRequest forwards raw CBOR inputBytes on CBOR requests and omits them on JSON requests",
  async () => {
    let capturedInputBytes: Uint8Array | undefined;
    let capturedArgBytes: Uint8Array | undefined;
    let capturedAdditionalBytes: Uint8Array[] | undefined;

    const registry = new ComponentRegistry();
    registry.register(ECHO_IRI, (req: ComponentInput) => {
      capturedInputBytes = req.inputBytes;
      capturedArgBytes = req.argumentBytes;
      capturedAdditionalBytes = req.additionalInputBytes;
      return Promise.resolve({ output: { "urn:test:ok": true } });
    });

    const rawInput = encodeResource({ "urn:test:k": "in" });
    const rawArg = encodeResource({ "urn:test:k": "arg" });
    const rawExtra = encodeResource({ "urn:test:k": "extra" });
    const cborReq = create(ComponentRequestSchema, {
      componentIri: ECHO_IRI,
      contentType: "application/eigon+cbor",
      input: rawInput,
      argument: rawArg,
      additionalInputs: [rawExtra],
    });

    const cborResp = await executeComponentRequest(cborReq, registry, noopMark);
    assertEquals(cborResp.success, true);
    assertEquals(capturedInputBytes, rawInput);
    assertEquals(capturedArgBytes, rawArg);
    assertEquals(capturedAdditionalBytes, [rawExtra]);

    const jsonReq = buildRequest(
      "application/eigon+json",
      TEXT_ENCODER.encode(JSON.stringify({ "urn:test:k": "in" })),
      TEXT_ENCODER.encode(JSON.stringify({ "urn:test:k": "arg" })),
    );
    const jsonResp = await executeComponentRequest(jsonReq, registry, noopMark);
    assertEquals(jsonResp.success, true);
    assertEquals(capturedInputBytes, undefined);
    assertEquals(capturedArgBytes, undefined);
    assertEquals(capturedAdditionalBytes, undefined);
  },
);

/**
 * Construct a 1-entry CBOR map `{ [key]: Tag(27182, value) }` directly on the
 * wire, mimicking canonical Eigon-CBOR from the kernel for shapes that a
 * shape-based JS re-encode would otherwise alter (e.g. `Value::Json(Array)`
 * like `runtime:source_tree` or an IRI-keyed `Value::Json(Object)`).
 */
function rawCborMapWithTaggedValue(key: string, value: unknown): Uint8Array {
  const keyBytes = rawCborEncode(key);
  const valBytes = rawCborEncode(value);
  const out = new Uint8Array(1 + keyBytes.length + 3 + valBytes.length);
  out[0] = 0xa1; // 1-entry CBOR map
  out.set(keyBytes, 1);
  out.set([0xd9, 0x6a, 0x2e], 1 + keyBytes.length); // CBOR tag 27182
  out.set(valBytes, 1 + keyBytes.length + 3);
  return out;
}

function makeStubAddon(
  overrides: Partial<RuntimeSubstrateAddon>,
): RuntimeSubstrateAddon {
  const unimplemented = () => {
    throw new Error("unexpected addon call in test");
  };
  return {
    registerTestLanguageRuntime: unimplemented,
    registerJuliaLanguageRuntime: unimplemented,
    registerLeanLanguageRuntime: unimplemented,
    registerRLanguageRuntime: unimplemented,
    registerOciToolRuntime: unimplemented,
    dispatchRunRuntimeScript: unimplemented,
    dispatchCallRuntimeMethod: unimplemented,
    dispatchExternalInstitution: unimplemented,
    listRegisteredLanguages: () => [],
    ...overrides,
  };
}

Deno.test(
  "RunRuntimeScript forwards raw CBOR input/argument/additional/output bytes verbatim through executeComponentRequest",
  async () => {
    // Shapes that would be altered by a lossy decode -> re-encode round-trip:
    // 1. Value::Json(Array) (like runtime:source_tree)
    // 2. IRI-keyed Value::Json(Object)
    const rawInput = rawCborMapWithTaggedValue(
      "urn:eigenius:runtime:source_tree",
      [{ path: "src/Main.jl", content_base64: "bW9kdWxlIE1haW4gZW5k" }],
    );
    const rawArg = encodeResource({
      "urn:eigenius:runtime:language": "julia",
      "urn:eigenius:runtime:source": "println(1)",
    });
    const rawExtra = rawCborMapWithTaggedValue(
      "urn:eigenius:runtime:numerical_metadata",
      { "urn:blas:vendor": "openblas" },
    );
    const rawOutput = rawCborMapWithTaggedValue(
      "urn:eigenius:runtime:runtime_metrics",
      { "urn:metric:wall_ms": 12.5 },
    );

    let sawInput: Uint8Array | undefined;
    let sawArg: Uint8Array | undefined;
    let sawAdditional: Uint8Array[] | undefined;

    const addon = makeStubAddon({
      dispatchRunRuntimeScript(input, argument, additionalInputs) {
        sawInput = input;
        sawArg = argument;
        sawAdditional = additionalInputs;
        return Promise.resolve({
          output: rawOutput,
          partialInvocation: new Uint8Array(),
        });
      },
    });

    const registry = new ComponentRegistry();
    registry.register(
      RUN_RUNTIME_SCRIPT_IRI,
      createRunRuntimeScriptHandler(addon),
    );

    const req = create(ComponentRequestSchema, {
      componentIri: RUN_RUNTIME_SCRIPT_IRI,
      contentType: "application/eigon+cbor",
      input: rawInput,
      argument: rawArg,
      additionalInputs: [rawExtra],
    });

    const resp = await executeComponentRequest(req, registry, noopMark);
    assertEquals(resp.success, true);
    assertEquals(sawInput, rawInput);
    assertEquals(sawArg, rawArg);
    assertEquals(sawAdditional, [rawExtra]);
    assertEquals(resp.output, rawOutput);
  },
);

Deno.test(
  "CallRuntimeMethod forwards raw CBOR input/argument/output bytes verbatim and falls back to encodeResource on direct calls",
  async () => {
    const rawInput = rawCborMapWithTaggedValue(
      "urn:eigenius:runtime:source_tree",
      [{ path: "src/Pkg.jl", content_base64: "YQ==" }],
    );
    const rawArg = encodeResource({
      "urn:eigenius:runtime:language": "julia",
      "urn:eigenius:runtime:method_name": "solve",
    });
    const rawOutput = rawCborMapWithTaggedValue(
      "urn:eigenius:runtime:numerical_metadata",
      { "urn:blas:vendor": "openblas" },
    );

    let sawInput: Uint8Array | undefined;
    let sawArg: Uint8Array | undefined;

    const addon = makeStubAddon({
      dispatchCallRuntimeMethod(input, argument) {
        sawInput = input;
        sawArg = argument;
        return Promise.resolve({
          output: rawOutput,
          partialInvocation: new Uint8Array(),
        });
      },
    });

    const handler = createCallRuntimeMethodHandler(addon);
    const registry = new ComponentRegistry();
    registry.register(CALL_RUNTIME_METHOD_IRI, handler);

    // 1. Through executeComponentRequest (CBOR): bytes flow verbatim both ways.
    const req = create(ComponentRequestSchema, {
      componentIri: CALL_RUNTIME_METHOD_IRI,
      contentType: "application/eigon+cbor",
      input: rawInput,
      argument: rawArg,
    });
    const resp = await executeComponentRequest(req, registry, noopMark);
    assertEquals(resp.success, true);
    assertEquals(sawInput, rawInput);
    assertEquals(sawArg, rawArg);
    assertEquals(resp.output, rawOutput);

    // 2. Direct JS handler invocation without `*Bytes`: falls back to
    //    `encodeResource`, tagging opaque `core:json` objects on the wire.
    const directOut = await handler({
      input: {
        "urn:eigenius:julia:diffeq:parameters_kv": { k_elim: 0.5 },
      },
      argument: {
        "urn:eigenius:runtime:language": "julia",
        "urn:eigenius:runtime:method_name": "solve",
      },
    });
    assertEquals(countJsonTags(sawInput!), 1);
    assertEquals(directOut.outputBytes, rawOutput);
  },
);
