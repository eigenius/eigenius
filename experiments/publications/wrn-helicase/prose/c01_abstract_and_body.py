"""Controlled-English (CNL) rendering of the Abstract and Main Letter Body
(`#abstract.p0.s0` .. `#body.p15.s5`, 102 source discourse units) of Chan et al., Nature 2019.

Follows `docs/method/controlled-english-style-guide.md` (R1 < 31 tokens & one claim per sentence;
R2 preserve modals, hedges, qualifiers, and scope restrictions; R3 route test statistics and inline
callouts out while keeping subject-matter measured values) and incorporates the maintainer-verified
sentences from `experiments/parsing/expected-readings.tsv`, `experiments/parsing/quantities/corpus.tsv`,
and `experiments/publications/wrn-helicase/claims/corpus.tsv`.
"""

from __future__ import annotations

from typing import Dict, List

# Locator -> list of Controlled-English sentences (each < 31 tokens, no `:` / `;` / `(...)`).
ABSTRACT_AND_BODY_CNL: Dict[str, List[str]] = {
    # ── Abstract (8 units) ───────────────────────────────────────────────────────────────────────
    "#abstract.p0.s0": [
        "Synthetic lethality is an interaction between two genetic events.",
        "The co-occurrence of the two genetic events leads to cell death.",
        "Each genetic event alone does not lead to cell death.",
        "Scientists can exploit synthetic lethality for cancer therapeutics.",
    ],
    "#abstract.p0.s1": [
        "DNA repair processes are attractive synthetic-lethal targets.",
        "Many cancers exhibit an impairment of a DNA repair pathway.",
        "Pathway impairment can lead to dependence on specific repair proteins.",
    ],
    "#abstract.p0.s2": [
        "PARP1 inhibitors are successful in cancers with deficiencies in homologous recombination.",
        "The success of PARP1 inhibitors highlights the potential of synthetic-lethal therapy.",
    ],
    "#abstract.p0.s3": [
        "We hypothesized that other DNA repair defects would give rise to synthetic-lethal relationships.",
        "We queried dependencies in cancers with MSI.",
        "MSI results from deficient DNA mismatch repair.",
    ],
    "#abstract.p0.s4": [
        "We analyzed data from large-scale CRISPR knockout screens and RNAi silencing screens.",
        "We found that the RecQ DNA helicase WRN was selectively essential in MSI models in vitro and in vivo.",
        "WRN was dispensable in models of microsatellite-stable cancers.",
    ],
    "#abstract.p0.s5": [
        "Depletion of WRN induced double-stranded DNA breaks selectively in MSI models.",
        "Depletion of WRN promoted apoptosis and cell cycle arrest selectively in MSI models.",
    ],
    "#abstract.p0.s6": [
        "MSI cancer models required the helicase activity of WRN.",
        "MSI cancer models did not require the exonuclease activity of WRN.",
    ],
    "#abstract.p0.s7": [
        "The screening findings show that WRN is a synthetic-lethal vulnerability for MSI cancers.",
        "The screening findings show that WRN is a promising drug target for MSI cancers.",
    ],
    # ── Body p0: Introduction — MMR, MSI, Lynch syndrome, ICB (6 units) ──────────────────────────
    "#body.p0.s0": [
        "Defects in DNA mismatch repair promote a hypermutable state.",
        "The hypermutable state has frequent insertion or deletion mutations in nucleotide repeat regions.",
        "Nucleotide repeat regions are microsatellites.",
        "The hypermutable state also has single-nucleotide variant mutations.",
    ],
    "#body.p0.s1": [
        "MSI contributes to several cancers.",
        "MSI occurs in 15% of colon, 22% of gastric, 20-30% of endometrial and 12% of ovarian cancers.",
    ],
    "#body.p0.s2": [
        "MSI can arise from Lynch syndrome.",
        "Germline mutations in the MMR genes MSH2, MSH6, PMS2 or MLH1 cause Lynch syndrome.",
    ],
    "#body.p0.s3": [
        "More commonly, MSI cancers arise from somatic MMR inactivation.",
        "Somatic MMR inactivation typically arises from hypermethylation of the MLH1 promoter.",
    ],
    "#body.p0.s4": [
        "Although MSI is associated with notable responses to immune checkpoint blockade, 45-60% of MSI cancers do not respond to immune checkpoint blockade.",
        "The use of immune checkpoint blockade can be limited by toxicity.",
    ],
    "#body.p0.s5": [
        "Hence, MSI tumors need novel therapies.",
    ],
    # ── Body p1: Screening datasets & MSI classification (5 units) ───────────────────────────────
    "#body.p1.s0": [
        "We hypothesized that MSI and MMR deficiency may create vulnerabilities.",
        "We analyzed two independent large-scale cancer dependency datasets for genes that are selectively essential in MSI cancer cells.",
        "The two dependency datasets are project Achilles and project DRIVE.",
    ],
    "#body.p1.s1": [
        "Project Achilles screened 517 cell lines with a genome-scale CRISPR library.",
        "Project DRIVE analyzed 398 cell lines with an RNA interference library.",
        "The screening libraries define genes that were essential for proliferation and survival.",
        "Each screening library evaluated individual cancer cell lines.",
    ],
    "#body.p1.s2": [
        "We ascertained MSI status with next-generation sequencing.",
        "The sequencing quantified deletions and the fraction of deletions within microsatellite regions.",
        "We identified three groups of cell lines.",
        "The three groups are MSI lines, microsatellite-stable lines and indeterminate lines.",
    ],
    "#body.p1.s3": [
        "The NGS classifications were highly concordant with PCR-based MSI phenotyping and with predicted MMR deficiency.",
    ],
    "#body.p1.s4": [
        "The screening datasets represented 51 unique MSI cell lines and 541 unique MSS cell lines.",
        "Cell lines marked indeterminate were excluded from the totals.",
    ],
    # ── Body p2: WRN as top preferential dependency & biomarker comparison (4 units) ─────────────
    "#body.p2.s0": [
        "WRN encodes a RecQ DNA helicase.",
        "Project Achilles independently identified WRN as the top preferential dependency in MSI cell lines.",
        "Project DRIVE independently identified WRN as the top preferential dependency in MSI cell lines.",
    ],
    "#body.p2.s1": [
        "The WRN dependency findings remained true with PCR-based MSI classifications.",
    ],
    "#body.p2.s2": [
        "In contrast, the four other RecQ DNA helicases were not preferentially essential in MSI cell lines.",
    ],
    "#body.p2.s3": [
        "We evaluated MSI as a biomarker for WRN dependency.",
        "The MSI relationship compared favorably to other strong biomarkers for vulnerabilities.",
        "Activating KRAS mutations predict KRAS dependency.",
        "Activating BRAF mutations predict BRAF dependency.",
    ],
    # ── Body p3: Lineage stratification & microsatellite deletion load (8 units) ─────────────────
    "#body.p3.s0": [
        "MSI is most commonly observed in colorectal, endometrial, gastric and ovarian cancers.",
    ],
    "#body.p3.s1": [
        "MSI cell lines from the four predominant lineages showed greater dependence on WRN than MSS counterparts.",
    ],
    "#body.p3.s2": [
        "We also identified 14 MSI cell lines from rare lineages.",
        "The 14 rare-lineage MSI cell lines included 6 leukemia models, 2 prostate models and single models of other lineages.",
    ],
    "#body.p3.s3": [
        "However, the rare-lineage MSI cell lines were distinct.",
        "The rare-lineage MSI cell lines contained a median 0.56-fold fewer deletion mutations in microsatellite regions compared to typical lineages.",
    ],
    "#body.p3.s4": [
        "The rare-lineage MSI cell lines were less dependent on WRN than typical-lineage MSI models.",
        "The rare-lineage MSI cell lines possessed events that are predictive of MMR deficiency.",
    ],
    "#body.p3.s5": [
        "The specificity of MSI as a biomarker for WRN dependency improved within MSI-predominant lineages.",
    ],
    "#body.p3.s6": [
        "The lineage observations suggest that WRN dependency is not simply a result of MMR deficiency.",
        "WRN dependency may require specific lineages or a stronger mutation phenotype.",
    ],
    "#body.p3.s7": [
        "WRN dependency correlated with the number of microsatellite deletions across MSI cell lines.",
        "WRN dependency correlated with the number of microsatellite deletions in MSI cell lines from MSI-predominant lineages.",
    ],
    # ── Body p4: Wet-lab CRISPR/shRNA validation & cDNA rescue (8 units) ─────────────────────────
    "#body.p4.s0": [
        "We validated three sgRNAs targeting WRN by immunoblotting.",
        "Knockout of WRN was evaluated in five MSS and five MSI cell lines from MSI-predominant lineages with an eight-day viability assay.",
    ],
    "#body.p4.s1": [
        "Effects of WRN knockout were comparable to pan-essential controls in MSI cell lines.",
    ],
    "#body.p4.s2": [
        "WRN silencing in MSS models approximated negative controls targeting intergenic regions.",
    ],
    "#body.p4.s3": [
        "Similarly, WRN depletion impaired the viability of MSI cells in a ten-day competitive growth assay.",
        "WRN depletion had negligible effects on the viability of MSS cells in the competitive growth assay.",
    ],
    "#body.p4.s4": [
        "WRN silencing with shRNA impaired the viability of MSI cells.",
        "WRN silencing with shRNA did not impair the viability of MSS cells.",
    ],
    "#body.p4.s5": [
        "The guide RNA sgWRN-EIJ targets an exon-intron junction of WRN.",
        "The guide RNA sgWRN-EIJ silenced endogenous WRN.",
        "The guide RNA sgWRN-EIJ did not silence exogenous WRN cDNA.",
    ],
    "#body.p4.s6": [
        "The guide RNA sgWRN2 targets endogenous WRN and exogenous WRN cDNA.",
        "WRN cDNA rescued Cas9-expressing cell line KM12 from the guide RNA sgWRN-EIJ.",
        "WRN cDNA did not rescue Cas9-expressing cell line KM12 from the guide RNA sgWRN2.",
    ],
    "#body.p4.s7": [
        "The rescue data argue that the viability loss in MSI cells is attributable to WRN inactivation.",
    ],
    # ── Body p5: Enzymatic domain dissection — helicase vs exonuclease (5 units) ─────────────────
    "#body.p5.s0": [
        "The validation findings suggest that WRN inhibition could exploit WRN dependence in MSI cancers.",
    ],
    "#body.p5.s1": [
        "WRN protein functions as a 3'-5' exonuclease and a 3'-5' helicase.",
        "WRN participates in DNA repair, DNA replication and telomere maintenance.",
    ],
    "#body.p5.s2": [
        "The variant E84A is an exonuclease-dead mutant of WRN cDNA.",
        "The variant K577M is a helicase-dead mutant of WRN cDNA.",
        "We tested rescue of the guide RNA sgWRN-EIJ with mutant versions of WRN cDNA in cell line KM12.",
    ],
    "#body.p5.s3": [
        "Exonuclease inactivation did not attenuate the rescue.",
        "The rescue by exonuclease-dead WRN cDNA suggests that the exonuclease activity of WRN is dispensable.",
    ],
    "#body.p5.s4": [
        "In contrast, helicase inactivation prevented the rescue.",
        "The failure of helicase-dead WRN cDNA nominates the helicase domain as a candidate therapeutic target.",
    ],
    # ── Body p6: In vivo xenografts & patient-derived organoid (6 units) ─────────────────────────
    "#body.p6.s0": [
        "We validated WRN dependency in vivo with xenografts of cell line KM12.",
        "The hairpin RNA shWRN1 is a doxycycline-inducible shRNA targeting WRN.",
        "The hairpin RNA shWRN1-C911 is a seed-matched control shRNA with mutated central nucleotides.",
    ],
    "#body.p6.s1": [
        "Induction of the hairpin RNA shWRN1 significantly impaired tumor growth.",
        "Induction of the hairpin RNA shWRN1-C911 did not significantly impair tumor growth.",
    ],
    "#body.p6.s2": [
        "Induction of the hairpin RNA shWRN1 caused substantial depletion of WRN in vivo.",
    ],
    "#body.p6.s3": [
        "However, WRN levels recovered by three weeks.",
        "Tumor growth also recovered by three weeks.",
        "The recovery suggests that WRN re-expression was required to overcome induction of the hairpin RNA shWRN1.",
    ],
    "#body.p6.s4": [
        "A patient-derived organoid was generated from an MSI colon cancer.",
        "An shRNA targeting WRN impaired the viability of the patient-derived organoid.",
    ],
    "#body.p6.s5": [
        "The validation experiments demonstrate the synthetic-lethal relationship in vivo and in a patient-derived model.",
        "The validation experiments support WRN as a therapeutic target for MSI cancers.",
    ],
    # ── Body p7: Cell cycle arrest & apoptosis (4 units) ─────────────────────────────────────────
    "#body.p7.s0": [
        "We performed cell cycle analyses to investigate the basis of WRN dependency.",
    ],
    "#body.p7.s1": [
        "WRN silencing reduced the proportion of MSI cells in S phase.",
        "WRN silencing increased the proportion of MSI cells in G1 phase or G2-M phase.",
        "The cell cycle shifts suggest cell cycle arrest in G1 phase or G2-M phase.",
    ],
    "#body.p7.s2": [
        "Annexin V staining demonstrated induction of apoptosis and cell death in MSI cells after WRN silencing.",
        "Propidium iodide staining confirmed cell death in MSI cells after WRN silencing.",
    ],
    "#body.p7.s3": [
        "In contrast, MSS cell lines showed no significant increase in cell cycle arrest after WRN silencing.",
        "MSS cell lines showed no significant increase in cell death after WRN silencing.",
    ],
    # ── Body p8: Transcriptomics & p53 pathway modulation (9 units) ──────────────────────────────
    "#body.p8.s0": [
        "Messenger RNA sequencing of WRN silencing in MSI cells revealed downregulated G2-M checkpoint signatures and E2F target signatures.",
        "Messenger RNA sequencing of WRN silencing in MSI cells revealed upregulated apoptosis signatures.",
    ],
    "#body.p8.s1": [
        "Messenger RNA sequencing additionally revealed p53 activation in WRN-depleted MSI cells.",
    ],
    "#body.p8.s2": [
        "Immunofluorescence in MSI models after WRN silencing demonstrated increased phosphorylation of p53 at serine 15.",
        "Phosphorylation of p53 at serine 15 indicates p53 activation.",
    ],
    "#body.p8.s3": [
        "In contrast, phosphorylated p53 intensity changes in WRN-depleted MSS models were substantially weaker than intensity changes in MSI models.",
    ],
    "#body.p8.s4": [
        "WRN depletion in TP53 wild-type MSI cells increased protein levels of the kinase inhibitor p21.",
        "Increased p21 expression indicates p53 activation.",
    ],
    "#body.p8.s5": [
        "In contrast, MSS cells showed significantly weaker p21 changes after WRN silencing.",
        "TP53-mutant MSI cells also showed significantly weaker p21 changes after WRN silencing.",
    ],
    "#body.p8.s6": [
        "We re-evaluated the dependency data stratified by MSI status and p53 status.",
    ],
    "#body.p8.s7": [
        "Although p53-intact MSI cell lines were more sensitive to WRN loss than p53-impaired MSI cell lines, TP53 wild-type MSI cell lines depended on WRN.",
        "TP53-mutant MSI cell lines also depended on WRN.",
    ],
    "#body.p8.s8": [
        "WRN loss leads to p53 induction.",
        "The stratified dependency data suggest that p53 activity contributes to WRN dependence.",
        "The stratified dependency data suggest that p53 activity is not solely responsible for WRN dependence.",
    ],
    # ── Body p9: DNA double-strand breaks & DDR signaling (7 units) ──────────────────────────────
    "#body.p9.s0": [
        "Phosphorylation of p53 at serine 15 is mediated by the DNA-damage kinase ATM.",
        "Phosphorylation of p53 at serine 15 is mediated by the DNA-damage kinase ATR.",
        "Increased p53 phosphorylation suggested that WRN loss in MSI cells leads to DNA damage.",
    ],
    "#body.p9.s1": [
        "The DNA damage hypothesis is consistent with the roles of p53 and WRN in DNA repair.",
    ],
    "#body.p9.s2": [
        "Biallelic germline inactivation of WRN causes Werner syndrome.",
        "Werner syndrome features premature aging, increased cancer incidence and chromosomal aberrations.",
        "Chromosomal aberrations in Werner syndrome arise from impaired DNA repair and telomere shortening.",
    ],
    "#body.p9.s3": [
        "Gamma-H2AX foci are markers of double-stranded DNA breaks.",
        "53BP1 foci are markers of double-stranded DNA breaks.",
        "WRN silencing substantially increased gamma-H2AX foci and 53BP1 foci in MSI cells.",
        "WRN silencing did not substantially increase gamma-H2AX foci or 53BP1 foci in MSS cells.",
    ],
    "#body.p9.s4": [
        "WRN silencing increased phospho-ATM foci formation and Chk2 phosphorylation in MSI cells.",
        "Phospho-ATM foci indicate double-strand break responses that activate p53.",
        "Chk2 phosphorylation indicates double-strand break responses that activate p53.",
    ],
    "#body.p9.s5": [
        "An shRNA against WRN increased gamma-H2AX levels in MSI cells in vitro and in vivo.",
        "The shRNA confirmation argues that double-stranded DNA breaks are not solely a consequence of Cas9 activity.",
    ],
    "#body.p9.s6": [
        "Double-stranded DNA breaks are toxic to cells regardless of p53 status.",
        "Toxicity of double-stranded DNA breaks explains sensitivity of p53-impaired MSI cells to WRN depletion.",
    ],
    # ── Body p10: Telomere-FISH metaphase spreads & diffuse DSBs (6 units) ───────────────────────
    "#body.p10.s0": [
        "We examined metaphase spreads of two MSI and two MSS cell lines with telomere FISH 96 h after induction of the hairpin RNA shWRN1.",
    ],
    "#body.p10.s1": [
        "WRN participates in telomeric protection.",
        "We tested whether a telomere defect precipitates the synthetic-lethal relationship.",
    ],
    "#body.p10.s2": [
        "WRN silencing induced double-stranded DNA breaks and chromosomal fragmentation in MSI cells.",
        "WRN silencing did not induce chromosomal fragmentation in MSS cells.",
    ],
    "#body.p10.s3": [
        "However, we did not observe specific telomeric defects.",
        "We did not observe increased chromosomal end-to-end fusions or telomeric signal loss.",
    ],
    "#body.p10.s4": [
        "Many MSI cells showed chromosomal fragmentation after WRN silencing.",
        "Some viable MSI cells showed a small number of double-stranded DNA breaks.",
    ],
    "#body.p10.s5": [
        "The metaphase assay requires viable cells that cycle into metaphase.",
        "The metaphase data suggest that double-stranded DNA breaks precipitate the lethal effects of WRN loss.",
        "The metaphase data suggest that double-stranded DNA breaks are not merely a consequence of cell death.",
    ],
    # ── Body p11: Nucleolar vs nucleoplasmic WRN localization (4 units) ──────────────────────────
    "#body.p11.s0": [
        "Because telomere FISH revealed diffuse double-stranded DNA breaks in WRN-depleted MSI cells, we hypothesized that chromosomal loci require WRN for genomic stability in MSI cells.",
    ],
    "#body.p11.s1": [
        "We examined WRN localization by immunofluorescence.",
    ],
    "#body.p11.s2": [
        "We verified the specificity of WRN immunofluorescence staining.",
        "MSI cells showed predominantly dispersed WRN staining across the nucleoplasm.",
        "Colocalization of WRN with the nucleolar marker fibrillarin in MSS cells exceeded colocalization in MSI cells.",
        "Nucleoplasmic WRN staining in MSS cells was lower than nucleoplasmic WRN staining in MSI cells.",
    ],
    "#body.p11.s3": [
        "WRN responds to DNA damage by relocating from the nucleolus to the nucleoplasm.",
        "The localization data suggest that MSI cells recruit WRN to maintain genomic integrity.",
    ],
    # ── Body p12: Paralog loss & POLE hypermutation exclusion (5 units) ──────────────────────────
    "#body.p12.s0": [
        "We evaluated the relationship between MMR deficiency and WRN dependency.",
    ],
    "#body.p12.s1": [
        "We tested whether MSI causes recurrent inactivation of another gene that creates WRN dependency.",
    ],
    "#body.p12.s2": [
        "RPL22L1 was the second most significant dependency in MSI cell lines.",
        "Inactivating mutation of the paralog RPL22 creates RPL22L1 dependency in MSI cells.",
    ],
    "#body.p12.s3": [
        "Loss of any single gene did not account for the preferential dependency on WRN in MSI cell lines.",
    ],
    "#body.p12.s4": [
        "Cell lines with hypermutation from POLE mutations showed no increased WRN dependence.",
        "The POLE data suggest that hypermutability alone cannot account for WRN dependency.",
    ],
    # ── Body p13: Isogenic chromosome 3+5 MMR restoration & MLH1 KO (5 units) ────────────────────
    "#body.p13.s0": [
        "Cell line HCT116 is an MSI colorectal cancer cell line with mutations in MLH1 and MSH3.",
        "Introduction of chromosome 3 and chromosome 5 restored MMR activity in cell line HCT116.",
        "Chromosome 3 carries MLH1.",
        "Chromosome 5 carries MSH3.",
    ],
    "#body.p13.s1": [
        "WRN knockdown caused gamma-H2AX accumulation in parental cell line HCT116 and chromosome 2 control cells.",
        "WRN knockdown impaired the viability of parental cell line HCT116 and chromosome 2 control cells.",
    ],
    "#body.p13.s2": [
        "In contrast, transfer of chromosome 3 and chromosome 5 suppressed double-strand break accumulation in cell line HCT116.",
        "Transfer of chromosome 3 and chromosome 5 partially rescued cell line HCT116 from WRN knockdown in a seven-day viability assay.",
    ],
    "#body.p13.s3": [
        "CRISPR knockout of MLH1 restored sensitivity of MMR-restored cell line HCT116 to WRN silencing.",
        "CRISPR knockout of MLH1 restored double-strand break induction after WRN silencing.",
        "The MLH1 knockout result confirms that the viability rescue was attributable to MMR restoration.",
    ],
    "#body.p13.s4": [
        "Longer-term clonogenic assays in cell line HCT116 showed a modest rescue of WRN dependency with MMR restoration.",
        "Knockout of MLH1 abolished the clonogenic rescue in cell line HCT116.",
    ],
    # ── Body p14: Mechanistic model — cooperating MSI genomic structures (6 units) ───────────────
    "#body.p14.s0": [
        "MMR deficiency contributes to the synthetic-lethal interaction with WRN.",
        "The MMR restoration data argue that MMR deficiency alone does not fully explain the synthetic-lethal interaction.",
        "Genomic lesions that accumulate in MSI cells may promote WRN dependence.",
    ],
    "#body.p14.s1": [
        "MSI cells with fewer microsatellite deletions were less dependent on WRN.",
        "Lower WRN dependency in low-deletion MSI cells is consistent with a role for accumulated genomic lesions.",
    ],
    "#body.p14.s2": [
        "Accumulating MSI defects could cooperate with MMR deficiency to form genomic structures that require WRN.",
    ],
    "#body.p14.s3": [
        "Candidate genomic structures include insertion-deletion loops or displacement loops between homeologous DNA sequences.",
        "MMR machinery recognizes insertion-deletion loops and displacement loops as substrates.",
    ],
    "#body.p14.s4": [
        "MMR deficiency in yeast creates a dependency on the helicase Sgs1 to resolve homeologous displacement loops.",
        "The yeast helicase Sgs1 is a homolog of WRN and BLM.",
    ],
    "#body.p14.s5": [
        "WRN also participates in non-homologous end joining or homologous recombination.",
        "Loss of WRN repair functions could further contribute to double-strand break accumulation.",
    ],
    # ── Body p15: Therapeutic synthesis & conclusion (6 units) ───────────────────────────────────
    "#body.p15.s0": [
        "WRN inactivation induces double-stranded DNA breaks and activates double-strand break responses.",
        "WRN inactivation preferentially promotes cell death and cell cycle arrest in MSI cells.",
    ],
    "#body.p15.s1": [
        "Although prior studies nominated WRN and other DNA helicases as therapeutic targets, our study identifies WRN as a synthetic-lethal target in MSI cancers.",
        "MSI status defines a patient population for WRN-based therapeutics.",
    ],
    "#body.p15.s2": [
        "Further studies are needed to define the roles of MMR deficiency and genomic lesions in WRN dependence.",
    ],
    "#body.p15.s3": [
        "Although systemic WRN inhibition could induce complications resembling Werner syndrome, manifestations of Werner syndrome require decades to emerge.",
        "Delayed onset of Werner syndrome suggests that therapeutic benefits could outweigh systemic risks.",
    ],
    "#body.p15.s4": [
        "Results from our study support the design of WRN helicase inhibitors for MSI cancers.",
        "Results from the companion study also support the design of WRN helicase inhibitors for MSI cancers.",
    ],
    "#body.p15.s5": [
        "Large-scale cancer profiling efforts identify cancer vulnerabilities and therapeutic biomarkers.",
        "A cancer dependency map can accelerate the development of precision therapy for patients.",
    ],
}
