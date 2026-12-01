#!/usr/bin/env python3
"""Build `wrn-glossary.txt` (`--glossary-source` for `prose-to-esl --full-glossary`).

Combines:
1. Canonical Schwartz-Hearst `long form (SHORT)` definitions for every biomedical,
   experimental, and statistical abbreviation used across Chan et al. (2019), ensuring
   `augment_document_only` grounds each short form to its chain-resident WordNet/UMLS
   noun class rather than falling back to an opaque `doc:unk_*` individual.
2. Normalized plain text of `PMC6580861.xml` (`wrn-document-model.json` paragraphs) so
   every native parenthetical definition in the source article is also visible to Stage A.
"""

from __future__ import annotations

import json
from pathlib import Path

PROSE_DIR = Path(__file__).resolve().parent
DOC_JSON = PROSE_DIR / "wrn-document-model.json"
OUT_GLOSSARY = PROSE_DIR / "wrn-glossary.txt"

# Explicit Schwartz-Hearst `long form (SHORT)` definitions for abbreviations in Chan et al. 2019.
# Every short form's letters appear in order in its long form, whose head noun is attested in
# WordNet / UMLS so Stage A grounds the abbreviation to a typed nominal category.
CANONICAL_ABBREVIATIONS = [
    "microsatellite instability (MSI)",
    "microsatellite stability (MSS)",
    "microsatellite (MS)",
    "DNA mismatch repair (MMR)",
    "deficient DNA mismatch repair (dMMR)",
    "double-strand break (DSB)",
    "double-strand breaks (DSBs)",
    "single-nucleotide variant (SNV)",
    "insertion deletion (indel)",
    "immune checkpoint blockade (ICB)",
    "poly ADP-ribose polymerase 1 (PARP1)",
    "RNA interference (RNAi)",
    "short hairpin RNA (shRNA)",
    "short hairpin RNAs (shRNAs)",
    "single guide RNA (sgRNA)",
    "single guide RNAs (sgRNAs)",
    "complementary DNA (cDNA)",
    "messenger RNA (mRNA)",
    "peptide nucleic acid (PNA)",
    "next-generation sequencing (NGS)",
    "polymerase chain reaction (PCR)",
    "whole exome sequencing (WES)",
    "whole genome sequencing (WGS)",
    "reverse phase protein array (RPPA)",
    "single nucleotide polymorphism (SNP)",
    "transcripts per million (TPM)",
    "gene set enrichment analysis (GSEA)",
    "false discovery rate (FDR)",
    "interquartile range (IQR)",
    "positive predictive value (PPV)",
    "log fold change (LFC)",
    "standard error of the mean (SEM)",
    "analysis of variance (ANOVA)",
    "immunofluorescence (IF)",
    "immunoblotting (IB)",
    "immunohistochemistry (IHC)",
    "fluorescence in situ hybridization (FISH)",
    "host cell reactivation (HCR)",
    "propidium iodide (PI)",
    "fetal bovine serum (FBS)",
    "phosphate buffered saline (PBS)",
    "bovine serum albumin (BSA)",
    "room temperature (RT)",
    "relative centrifugal force (RCF)",
    "displacement loop (D-loop)",
    "displacement loops (D-loops)",
    "colorectal cancer (CRC)",
    "Cancer Cell Line Encyclopedia (CCLE)",
    "Gene Expression Omnibus (GEO)",
    "American Type Culture Collection (ATCC)",
    "Dana-Farber Cancer Institute (DFCI)",
    "Institutional Animal Care and Use Committee (IACUC)",
    "SCID hairless outbred (SHO)",
]


def normalize_ascii(text: str) -> str:
    return (
        text.replace("ɣ", "gamma-")
        .replace("γ", "gamma-")
        .replace("ɑ", "alpha")
        .replace("α", "alpha")
        .replace("β", "beta")
        .replace("µ", "u")
        .replace("μ", "u")
        .replace("–", "-")
        .replace("−", "-")
        .replace("—", " - ")
        .replace("’", "'")
        .replace("‘", "'")
        .replace("“", '"')
        .replace("”", '"')
    )


def main() -> None:
    doc = json.loads(DOC_JSON.read_text())
    lines = [
        "Glossary definitions for Chan et al., Nature 2019 (PMC6580861).",
        "",
    ]
    for item in CANONICAL_ABBREVIATIONS:
        lines.append(f"This study examines {item}.")
    lines.append("")
    for pm in doc["paragraphs"]:
        lines.append(normalize_ascii(pm["text"]))
    OUT_GLOSSARY.write_text("\n".join(lines) + "\n")
    print(
        f"Wrote {OUT_GLOSSARY.name}: {len(CANONICAL_ABBREVIATIONS)} canonical definitions + "
        f"{len(doc['paragraphs'])} normalized source paragraphs."
    )


if __name__ == "__main__":
    main()
