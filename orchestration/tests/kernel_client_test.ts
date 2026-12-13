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

import { assert, assertEquals } from "@std/assert";
import { extractRowBytes, KernelClient } from "../src/client/kernel_client.ts";
import { decodeResource, encodeResource } from "../src/codec/cbor.ts";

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

// ---------------------------------------------------------------------------
// In-process unit tests (always run in CI — no kernel binary needed)
// ---------------------------------------------------------------------------

Deno.test(
  "extractRowBytes preserves CBOR tag 27182 on core:json values inside query rows",
  () => {
    const row1 = {
      "urn:eigenius:query:row:config": {
        k_elim: 0.5,
        nested: { solver: "Tsit5" },
      },
      "urn:eigenius:query:row:embedded": {
        "urn:test:label": "nested-resource",
      },
    };
    const row2 = {
      "urn:eigenius:query:row:config": {
        host_kernel: "linux-6.6",
        fma_enabled: true,
      },
    };

    const resultDoc = [
      {
        "@id": "urn:eigenius:query:result:test",
        "urn:eigenius:core:is_a": ["urn:eigenius:query:ResultSet"],
        "urn:eigenius:query:rows": [row1, row2],
      },
    ];

    const docBytes = encodeResource(resultDoc);
    const rows = extractRowBytes(docBytes);
    assertEquals(rows.length, 2);

    // Each extracted row must still carry tag 27182 for its opaque JSON field
    // (and must not tag the embedded resource in row1).
    assertEquals(countJsonTags(rows[0]), 1);
    assertEquals(countJsonTags(rows[1]), 1);
    assertEquals(decodeResource(rows[0]), row1);
    assertEquals(decodeResource(rows[1]), row2);
  },
);

// ---------------------------------------------------------------------------
// Cross-language TS (cbor-x) <-> Rust (eigon_cbor) live kernel e2e test
// ---------------------------------------------------------------------------

const REPO_ROOT = new URL("../../", import.meta.url);
const KERNEL_BIN = new URL("./target/debug/eigenius", REPO_ROOT).pathname;

async function checkLiveKernelPrerequisites(): Promise<string | null> {
  const readPerm = Deno.permissions.querySync({ name: "read" });
  const runPerm = Deno.permissions.querySync({ name: "run" });
  if (readPerm.state !== "granted" || runPerm.state !== "granted") {
    return "requires --allow-read and --allow-run (run via `deno task test`)";
  }
  try {
    await Deno.stat(KERNEL_BIN);
  } catch {
    return `missing kernel binary (run \`cargo build\`): ${KERNEL_BIN}`;
  }
  return null;
}

function pickPort(): number {
  const listener = Deno.listen({ port: 0 });
  const port = (listener.addr as Deno.NetAddr).port;
  listener.close();
  return port;
}

async function waitFor(
  check: () => Promise<boolean>,
  { timeoutMs = 20_000, intervalMs = 100, label = "condition" } = {},
): Promise<void> {
  const start = performance.now();
  while (performance.now() - start < timeoutMs) {
    try {
      if (await check()) return;
    } catch {
      // retry until ready
    }
    await new Promise((r) => setTimeout(r, intervalMs));
  }
  throw new Error(`timed out waiting for ${label}`);
}

