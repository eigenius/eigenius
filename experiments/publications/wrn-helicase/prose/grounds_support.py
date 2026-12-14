#!/usr/bin/env python3
"""What each conclusion rests on, read from the kernel's support export.

`grounds-support.json` is written by `validate-esl-chain --emit-support` (see README.md). It
holds, for every `justification:Conclusion` in the stack, the support of its grounds term: the
alternative leaf-sets, any one of which carries the conclusion. Ground combinations (non-empty
subsets of `{verified, observed, declared}`), the switches a reader can toggle, and which
argument node a sentence depends on are all read from it here. Nothing in this module restates
the algebra or grades grounds on a linear scale; it only projects leaf sets from the export.

    alternatives(iri)   minimal alternatives, each a frozenset of leaf IRIs, with every observed
                        leaf's provenance sources added (a sample set extracted from a table
                        falls when the table is switched off)
    grounds(iri)        frozenset subset of {"verified", "observed", "declared"} across alternatives
    combo(iri)          canonical combination key (7 non-empty subsets of GROUND_ATOMS)
    requires(a, b)      does every alternative of `a` contain some alternative of `b`
    stack()             layers and resources of the validated stack the export was read from
"""

from __future__ import annotations

from collections.abc import Iterable
import json
from functools import lru_cache
from pathlib import Path

SUPPORT_JSON = Path(__file__).resolve().parent / "grounds-support.json"

# Canonical primitive ground order for combination keys (2^3 - 1 = 7 non-empty subsets:
# verified, observed, declared, verified_observed, verified_declared, observed_declared,
# verified_observed_declared). These are orthogonal ground kinds, never a linear grade.
GROUND_ATOMS = ("verified", "observed", "declared")
READOUT_BRIDGE_PREFIX = "urn:eigenius:pub:wrn-bridge:readout_claim_"

PREFIXES = {
    "urn:eigenius:pub:wrn:lit:": "wrnlit:",
    "urn:eigenius:pub:wrn-bridge:": "wrn_bridge:",
    "urn:eigenius:pub:wrn-doc:": "wdoc:",
    "urn:eigenius:pub:wrn:": "wrn:",
    "urn:eigenius:ingest:file:": "file:",
}


def sorted_grounds(grounds: Iterable[str]) -> list[str]:
    """Return active ground atoms in canonical `(verified, observed, declared)` order."""
    present = set(grounds)
    parts = [g for g in GROUND_ATOMS if g in present]
    if not parts:
        raise ValueError(f"empty or unknown ground set: {grounds!r}")
    return parts


def ground_combo(grounds: Iterable[str]) -> str:
    """Canonical key for one of the 7 non-empty subsets of `{verified, observed, declared}`."""
    return "_".join(sorted_grounds(grounds))


def curie(iri: str) -> str:
    for full, short in PREFIXES.items():
        if iri.startswith(full):
            local = iri[len(full) :]
            return short + (local[:12] + "…" if short == "file:" else local)
    return iri


def expand(c: str) -> str:
    for full, short in PREFIXES.items():
        if c.startswith(short):
            return full + c[len(short) :]
    return c


@lru_cache(maxsize=1)
def _export() -> dict:
    return json.loads(SUPPORT_JSON.read_text())


def stack() -> dict[str, int]:
    """`{"layers": n, "resources": m}` of the run that wrote the export."""
    return dict(_export()["stack"])


class Support:
    """The export plus the nodes that are single leaves rather than conclusions."""

    def __init__(self, extra_leaves: dict[str, str] | None = None) -> None:
        data = _export()
        self.lineage: dict[str, list[str]] = data["lineage"]
        self.declared_kind: dict[str, str] = dict(data["declared"])
        self.ground: dict[str, str] = {}
        self._raw: dict[str, list[frozenset[str]]] = {}
        for iri, alts in data["support"].items():
            for alt in alts:
                for leaf in alt:
                    self.ground[leaf["iri"]] = leaf["ground"]
            self._raw[iri] = [frozenset(leaf["iri"] for leaf in alt) for alt in alts]
        # A node that is one leaf (a literature claim, the hypothesis, the pinned table).
        for iri, ground in (extra_leaves or {}).items():
            self._raw[iri] = [frozenset([iri])]
            self.ground.setdefault(iri, ground)
            if ground == "declared":
                self.declared_kind.setdefault(iri, "premise")
        for sources in self.lineage.values():
            for s in sources:
                self.ground.setdefault(s, "observed")

    def has(self, iri: str) -> bool:
        return iri in self._raw

    def closure(self, leaves: frozenset[str]) -> frozenset[str]:
        out = set(leaves)
        for leaf in leaves:
            out.update(self.lineage.get(leaf, ()))
        return frozenset(out)

    @lru_cache(maxsize=None)
    def raw_alternatives(self, iri: str) -> tuple[frozenset[str], ...]:
        """Minimal alternatives as the term cites them, no provenance added."""
        return _minimal(self._raw[iri])

    @lru_cache(maxsize=None)
    def alternatives(self, iri: str) -> tuple[frozenset[str], ...]:
        return _minimal([self.closure(a) for a in self._raw[iri]])

    def leaves(self, iri: str) -> list[str]:
        seen: dict[str, None] = {}
        for alt in self.alternatives(iri):
            for leaf in sorted(alt):
                seen.setdefault(leaf)
        return list(seen)

    def alternative_grounds(self, alt: frozenset[str]) -> frozenset[str]:
        """Subset of `{"verified", "observed", "declared"}` cited by one alternative.

        A prose claim's linguistic readout bridge (`wrn_bridge:readout_claim_*`) aligns the
        chain proposition with the sentence's parsed EigenTT proposition; discounting that
        alignment declaration leaves the evidential ground set of the chain leaves it reads
        (so a sentence resting directly on `observed` dataset bytes projects `{"observed"}`).
        """
        substantive = frozenset(
            self.ground[l] for l in alt if not l.startswith(READOUT_BRIDGE_PREFIX)
        )
        return substantive or frozenset(self.ground[l] for l in alt)

    def grounds(self, iri: str) -> frozenset[str]:
        """Union of ground atoms across all minimal alternatives of `iri`."""
        return frozenset().union(*(self.alternative_grounds(a) for a in self.raw_alternatives(iri)))

    def combo(self, iri: str) -> str:
        """Canonical 7-combination key across all minimal alternatives of `iri`."""
        return ground_combo(self.grounds(iri))

    def requires(self, a: str, b: str) -> bool:
        """Every alternative of `a` contains some alternative of `b`."""
        return all(any(alt_b <= alt_a for alt_b in self.alternatives(b)) for alt_a in self.alternatives(a))

    def uses(self, alt_a: frozenset[str], b: str) -> bool:
        """This alternative contains some alternative of `b`."""
        return any(alt_b <= alt_a for alt_b in self.alternatives(b))


def _minimal(alts: list[frozenset[str]]) -> tuple[frozenset[str], ...]:
    """Drop repeats and supersets; keep first-seen order (the term's preferred branch first)."""
    unique = list(dict.fromkeys(alts))
    return tuple(a for a in unique if not any(o < a for o in unique))
