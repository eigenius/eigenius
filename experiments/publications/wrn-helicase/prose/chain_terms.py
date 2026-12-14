#!/usr/bin/env python3
"""Read the grounds term of a `justification:Conclusion` out of the chain layers.

A chain conclusion is written as

    justification:grounds_judgement =
        holds( eigentt:logic_kernel,
               type_expr(alias N1 = E1, N2 = E2 in TERM),
               type_expr(justification:Grounds( PROP )) );

and a conclusion that builds on another one inlines that conclusion's term, because a grounds
term has no constructor that cites a conclusion by IRI. `block(curie)` returns the alias list,
the term and the proposition as written; `Block.prefixed` renames the aliases so one block can
be inlined into another without a name clash. `applied(curie)` builds the term of one plan or
program declaration applied to its recorded inputs. The prose bridge builder takes every term
a sentence rests on from these two, so the chain is the only place a term is written.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from functools import lru_cache
from pathlib import Path

CHAIN_DIR = Path(__file__).resolve().parent.parent / "chain"
PROSE_DIR = Path(__file__).resolve().parent
WRN = "urn:eigenius:pub:wrn:"

_IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


def _skip_string(s: str, j: int) -> int:
    """s[j] == '"'; index just past the closing quote."""
    j += 1
    while s[j] != '"':
        j += 2 if s[j] == "\\" else 1
    return j + 1


def strip_comments(s: str) -> str:
    out, j, n = [], 0, len(s)
    while j < n:
        if s[j] == '"':
            k = _skip_string(s, j)
            out.append(s[j:k])
            j = k
        elif s.startswith("//", j):
            k = s.find("\n", j)
            j = n if k < 0 else k
        else:
            out.append(s[j])
            j += 1
    return "".join(out)


def match_paren(s: str, i: int) -> int:
    """s[i] == '('; index of the matching ')'."""
    depth, j = 0, i
    while True:
        c = s[j]
        if c == '"':
            j = _skip_string(s, j)
            continue
        if c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
            if depth == 0:
                return j
        j += 1


def split_top(s: str, sep: str = ",") -> list[str]:
    """Split at occurrences of `sep` outside parentheses and string literals."""
    out, depth, j, start = [], 0, 0, 0
    while j < len(s):
        c = s[j]
        if c == '"':
            j = _skip_string(s, j)
            continue
        if c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
        elif depth == 0 and s.startswith(sep, j):
            out.append(s[start:j])
            j += len(sep)
            start = j
            continue
        j += 1
    out.append(s[start:])
    return [x.strip() for x in out]


def call_args(s: str, i: int = 0) -> tuple[int, list[str]]:
    """`s[i:]` starts with `name(`; (index past the closing paren, the arguments)."""
    p = s.index("(", i)
    e = match_paren(s, p)
    return e + 1, split_top(s[p + 1 : e])


def _top_level_in(s: str) -> int:
    """Index of the `in` keyword that closes an alias list."""
    depth, j = 0, 0
    while j < len(s):
        c = s[j]
        if c == '"':
            j = _skip_string(s, j)
            continue
        if c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
        elif depth == 0 and s.startswith("in", j) and not (s[j - 1].isalnum() or s[j - 1] == "_"):
            after = s[j + 2 : j + 3]
            if not (after.isalnum() or after == "_"):
                return j
        j += 1
    raise ValueError("alias list without `in`")


def _squash(s: str) -> str:
    return re.sub(r"\s+", " ", s).strip()


def rename(expr: str, mapping: dict[str, str]) -> str:
    """Rename alias identifiers in `expr`, leaving string literals and qualified names alone."""
    out, j, n = [], 0, len(expr)
    while j < n:
        c = expr[j]
        if c == '"':
            k = _skip_string(expr, j)
            out.append(expr[j:k])
            j = k
            continue
        m = _IDENT.match(expr, j)
        if m:
            word = m.group(0)
            qualified = (j > 0 and expr[j - 1] == ":") or expr[m.end() : m.end() + 1] == ":"
            out.append(mapping.get(word, word) if not qualified else word)
            j = m.end()
            continue
        out.append(c)
        j += 1
    return "".join(out)


@dataclass(frozen=True)
class Block:
    """A grounds term: alias bindings in order, the term over them, and its proposition."""

    aliases: tuple[tuple[str, str], ...]
    term: str
    prop: str

    def prefixed(self, prefix: str) -> "Block":
        mapping = {name: prefix + name for name, _ in self.aliases}
        return Block(
            tuple((mapping[n], rename(e, mapping)) for n, e in self.aliases),
            rename(self.term, mapping),
            self.prop,
        )

    def alias_lines(self) -> list[str]:
        return [f"{n} = {e}" for n, e in self.aliases]

    def expanded(self) -> str:
        """The term with every alias substituted."""
        env: dict[str, str] = {}
        for name, expr in self.aliases:
            env[name] = "(" + rename(expr, env) + ")" if not expr.startswith('"') else rename(expr, env)
        return rename(self.term, env)


def _parse_type_expr(src: str) -> tuple[tuple[tuple[str, str], ...], str]:
    src = src.strip()
    assert src.startswith("type_expr("), src[:40]
    inner = src[len("type_expr(") : match_paren(src, len("type_expr"))].strip()
    if not re.match(r"alias\b", inner):
        return (), _squash(inner)
    body = inner[len("alias") :]
    cut = _top_level_in(body)
    bindings = []
    for binding in split_top(body[:cut]):
        name, expr = binding.split("=", 1)
        bindings.append((name.strip(), _squash(expr)))
    return tuple(bindings), _squash(body[cut + 2 :])


@lru_cache(maxsize=None)
def _layer_text(path: Path) -> str:
    return strip_comments(path.read_text(encoding="utf-8"))


def find_conclusion(curie: str) -> tuple[Path, int, int]:
    """(file, start, end) of the `resource … : justification:Conclusion { … }` text, comments kept."""
    pat = re.compile(r"^resource\s+%s\s*:\s*justification:Conclusion\s*\{" % re.escape(curie), re.M)
    for path in sorted(CHAIN_DIR.glob("*.esl")):
        raw = path.read_text(encoding="utf-8")
        m = pat.search(raw)
        if m:
            h = raw.index("holds(", m.end())
            close = match_paren(raw, h + len("holds"))
            end = raw.index("}", close) + 1
            return path, m.start(), end
    raise KeyError(curie)


def block(curie: str) -> Block:
    """The grounds term of chain conclusion `curie` (e.g. `wrn:concl_val_recomputed`)."""
    path, start, end = find_conclusion(curie)
    src = strip_comments(path.read_text(encoding="utf-8")[start:end])
    _, args = call_args(src, src.index("holds("))
    assert len(args) == 3, (curie, len(args))
    aliases, term = _parse_type_expr(args[1])
    type_aliases, typ = _parse_type_expr(args[2])
    assert typ.startswith("justification:Grounds("), (curie, typ[:60])
    prop = _squash(typ[len("justification:Grounds(") : match_paren(typ, len("justification:Grounds"))])
    prop = Block(type_aliases, prop, "").expanded() if type_aliases else prop
    return Block(aliases, term, prop)


def applied(curie: str) -> Block:
    """Declaration `curie` applied to each of its recorded inputs.

    A plan (`03`) or a wrapped-R program (`08a`) is declared as `Asserts(X1) -> … -> R`: run on
    these inputs it yields R. The block's term is
    `app(…app(declared(D, Asserts(X1) -> … -> R), observed(X1, Asserts(X1))), …)` and its
    proposition is R.
    """
    pat = re.compile(r"^resource\s+%s\s*:\s*justification:Declaration\s*\{" % re.escape(curie), re.M)
    for path in sorted(CHAIN_DIR.glob("*.esl")):
        text = _layer_text(path)
        m = pat.search(text)
        if not m:
            continue
        start = text.index("type_expr(", text.index("eigentt:proposition", m.end()))
        prop = _squash(text[start + len("type_expr(") : match_paren(text, start + len("type_expr"))])
        *antecedents, result = split_top(prop, "->")
        assert antecedents, (curie, prop)
        term = f'declared("{WRN}{curie.split(":", 1)[1]}", {prop})'
        for a in antecedents:
            assert a.startswith("core:Asserts("), (curie, a)
            term = f"app({term}, observed({a[len('core:Asserts('):-1]}, {a}))"
        return Block((), term, result)
    raise KeyError(curie)


def observed(iri: str) -> Block:
    """Recorded measurement or SHA-256-pinned dataset `iri` witnessed by `prov:ObservationTrace`."""
    candidates = list(sorted(CHAIN_DIR.glob("*.esl"))) + [PROSE_DIR / "wrn-program-inputs.esl"]
    found = False
    for path in candidates:
        text = _layer_text(path)
        ns = dict(re.findall(r'^namespace\s+(\w+)\s*=\s*"([^"]+)";', text, re.M))
        for m in re.finditer(r"resource\s+\S+\s*:\s*prov:ObservationTrace\s*\{([^}]+)\}", text):
            rm = re.search(r"prov:resource\s*=\s*([^;\n]+);", m.group(1))
            if not rm:
                continue
            raw = rm.group(1).strip()
            if raw.startswith('"') and raw.endswith('"'):
                resolved = raw[1:-1]
            elif ":" in raw:
                p, loc = raw.split(":", 1)
                resolved = f"{ns.get(p, p)}:{loc.strip(chr(39))}"
            else:
                resolved = raw
            if resolved == iri:
                found = True
                break
        if found:
            break
    if not found:
        raise KeyError(f"No prov:ObservationTrace on chain for {iri}")
    prop = f'core:Asserts("{iri}")'
    return Block((), f'observed("{iri}", {prop})', prop)


def render(curie: str, blk: Block) -> str:
    """ESL text of a conclusion carrying `blk`."""
    if blk.aliases:
        bindings = ",\n".join(f"            {n} = {e}" for n, e in blk.aliases)
        term = f"type_expr(alias\n{bindings}\n        in\n        {blk.term})"
    else:
        term = f"type_expr({blk.term})"
    return (
        f"resource {curie} : justification:Conclusion {{\n"
        "    // `holds(...)` is a VALUE of `eigentt:Judgement`, which this slot declares; its\n"
        "    // `term` and `type` arguments are declared `eigentt:Term`, so those are terms.\n"
        "    justification:grounds_judgement =\n"
        "        holds( eigentt:logic_kernel,\n"
        f"               {term},\n"
        "               type_expr(justification:Grounds(\n"
        f"                   {blk.prop} )) );\n"
        "}"
    )


def write(curie: str, blk: Block) -> None:
    """Replace conclusion `curie` in its chain layer with `blk`."""
    path, start, end = find_conclusion(curie)
    raw = path.read_text(encoding="utf-8")
    path.write_text(raw[:start] + render(curie, blk) + raw[end:], encoding="utf-8")
    _layer_text.cache_clear()


def all_conclusions() -> list[str]:
    out = []
    for path in sorted(CHAIN_DIR.glob("*.esl")):
        out += re.findall(r"^resource\s+(wrn:[A-Za-z0-9_]+)\s*:\s*justification:Conclusion\b", path.read_text(), re.M)
    return out


if __name__ == "__main__":
    for c in all_conclusions():
        b = block(c)
        print(f"{c:44s} {len(b.aliases):3d} aliases  {b.prop}")
