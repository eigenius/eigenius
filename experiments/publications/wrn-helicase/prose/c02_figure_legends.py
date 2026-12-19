"""Controlled-English (CNL) rendering of all 14 Figure and Extended Data Figure
titles and panel legends (`188` source discourse units in `02-figures.txt`)
for Chan et al., Nature 2019.

Follows `docs/method/controlled-english-style-guide.md`:
- Telegraphic caption fragments (`a, IB.`, `Hollow triangles: chromosomal breaks.`) are expanded
  into complete declarative sentences in the CNL register.
- Subject-matter measured values (log fold-changes, durations, scale bars, percentiles) are preserved.
- Test statistics (`P = …`, `Q = …`, `n = …`) are routed out to the statistical chain layers while
  preserving the qualitative statistical comparison or test family in the sentence.
"""

from __future__ import annotations

from typing import Dict, List

FIGURE_LEGENDS_CNL: Dict[str, List[str]] = {
    # ── Figure 1 (7 units) ───────────────────────────────────────────────────────────────────────
    "#fig1.p0.s0": [
        "Genome-scale functional genomic screening identifies genes that are synthetic-lethal with MSI.",
    ],
    "#fig1.p1.s0": [
        "Figure 1a shows a schematic of the dependency analyses.",
    ],
    "#fig1.p1.s1": [
        "Cell lines were grouped by genomic feature.",
    ],
    "#fig1.p1.s2": [
        "Dependency scores were analyzed to identify feature-specific genetic dependencies.",
    ],
    "#fig1.p1.s3": [
        "Figure 1b plots cell lines by deletion count and by the fraction of deletions in microsatellite regions.",
    ],
    "#fig1.p1.s4": [
        "Figure 1b indicates MSI classifications from next-generation sequencing and multiplex PCR.",
    ],
    "#fig1.p1.s5": [
        "Figure 1c plots false-discovery-rate Q values against mean dependency differences between MSI and MSS cell lines in project Achilles.",
        "Figure 1c also plots false-discovery-rate Q values against mean dependency differences in project DRIVE.",
    ],
    # ── Extended Data Figure 1 (12 units) ────────────────────────────────────────────────────────
    "#ed-fig1.p0.s0": [
        "Functional genomic screening identifies WRN as a selective dependency in MSI cells.",
    ],
    "#ed-fig1.p1.s0": [
        "Extended Data Figure 1a plots screened cell lines by deletion count and by the fraction of deletions in microsatellite regions.",
    ],
    "#ed-fig1.p1.s1": [
        "Color indicates loss of MMR genes in Extended Data Figure 1a.",
    ],
    "#ed-fig1.p1.s2": [
        "Extended Data Figure 1b plots false-discovery-rate Q values against mean dependency differences for PCR-classified cell lines in project Achilles.",
        "Extended Data Figure 1b also plots false-discovery-rate Q values for PCR-classified cell lines in project DRIVE.",
    ],
    "#ed-fig1.p1.s3": [
        "Extended Data Figure 1c plots dependency scores of each RecQ helicase in MSI and MSS cell lines from project Achilles.",
        "Extended Data Figure 1c also plots RecQ helicase dependency scores from project DRIVE.",
    ],
    "#ed-fig1.p1.s4": [
        "Wilcoxon rank-sum tests evaluated dependency differences for WRN, RECQL and BLM.",
        "Wilcoxon rank-sum tests also evaluated dependency differences for RECQL5 and RECQL4.",
    ],
    "#ed-fig1.p1.s5": [
        "The lower hinge represents the 25th percentile.",
        "The upper hinge represents the 75th percentile.",
    ],
    "#ed-fig1.p1.s6": [
        "Whiskers extend from each hinge to extreme values within 1.5 interquartile ranges.",
    ],
    "#ed-fig1.p1.s7": [
        "Extended Data Figure 1d shows sensitivity and positive predictive value for each biomarker relationship.",
    ],
    "#ed-fig1.p1.s8": [
        "Extended Data Figure 1e shows dependency score distributions for canonical biomarker relationships.",
    ],
    "#ed-fig1.p1.s9": [
        "Colored regions represent density estimates.",
    ],
    "#ed-fig1.p1.s10": [
        "A dashed horizontal line indicates the dependency threshold for cell lines.",
        "Extended Data Figure 1e compares hotspot mutants in KRAS, BRAF and PIK3CA against other cell lines.",
    ],
    # ── Extended Data Figure 2 (12 units) ────────────────────────────────────────────────────────
    "#ed-fig2.p0.s0": [
        "MSI cells from MSI-predominant lineages possess greater mutational burden and greater WRN dependency.",
    ],
    "#ed-fig2.p1.s0": [
        "Extended Data Figure 2a plots WRN dependency scores across lineages subclassified by MSI status and MSS status.",
    ],
    "#ed-fig2.p1.s1": [
        "The lower hinge represents the 25th percentile.",
        "The upper hinge represents the 75th percentile.",
    ],
    "#ed-fig2.p1.s2": [
        "Whiskers extend from each hinge to extreme values within 1.5 interquartile ranges.",
    ],
    "#ed-fig2.p1.s3": [
        "Extended Data Figure 2b shows microsatellite deletion counts in MSS cell lines, infrequent-lineage MSI cell lines and predominant-lineage MSI cell lines.",
    ],
    "#ed-fig2.p1.s4": [
        "A Wilcoxon test compared microsatellite deletion counts between lineage groups.",
    ],
    "#ed-fig2.p1.s5": [
        "The lower hinge represents the 25th percentile.",
        "The upper hinge represents the 75th percentile.",
    ],
    "#ed-fig2.p1.s6": [
        "Whiskers extend from each hinge to extreme values within 1.5 interquartile ranges.",
    ],
    "#ed-fig2.p1.s7": [
        "Extended Data Figure 2c plots MSI cell lines by average WRN dependency score and microsatellite deletion count.",
    ],
    "#ed-fig2.p1.s8": [
        "Lineages are labeled by color in Extended Data Figure 2c.",
    ],
    "#ed-fig2.p1.s9": [
        "Extended Data Figure 2d plots MSI cell lines from MSI-predominant lineages by average WRN dependency score and microsatellite deletion count.",
    ],
    "#ed-fig2.p1.s10": [
        "Lineages are labeled by color in Extended Data Figure 2d.",
    ],
    # ── Extended Data Figure 3 (12 units) ────────────────────────────────────────────────────────
    "#ed-fig3.p0.s0": [
        "WRN depletion preferentially impairs the viability of MSI cells.",
    ],
    "#ed-fig3.p1.s0": [
        "Extended Data Figure 3a shows an immunoblot.",
    ],
    "#ed-fig3.p1.s1": [
        "Extended Data Figure 3a measures WRN levels and GAPDH levels 4 days after sgRNA transduction.",
    ],
    "#ed-fig3.p1.s2": [
        "Extended Data Figure 3b shows relative viability after sgRNA transduction in a competitive growth assay.",
    ],
    "#ed-fig3.p1.s3": [
        "Center values represent means with standard errors across biological replicates.",
    ],
    "#ed-fig3.p1.s4": [
        "Two-way ANOVA compared WRN sgRNAs against negative controls at day 10.",
    ],
    "#ed-fig3.p1.s5": [
        "Extended Data Figure 3c shows a clonogenic assay after shRNA transduction.",
    ],
    "#ed-fig3.p1.s6": [
        "The hairpin RNA shRFP served as a non-targeting negative control.",
        "The hairpin RNA shPSMD2 served as a pan-essential control.",
        "The hairpin RNA shWRN1 targeted WRN.",
        "The hairpin RNA shWRN2 targeted WRN.",
    ],
    "#ed-fig3.p1.s7": [
        "Extended Data Figure 3d shows relative staining intensity of the clonogenic assay.",
    ],
    "#ed-fig3.p1.s8": [
        "Plotted values represent means with standard errors across technical replicates.",
    ],
    "#ed-fig3.p1.s9": [
        "Extended Data Figure 3 shows representative data from one experiment.",
    ],
    "#ed-fig3.p1.s10": [
        "The validation experiments were performed three times.",
    ],
    # ── Figure 2 (18 units) ──────────────────────────────────────────────────────────────────────
    "#fig2.p0.s0": [
        "WRN is a synthetic-lethal partner with MSI.",
    ],
    "#fig2.p1.s0": [
        "Figure 2a shows relative cell viability 8 days after sgRNA transduction.",
    ],
    "#fig2.p1.s1": [
        "Negative controls on chromosome 2 included the guide RNA sgCh2-2 and the guide RNA sgCh2-4.",
    ],
    "#fig2.p1.s2": [
        "Pan-essential controls included the guide RNA sgPolR2D and the guide RNA sgMyc.",
    ],
    "#fig2.p1.s3": [
        "Figure 2a used the guide RNA sgWRN1, the guide RNA sgWRN2 and the guide RNA sgWRN3 against WRN.",
    ],
    "#fig2.p1.s4": [
        "The left portion of Figure 2b shows an immunoblot.",
    ],
    "#fig2.p1.s5": [
        "The immunoblot measures WRN levels and GAPDH levels in cell line KM12 expressing WRN cDNA.",
    ],
    "#fig2.p1.s6": [
        "The right portion of Figure 2b shows an immunoblot.",
    ],
    "#fig2.p1.s7": [
        "The immunoblot measures WRN levels after sgRNA transduction.",
    ],
    "#fig2.p1.s8": [
        "Figure 2c shows relative viability 9 days after sgRNA transduction in Cas9-expressing cell line KM12 with GFP or WRN cDNA.",
    ],
    "#fig2.p1.s9": [
        "Figure 2d shows xenograft growth of cell line KM12 under doxycycline induction of the hairpin RNA shWRN1.",
        "Figure 2d also shows control xenograft growth with the hairpin RNA shWRN1-C911 or without doxycycline.",
    ],
    "#fig2.p1.s10": [
        "Figure 2e shows an immunoblot of xenograft lysates.",
    ],
    "#fig2.p1.s11": [
        "Figure 2e measures WRN, gamma-H2AX and GAPDH levels in xenografts of cell line KM12.",
    ],
    "#fig2.p1.s12": [
        "Figure 2f shows representative images of the organoid CCLF-CORE-0001-T with a 200 μm scale bar.",
        "Figure 2g shows relative viability of the organoid CCLF-CORE-0001-T 9 days after shRNA induction.",
    ],
    "#fig2.p1.s13": [
        "Plotted values represent means with standard errors across biological replicates and xenograft tumors.",
    ],
    "#fig2.p1.s14": [
        "Figure 2 evaluated viability comparisons with two-way ANOVA and two-tailed t-tests.",
        "Figure 2 evaluated xenograft growth rates with likelihood-ratio tests.",
    ],
    "#fig2.p1.s15": [
        "Figure 2 shows representative data from one experiment.",
    ],
    "#fig2.p1.s16": [
        "Viability assays in Figure 2 were performed three times.",
        "Immunoblot and organoid experiments in Figure 2 were performed twice.",
        "Figure 2d was performed once.",
    ],
    # ── Extended Data Figure 4 (20 units) ────────────────────────────────────────────────────────
    "#ed-fig4.p0.s0": [
        "WRN depletion preferentially induces cell cycle arrest and apoptosis in MSI cells.",
    ],
    "#ed-fig4.p1.s0": [
        "Extended Data Figure 4a shows the flow-cytometry gating strategy.",
    ],
    "#ed-fig4.p1.s1": [
        "Cell cycle analyses excluded debris using forward-scatter area and side-scatter area profiles.",
        "Cell cycle analyses also excluded dead cells using scatter profiles.",
    ],
    "#ed-fig4.p1.s2": [
        "Singlets were identified from forward-scatter area and forward-scatter height profiles.",
    ],
    "#ed-fig4.p1.s3": [
        "Singlets were analyzed for DAPI staining intensity and EdU-647 staining intensity.",
    ],
    "#ed-fig4.p1.s4": [
        "Staining intensity of EdU-647-positive cells was higher than staining intensity of unstained cells.",
        "EdU-647-positive cells were classified as S-phase cells.",
    ],
    "#ed-fig4.p1.s5": [
        "EdU-647-negative cells were classified as G1-phase cells or G2-M-phase cells from DNA content.",
    ],
    "#ed-fig4.p1.s6": [
        "Apoptosis analyses excluded debris using forward-scatter area and side-scatter area profiles.",
    ],
    "#ed-fig4.p1.s7": [
        "Remaining cells were analyzed for Annexin V staining intensity and propidium iodide staining intensity.",
    ],
    "#ed-fig4.p1.s8": [
        "Staining intensity of Annexin V-positive cells was higher than staining intensity of unstained cells.",
        "Staining intensity of propidium iodide-positive cells was higher than staining intensity of unstained cells.",
    ],
    "#ed-fig4.p1.s9": [
        "Cells negative for Annexin V and propidium iodide were classified as viable cells.",
        "Annexin V-positive cells negative for propidium iodide were classified as early apoptotic cells.",
        "Propidium iodide-positive cells were classified as late apoptotic or dead cells.",
    ],
    "#ed-fig4.p1.s10": [
        "Extended Data Figure 4b shows cell cycle evaluation 4 days after sgRNA transduction.",
    ],
    "#ed-fig4.p1.s11": [
        "Two-way ANOVA compared the guide RNA sgCh2-2 against WRN sgRNAs for the percentage of S-phase cells.",
    ],
    "#ed-fig4.p1.s12": [
        "Extended Data Figure 4c shows Annexin V and propidium iodide staining 7 days after sgRNA transduction.",
    ],
    "#ed-fig4.p1.s13": [
        "Two-way ANOVA compared the guide RNA sgCh2-2 against WRN sgRNAs for the percentage of dying or dead cells.",
    ],
    "#ed-fig4.p1.s14": [
        "Extended Data Figure 4d shows Annexin V staining 4 and 8 days after shRNA transduction.",
        "Extended Data Figure 4d also shows propidium iodide staining 4 and 8 days after shRNA transduction.",
    ],
    "#ed-fig4.p1.s15": [
        "Two-way ANOVA compared the hairpin RNA shRFP against WRN shRNAs in cell line SW837 and cell line KM12.",
    ],
    "#ed-fig4.p1.s16": [
        "Extended Data Figure 4 presents three biological replicates in tandem.",
    ],
    "#ed-fig4.p1.s17": [
        "Extended Data Figure 4 shows representative data from one experiment.",
    ],
    "#ed-fig4.p1.s18": [
        "The flow-cytometry experiments were performed twice.",
    ],
    # ── Figure 3 (10 units) ──────────────────────────────────────────────────────────────────────
    "#fig3.p0.s0": [
        "WRN depletion in MSI cells induces cell cycle arrest, apoptosis and a p53 response.",
    ],
    "#fig3.p1.s0": [
        "Figure 3a plots GSEA enrichment scores in WRN-depleted cell line OVK18 against WRN-depleted cell line SW48.",
    ],
    "#fig3.p1.s1": [
        "Figure 3a shows Hallmark signature enrichment plots for WRN-depleted cell line OVK18.",
        "Figure 3a also shows Hallmark signature enrichment plots for WRN-depleted cell line SW48.",
    ],
    "#fig3.p1.s2": [
        "Figure 3b shows phospho-p53 immunofluorescence after sgRNA transduction with a 50 μm scale bar.",
    ],
    "#fig3.p1.s3": [
        "Figure 3c shows nuclear phospho-p53 staining intensity per cell.",
    ],
    "#fig3.p1.s4": [
        "Box plots show the 25th percentile, the median and the 75th percentile.",
        "Error bars indicate the 1st percentile and the 99th percentile.",
        "Dots represent outliers.",
    ],
    "#fig3.p1.s5": [
        "A contrast test of least-squares means compared mean log intensity changes after WRN knockout between MSI cells and MSS cells.",
    ],
    "#fig3.p1.s6": [
        "The mean log fold-change in cell line KM12 was 0.21.",
        "The mean log fold-change in cell line SW48 was 0.10.",
        "The mean log fold-change in cell line SW620 was 0.034.",
    ],
    "#fig3.p1.s7": [
        "Figure 3 shows representative data from one experiment.",
    ],
    "#fig3.p1.s8": [
        "Immunofluorescence experiments in Figure 3 were performed twice.",
        "The sequencing experiment in Figure 3a was performed once.",
    ],
    # ── Extended Data Figure 5 (20 units) ────────────────────────────────────────────────────────
    "#ed-fig5.p0.s0": [
        "WRN depletion activates a p53 response in MSI cells.",
    ],
    "#ed-fig5.p1.s0": [
        "Extended Data Figure 5a shows phospho-p53 immunofluorescence after sgRNA transduction in ovarian cell lines with a 50 μm scale bar.",
    ],
    "#ed-fig5.p1.s1": [
        "Extended Data Figure 5b shows nuclear phospho-p53 staining intensity per cell after WRN knockout compared to control sgRNA.",
    ],
    "#ed-fig5.p1.s2": [
        "The mean log fold-change in cell line OVK18 was 0.059.",
        "The mean log fold-change in cell line ES2 was -0.037.",
    ],
    "#ed-fig5.p1.s3": [
        "A contrast test of least-squares means compared log fold-changes between cell line OVK18 and cell line ES2.",
    ],
    "#ed-fig5.p1.s4": [
        "Extended Data Figure 5c shows p21 immunofluorescence after sgRNA transduction in colon cell lines with a 50 μm scale bar.",
    ],
    "#ed-fig5.p1.s5": [
        "Cell line KM12 is a p53-impaired MSI cell line.",
    ],
    "#ed-fig5.p1.s6": [
        "Extended Data Figure 5d shows nuclear p21 staining intensity per cell.",
    ],
    "#ed-fig5.p1.s7": [
        "Contrast tests of least-squares means compared log fold-changes after WRN knockout in cell line SW48 against cell line SW620 or cell line KM12.",
    ],
    "#ed-fig5.p1.s8": [
        "The mean log fold-change in cell line SW48 was 0.13.",
        "The mean log fold-change in cell line SW620 was -0.016.",
        "The mean log fold-change in cell line KM12 was -0.032.",
    ],
    "#ed-fig5.p1.s9": [
        "Extended Data Figure 5e shows p21 immunofluorescence after sgRNA transduction in ovarian cell lines with a 50 μm scale bar.",
    ],
    "#ed-fig5.p1.s10": [
        "Extended Data Figure 5f shows nuclear p21 staining intensity per cell.",
    ],
    "#ed-fig5.p1.s11": [
        "A contrast test of least-squares means compared log fold-changes after WRN knockout between cell line OVK18 and cell line ES2.",
    ],
    "#ed-fig5.p1.s12": [
        "The mean log fold-change in cell line OVK18 was 0.157.",
        "The mean log fold-change in cell line ES2 was -0.010.",
    ],
    "#ed-fig5.p1.s13": [
        "Extended Data Figure 5g plots WRN dependency scores for MSS cell lines, infrequent-lineage MSI cell lines and predominant-lineage MSI cell lines stratified by p53 status.",
    ],
    "#ed-fig5.p1.s14": [
        "Box plots in Extended Data Figure 5 show the 25th percentile, the median and the 75th percentile.",
        "Error bars indicate the 1st percentile and the 99th percentile.",
    ],
    "#ed-fig5.p1.s15": [
        "In Extended Data Figure 5g, the lower hinge represents the 25th percentile.",
        "In Extended Data Figure 5g, the upper hinge represents the 75th percentile.",
    ],
    "#ed-fig5.p1.s16": [
        "Whiskers extend from each hinge to extreme values within 1.5 interquartile ranges.",
    ],
    "#ed-fig5.p1.s17": [
        "Extended Data Figure 5 shows representative data from one experiment.",
    ],
    "#ed-fig5.p1.s18": [
        "Immunofluorescence experiments in Extended Data Figure 5 were performed twice.",
    ],
    # ── Figure 4 (21 units) ──────────────────────────────────────────────────────────────────────
    "#fig4.p0.s0": [
        "WRN depletion in MSI cells leads to accumulation of double-stranded DNA breaks.",
    ],
    "#fig4.p1.s0": [
        "Figure 4a shows immunoblots of gamma-H2AX, phospho-Chk2 and total Chk2 levels after WRN knockout.",
        "Figure 4a also shows immunoblots of WRN and GAPDH levels after WRN knockout.",
    ],
    "#fig4.p1.s1": [
        "Etoposide generated double-stranded DNA breaks as a positive control.",
        "Hydroxyurea generated replication stress as a positive control.",
    ],
    "#fig4.p1.s2": [
        "Figure 4b shows gamma-H2AX immunofluorescence after sgRNA transduction with a 50 μm scale bar.",
    ],
    "#fig4.p1.s3": [
        "Figure 4c shows nuclear gamma-H2AX staining intensity per cell.",
    ],
    "#fig4.p1.s4": [
        "Box plots show the 25th percentile, the median and the 75th percentile.",
        "Error bars indicate the 1st percentile and the 99th percentile.",
    ],
    "#fig4.p1.s5": [
        "A contrast test of least-squares means compared mean log intensity changes after WRN knockout between MSI cells and MSS cells.",
    ],
    "#fig4.p1.s6": [
        "The mean log fold-change in cell line KM12 was 0.39.",
        "The mean log fold-change in cell line SW48 was 0.33.",
        "The mean log fold-change in cell line SW620 was -0.10.",
    ],
    "#fig4.p1.s7": [
        "Figure 4d shows telomere PNA-FISH of metaphase spreads with or without doxycycline induction of the hairpin RNA shWRN1.",
    ],
    "#fig4.p1.s8": [
        "Hollow triangles mark chromosomal breaks.",
    ],
    "#fig4.p1.s9": [
        "Filled triangles mark chromosomal fragments.",
    ],
    "#fig4.p1.s10": [
        "Figure 4e quantifies metaphase spread DNA damage patterns per cell across two independent experiments.",
    ],
    "#fig4.p1.s11": [
        "Figure 4f shows relative viability of cell line HCT116 with or without MMR restoration 7 days after shRNA transduction.",
    ],
    "#fig4.p1.s12": [
        "The hairpin RNA shRFP served as a negative control.",
    ],
    "#fig4.p1.s13": [
        "Pan-essential controls included the hairpin RNA shPSMD2 and the hairpin RNA shRPS6.",
    ],
    "#fig4.p1.s14": [
        "Figure 4f used the hairpin RNA shWRN1 and the hairpin RNA shWRN2 against WRN.",
    ],
    "#fig4.p1.s15": [
        "Plotted values represent means with standard errors across biological replicates.",
    ],
    "#fig4.p1.s16": [
        "A two-tailed t-test evaluated the percentage of cells with DNA damage in Figure 4e.",
        "Two-way ANOVA compared WRN shRNAs against the hairpin RNA shRFP in Figure 4f.",
    ],
    "#fig4.p1.s17": [
        "Figure 4a, Figure 4b, Figure 4c and Figure 4d show representative data from one experiment.",
        "Figure 4f shows representative data from one experiment.",
    ],
    "#fig4.p1.s18": [
        "Figure 4e shows data from two independent experiments.",
    ],
    "#fig4.p1.s19": [
        "All experiments in Figure 4 were performed twice.",
    ],
    # ── Extended Data Figure 6 (14 units) ────────────────────────────────────────────────────────
    "#ed-fig6.p0.s0": [
        "WRN depletion preferentially induces double-stranded DNA breaks in MSI cells.",
    ],
    "#ed-fig6.p1.s0": [
        "Extended Data Figure 6a shows nuclear gamma-H2AX foci per cell after sgRNA transduction in colon cell lines.",
    ],
    "#ed-fig6.p1.s1": [
        "Extended Data Figure 6b shows gamma-H2AX immunofluorescence after sgRNA transduction in ovarian cell lines.",
    ],
    "#ed-fig6.p1.s2": [
        "Extended Data Figure 6c shows nuclear gamma-H2AX staining intensity per cell after sgRNA transduction.",
    ],
    "#ed-fig6.p1.s3": [
        "A contrast test of least-squares means compared log fold-changes between cell line OVK18 and cell line ES2.",
    ],
    "#ed-fig6.p1.s4": [
        "The mean log fold-change in cell line OVK18 was 0.147.",
        "The mean log fold-change in cell line ES2 was 0.055.",
    ],
    "#ed-fig6.p1.s5": [
        "Box plots show the 25th percentile, the median and the 75th percentile.",
        "Error bars indicate the 1st percentile and the 99th percentile.",
    ],
    "#ed-fig6.p1.s6": [
        "Extended Data Figure 6d shows nuclear gamma-H2AX foci per cell after sgRNA transduction in ovarian cell lines.",
    ],
    "#ed-fig6.p1.s7": [
        "Extended Data Figure 6e shows fluorescence of Apple-53BP1 foci in colon cell lines expressing truncated Apple-53BP1.",
    ],
    "#ed-fig6.p1.s8": [
        "Extended Data Figure 6f shows nuclear Apple-53BP1 foci per cell after sgRNA transduction in colon cell lines.",
    ],
    "#ed-fig6.p1.s9": [
        "Extended Data Figure 6g shows fluorescence of Apple-53BP1 foci after sgRNA transduction in ovarian cell lines expressing truncated Apple-53BP1.",
    ],
    "#ed-fig6.p1.s10": [
        "Extended Data Figure 6h shows nuclear Apple-53BP1 foci per cell in ovarian cell lines.",
    ],
    "#ed-fig6.p1.s11": [
        "Extended Data Figure 6 shows representative data from one experiment.",
    ],
    "#ed-fig6.p1.s12": [
        "All experiments in Extended Data Figure 6 were performed twice.",
    ],
    # ── Extended Data Figure 7 (8 units) ─────────────────────────────────────────────────────────
    "#ed-fig7.p0.s0": [
        "WRN depletion preferentially induces double-strand break responses in MSI cells.",
    ],
    "#ed-fig7.p1.s0": [
        "Extended Data Figure 7a shows phospho-ATM immunofluorescence after sgRNA transduction in colon cell lines.",
    ],
    "#ed-fig7.p1.s1": [
        "Extended Data Figure 7b shows nuclear phospho-ATM foci per cell after sgRNA transduction in colon cell lines.",
    ],
    "#ed-fig7.p1.s2": [
        "Extended Data Figure 7c shows phospho-ATM immunofluorescence after sgRNA transduction in ovarian cell lines.",
    ],
    "#ed-fig7.p1.s3": [
        "Extended Data Figure 7d shows nuclear phospho-ATM foci per cell after sgRNA transduction in ovarian cell lines.",
    ],
    "#ed-fig7.p1.s4": [
        "Extended Data Figure 7e shows immunoblots of gamma-H2AX, phospho-Chk2 and total Chk2 levels after shRNA transduction.",
        "Extended Data Figure 7e also shows immunoblots of WRN and GAPDH levels after shRNA transduction.",
    ],
    "#ed-fig7.p1.s5": [
        "Extended Data Figure 7 shows representative data from one experiment.",
    ],
    "#ed-fig7.p1.s6": [
        "All experiments in Extended Data Figure 7 were performed twice.",
    ],
    # ── Extended Data Figure 8 (11 units) ────────────────────────────────────────────────────────
    "#ed-fig8.p0.s0": [
        "WRN protein is preferentially recruited to DNA in MSI cells.",
    ],
    "#ed-fig8.p1.s0": [
        "Extended Data Figure 8a shows telomere PNA-FISH of metaphase spreads with or without doxycycline induction of the hairpin RNA shWRN1.",
    ],
    "#ed-fig8.p1.s1": [
        "Hollow triangles mark chromosomal breaks.",
    ],
    "#ed-fig8.p1.s2": [
        "Filled triangles mark chromosomal fragments.",
    ],
    "#ed-fig8.p1.s3": [
        "Extended Data Figure 8b shows WRN immunofluorescence after transduction of the hairpin RNA shWRN1 or the hairpin RNA shWRN1-C911.",
    ],
    "#ed-fig8.p1.s4": [
        "Extended Data Figure 8c shows WRN immunofluorescence with a 20 μm scale bar.",
    ],
    "#ed-fig8.p1.s5": [
        "Extended Data Figure 8d analyzes colocalization of WRN with the nucleolar marker fibrillarin using Pearson colocalization coefficients.",
    ],
    "#ed-fig8.p1.s6": [
        "Plotted values represent means with standard errors across five biological replicates.",
    ],
    "#ed-fig8.p1.s7": [
        "Two-tailed t-tests evaluated colocalization differences between MSI cells and MSS cells.",
    ],
    "#ed-fig8.p1.s8": [
        "Extended Data Figure 8 shows representative data from one experiment.",
    ],
    "#ed-fig8.p1.s9": [
        "All experiments in Extended Data Figure 8 were conducted twice.",
    ],
    # ── Extended Data Figure 9 (7 units) ─────────────────────────────────────────────────────────
    "#ed-fig9.p0.s0": [
        "Paralog dependencies alone cannot explain the synthetic-lethal relationship between WRN and MSI.",
        "Hypermutation alone cannot explain the synthetic-lethal relationship between WRN and MSI.",
    ],
    "#ed-fig9.p1.s0": [
        "Extended Data Figure 9a plots linear model effect sizes against significance.",
        "Each linear model tested the association between WRN dependency and MSI status.",
        "Each linear model controlled for individual gene loss.",
    ],
    "#ed-fig9.p1.s1": [
        "The dependency difference would equal 0 if loss of a single gene fully explained the WRN dependency in MSI cells.",
    ],
    "#ed-fig9.p1.s2": [
        "Red points highlight genes whose loss events are predominantly insertion or deletion mutations.",
    ],
    "#ed-fig9.p1.s3": [
        "Extended Data Figure 9b plots average WRN dependency scores for MSS cell lines and MSI cell lines stratified by POLE mutation status.",
    ],
    "#ed-fig9.p1.s4": [
        "The lower hinge represents the 25th percentile.",
        "The upper hinge represents the 75th percentile.",
    ],
    "#ed-fig9.p1.s5": [
        "Whiskers extend from each hinge to extreme values within 1.5 interquartile ranges.",
    ],
    # ── Extended Data Figure 10 (16 units) ───────────────────────────────────────────────────────
    "#ed-fig10.p0.s0": [
        "MMR deficiency contributes to WRN dependency.",
    ],
    "#ed-fig10.p1.s0": [
        "Extended Data Figure 10a shows a flow-cytometric host cell reactivation assay measuring repair of a plasmid mismatch reporter to quantify MMR activity.",
    ],
    "#ed-fig10.p1.s1": [
        "Two-tailed t-tests evaluated MMR activity differences in parental and chromosome-transferred cell line HCT116.",
    ],
    "#ed-fig10.p1.s2": [
        "Two-way ANOVA evaluated MMR activity after MLH1 knockout in MMR-restored cell line HCT116.",
    ],
    "#ed-fig10.p1.s3": [
        "Plotted values represent means with standard errors from three independent experiments.",
    ],
    "#ed-fig10.p1.s4": [
        "Extended Data Figure 10b shows immunoblots of gamma-H2AX, WRN and GAPDH levels after shRNA transduction in cell line HCT116.",
        "Extended Data Figure 10b also shows immunoblots of MLH1 and MSH3 levels in cell line HCT116.",
    ],
    "#ed-fig10.p1.s5": [
        "Extended Data Figure 10c shows relative viability of cell line HCT116 derivatives 7 days after shRNA transduction.",
    ],
    "#ed-fig10.p1.s6": [
        "Two-way ANOVA evaluated viability differences across isogenic derivatives of cell line HCT116.",
    ],
    "#ed-fig10.p1.s7": [
        "Plotted values represent means with standard errors across six biological replicates.",
    ],
    "#ed-fig10.p1.s8": [
        "Extended Data Figure 10d shows immunoblots of gamma-H2AX, WRN and GAPDH levels after shRNA transduction in cell line HCT116 derivatives.",
        "Extended Data Figure 10d also shows immunoblots of MLH1 and MSH3 levels in cell line HCT116 derivatives.",
    ],
    "#ed-fig10.p1.s9": [
        "Extended Data Figure 10e shows a fifteen-day clonogenic assay after shRNA transduction.",
    ],
    "#ed-fig10.p1.s10": [
        "Extended Data Figure 10f shows relative staining intensity of the clonogenic assay.",
    ],
    "#ed-fig10.p1.s11": [
        "Two-way ANOVA evaluated clonogenic survival differences across isogenic derivatives of cell line HCT116.",
    ],
    "#ed-fig10.p1.s12": [
        "Plotted values represent means with standard errors across three biological replicates.",
    ],
    "#ed-fig10.p1.s13": [
        "Extended Data Figure 10b, Extended Data Figure 10c, Extended Data Figure 10d, Extended Data Figure 10e and Extended Data Figure 10f show representative data from one experiment.",
    ],
    "#ed-fig10.p1.s14": [
        "Immunoblot, viability and clonogenic experiments in Extended Data Figure 10 were conducted twice.",
        "The host-cell reactivation assay in Extended Data Figure 10a was conducted three times.",
    ],
}