Deno.test({
  name:
    "e2e: KernelClient round-trips core:json over Eigon-CBOR against real kernel and rejects empty objects",
  sanitizeOps: false,
  sanitizeResources: false,
  async fn() {
    const missing = await checkLiveKernelPrerequisites();
    if (missing) {
      console.warn(`skipping live kernel CBOR e2e: ${missing}`);
      return;
    }

    const port = pickPort();
    const env = { ...Deno.env.toObject() };
    // Ensure purely in-memory kernel regardless of caller shell environment.
    delete env.EIGENIUS_DB;

    const child = new Deno.Command(KERNEL_BIN, {
      args: ["serve", "--port", String(port)],
      env,
      stdout: "piped",
      stderr: "piped",
    }).spawn();

    // Drain stdio so the child process can never block on a full pipe buffer.
    const stderrLines: string[] = [];
    const drain = async (
      stream: ReadableStream<Uint8Array>,
      collect?: string[],
    ) => {
      const dec = new TextDecoder();
      for await (const chunk of stream) {
        if (collect) collect.push(dec.decode(chunk));
      }
    };
    const stdoutDone = drain(child.stdout);
    const stderrDone = drain(child.stderr, stderrLines);

    try {
      const client = new KernelClient(`http://127.0.0.1:${port}`);
      await waitFor(async () => (await client.health()).healthy, {
        label: `kernel health on port ${port}`,
      });

      const configValue = {
        k_elim: 0.5,
        nested: { solver: "Tsit5", flags: ["fma", "det"] },
      };
      const itemsValue = [
        { name: "alpha", weight: 1 },
        { name: "beta", weight: 2 },
      ];
      const embeddedValue = {
        "urn:eigenius:core:is_a": ["urn:test:cborjson:Sub"],
        "urn:test:cborjson:label": "inner",
        "urn:test:cborjson:config": {
          host_kernel: "linux-6.6",
          fma_enabled: true,
        },
      };

      const doc = [
        {
          "@id": "urn:test:cborjson:Widget",
          "urn:eigenius:core:is_a": ["urn:eigenius:core:Class"],
          "urn:eigenius:core:short_name": "Widget",
          "urn:eigenius:core:description": "Test widget class for CBOR JSON",
        },
        {
          "@id": "urn:test:cborjson:Sub",
          "urn:eigenius:core:is_a": ["urn:eigenius:core:Class"],
          "urn:eigenius:core:short_name": "Sub",
          "urn:eigenius:core:description": "Embedded sub-resource class",
        },
        {
          "@id": "urn:test:cborjson:config",
          "urn:eigenius:core:is_a": ["urn:eigenius:core:Property"],
          "urn:eigenius:core:short_name": "config",
          "urn:eigenius:core:description": "Opaque JSON configuration",
          "urn:eigenius:core:data_type": "urn:eigenius:core:json",
        },
        {
          "@id": "urn:test:cborjson:items",
          "urn:eigenius:core:is_a": ["urn:eigenius:core:Property"],
          "urn:eigenius:core:short_name": "items",
          "urn:eigenius:core:description": "Array of opaque JSON items",
          "urn:eigenius:core:data_type": "urn:eigenius:core:value_array",
          "urn:eigenius:core:element_type": "urn:eigenius:core:json",
        },
        {
          "@id": "urn:test:cborjson:nested",
          "urn:eigenius:core:is_a": ["urn:eigenius:core:Property"],
          "urn:eigenius:core:short_name": "nested",
          "urn:eigenius:core:description": "Embedded resource property",
          "urn:eigenius:core:data_type": "urn:eigenius:core:resource",
          "urn:eigenius:core:class_types": ["urn:test:cborjson:Sub"],
        },
        {
          "@id": "urn:test:cborjson:label",
          "urn:eigenius:core:is_a": ["urn:eigenius:core:Property"],
          "urn:eigenius:core:short_name": "label",
          "urn:eigenius:core:description": "Label string",
          "urn:eigenius:core:data_type": "urn:eigenius:core:string",
        },
        {
          "@id": "urn:test:cborjson:w1",
          "urn:eigenius:core:is_a": ["urn:test:cborjson:Widget"],
          "urn:test:cborjson:config": configValue,
          "urn:test:cborjson:items": itemsValue,
          "urn:test:cborjson:nested": embeddedValue,
        },
      ];

      // 1. Load via CBOR (JS cbor-x -> Rust eigon_cbor::parse_document + Validator).
      const loadResp = await client.load(JSON.stringify(doc));
      assertEquals(
        loadResp.errors,
        [],
        `expected no validation errors, got: ${
          JSON.stringify(loadResp.errors)
        }`,
      );
      assertEquals(loadResp.success, true, "expected load to succeed");

      // 2. Inspect round-trips core:json, array of JSON objects, and embedded resource.
      const inspected = await client.inspect("urn:test:cborjson:w1");
      assertEquals(inspected.found, true);
      const decoded = decodeResource(inspected.resource);
      assertEquals(decoded["urn:test:cborjson:config"], configValue);
      assertEquals(decoded["urn:test:cborjson:items"], itemsValue);
      assertEquals(decoded["urn:test:cborjson:nested"], embeddedValue);

      // 3. Query exercises extractRowBytes against a real kernel ResultSet CBOR doc.
      const rows = await client.query(`
        USING NAMESPACE "urn:test:cborjson:"
        MATCH Widget(?w) { config: ?cfg }
        RETURN [] { config: ?cfg }
      `);
      assertEquals(rows.length, 1);
      assert(
        countJsonTags(rows[0]) >= 1,
        "extracted query row bytes must carry CBOR tag 27182 for core:json value",
      );
      const rowDecoded = decodeResource(rows[0]);
      const cfgKey = Object.keys(rowDecoded).find((k) =>
        k.endsWith(":row:config")
      );
      assert(
        cfgKey,
        `expected a *:row:config key in query row, got: ${
          JSON.stringify(rowDecoded)
        }`,
      );
      assertEquals(rowDecoded[cfgKey], configValue);

      // 4. Empty property object `{}` must be rejected by Rust eigon_cbor with
      //    EmptyObject (parity with eigon_json::parse_value).
      let emptyErr: string | undefined;
      try {
        const resp = await client.load(
          JSON.stringify({
            "@id": "urn:test:cborjson:w_empty",
            "urn:eigenius:core:is_a": ["urn:test:cborjson:Widget"],
            "urn:test:cborjson:config": {},
          }),
        );
        if (!resp.success) emptyErr = JSON.stringify(resp.errors);
      } catch (e) {
        emptyErr = e instanceof Error ? e.message : String(e);
      }
      assert(
        emptyErr && emptyErr.toLowerCase().includes("empty object"),
        `expected EmptyObject rejection from kernel, got: ${emptyErr}`,
      );
    } catch (e) {
      if (stderrLines.length > 0) {
        console.error("[kernel stderr]", stderrLines.join(""));
      }
      throw e;
    } finally {
      try {
        child.kill("SIGTERM");
      } catch {
        // already exited
      }
      await child.status;
      await Promise.allSettled([stdoutDone, stderrDone]);
    }
  },
});
