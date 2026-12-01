#!/usr/bin/env python3
"""Build Phase-2 domain entity and post-parse Stage-A alignment layers:

1. `wrn-domain-entities.esl` (`wrn_ent:`):
   - 35 `onco:Gene, lexicon:Entity` resources with HGNC symbols, Entrez IDs, and UniProtKB accessions
   - Canonical WRN `structure:ProteinEntry` (`Q14191`, 1432 aa), `variant:ProteinProduct`,
     `structure:ProteinDomain`s (exonuclease & helicase), catalytic `variant:ProteinAllele`s
     (`E84A` p.Glu84Ala, `K577M` p.Lys577Met), and DDR phosphorylation `variant:Location`s
   - 12 `onco:CellLine, lexicon:Entity` resources + 28 observed `onco:DependencyScore`
     measurements + `prov:ObservationTrace`s + MSI/MSS/MMR/TP53 status declarations extracted
     from `data/slices/wrn_supplementary_table_1.csv` & `achilles_18Q4_sample_info.csv`
   - Patient-derived MSI organoid (`CCLF_CORE_0001_T`), 18 CRISPR/shRNA reagents, 6 lentiviral
     vectors, and 23 screening projects, datasets, software packages, assays, and instruments
2. `wrn-entity-alignment.esl` (`wrn_align:`):
   - D103 §6.1 `align:DenotesEntity` declarations, traces, and kernel-checked `justification:Conclusion`s
     aligning Stage-A `doc:ni_*` and `doc:unk_*` individuals in `wrn-prose-claims.esl` to
     typed domain resources
   - Bibliography cross-walk (`wrn_align:SamePublishedWork`) linking `wdoc:work_R*` in
     `wrn-document-model.esl` to `lit:*` in `02-literature.esl` + 31 CiTO `reference:Citation`s
     completing 49 / 49 bibliography coverage
"""

from __future__ import annotations

import csv
import json
import re
from pathlib import Path
from typing import Dict, List, Tuple

PROSE_DIR = Path(__file__).resolve().parent
WRN_DIR = PROSE_DIR.parent
REPO_ROOT = PROSE_DIR.parents[3]
SUPP1_CSV = WRN_DIR / "data/slices/wrn_supplementary_table_1.csv"
SAMPLE_INFO_CSV = WRN_DIR / "data/slices/achilles_18Q4_sample_info.csv"
DOC_JSON = PROSE_DIR / "wrn-document-model.json"
LIT_ESL = WRN_DIR / "chain/02-literature.esl"

OUT_ENTITIES = PROSE_DIR / "wrn-domain-entities.esl"
OUT_ALIGN = PROSE_DIR / "wrn-entity-alignment.esl"

# (local_id, symbol, entrez, uniprot, description)
GENES: List[Tuple[str, str, str, str, str]] = [
    ("gene_wrn", "WRN", "7486", "Q14191", "Werner syndrome RecQ like helicase (3'-5' DNA helicase and 3'-5' exonuclease)."),
    ("gene_recql", "RECQL", "5965", "P46063", "RecQ like helicase (RECQ1), human RecQ family paralog."),
    ("gene_blm", "BLM", "641", "P54132", "BLM RecQ like helicase, Bloom syndrome DNA helicase paralog."),
    ("gene_recql4", "RECQL4", "9401", "O94761", "RecQ like helicase 4, Rothmund-Thomson syndrome DNA helicase paralog."),
    ("gene_recql5", "RECQL5", "9400", "O94762", "RecQ like helicase 5, human RecQ family paralog."),
    ("gene_sgs1", "SGS1", "855228", "P35187", "Saccharomyces cerevisiae ATP-dependent DNA helicase Sgs1, yeast homolog of WRN and BLM."),
    ("gene_mlh1", "MLH1", "4292", "P40692", "MutL homolog 1, canonical DNA mismatch repair gene on chromosome 3."),
    ("gene_msh2", "MSH2", "4436", "P43246", "MutS homolog 2, canonical DNA mismatch repair gene."),
    ("gene_msh6", "MSH6", "2956", "P52701", "MutS homolog 6, MutSalpha DNA mismatch repair subunit."),
    ("gene_pms2", "PMS2", "5395", "P54278", "PMS1 homolog 2, MutLalpha DNA mismatch repair endonuclease subunit."),
    ("gene_msh3", "MSH3", "4437", "P20585", "MutS homolog 3, MutSbeta mismatch repair subunit on chromosome 5."),
    ("gene_tp53", "TP53", "7157", "P04637", "Tumor protein p53, DNA damage response transcription factor."),
    ("gene_atm", "ATM", "472", "Q13315", "ATM serine/threonine kinase, apical double-strand break response kinase."),
    ("gene_atr", "ATR", "545", "Q13535", "ATR serine/threonine kinase, replication stress and DNA damage kinase."),
    ("gene_chek2", "CHEK2", "11200", "O96017", "Checkpoint kinase 2 (Chk2), downstream ATM phosphorylation target at Thr68."),
    ("gene_cdkn1a", "CDKN1A", "1026", "P38936", "Cyclin dependent kinase inhibitor 1A (p21), canonical transcriptional target of p53."),
    ("gene_h2afx", "H2AFX", "3014", "P16104", "H2A.X variant histone (phosphorylated at Ser139 as gamma-H2AX at double-strand breaks)."),
    ("gene_tp53bp1", "TP53BP1", "7158", "Q12888", "Tumor protein p53 binding protein 1 (53BP1), nuclear double-strand break focus marker."),
    ("gene_fbl", "FBL", "2091", "P22087", "Fibrillarin, canonical nucleolar rRNA methyltransferase marker."),
    ("gene_parp1", "PARP1", "142", "P09874", "Poly(ADP-ribose) polymerase 1, synthetic-lethal target in HR-deficient cancers."),
    ("gene_pole", "POLE", "5426", "Q07864", "DNA polymerase epsilon catalytic subunit, proofreading exonuclease hypermutator control."),
    ("gene_rpl22", "RPL22", "6146", "P35268", "Ribosomal protein L22, recurrently mutated paralog in MSI cancers."),
    ("gene_rpl22l1", "RPL22L1", "200916", "Q6P5R6", "Ribosomal protein L22 like 1, paralog synthetic-lethal dependency in RPL22-mutant MSI lines."),
    ("gene_kras", "KRAS", "3845", "P01116", "KRAS proto-oncogene GTPase, canonical oncogenic addiction biomarker comparator."),
    ("gene_braf", "BRAF", "673", "P15056", "B-Raf proto-oncogene serine/threonine kinase, canonical biomarker comparator."),
    ("gene_pik3ca", "PIK3CA", "5290", "P42336", "Phosphatidylinositol-4,5-bisphosphate 3-kinase catalytic subunit alpha, biomarker comparator."),
    ("gene_mdm2", "MDM2", "4193", "Q00987", "MDM2 proto-oncogene E3 ubiquitin ligase, TP53-wild-type dependency comparator."),
    ("gene_erbb2", "ERBB2", "2064", "P04626", "Erb-b2 receptor tyrosine kinase 2 (HER2), amplification biomarker comparator."),
    ("gene_nras", "NRAS", "4893", "P01111", "NRAS proto-oncogene GTPase, hotspot mutation biomarker comparator."),
    ("gene_ctnnb1", "CTNNB1", "1499", "P35222", "Catenin beta 1, oncogenic mutation biomarker comparator."),
    ("gene_polr2d", "POLR2D", "5433", "O15514", "RNA polymerase II subunit D, pan-essential CRISPR positive control target."),
    ("gene_myc", "MYC", "4609", "P01106", "MYC proto-oncogene bHLH transcription factor, pan-essential CRISPR positive control target."),
    ("gene_psmd2", "PSMD2", "5708", "Q13200", "Proteasome 26S subunit non-ATPase 2, pan-essential shRNA positive control target."),
    ("gene_rps6", "RPS6", "6194", "P62753", "Ribosomal protein S6, pan-essential shRNA positive control target."),
    ("gene_gapdh", "GAPDH", "2597", "P04406", "Glyceraldehyde-3-phosphate dehydrogenase, immunoblot loading control."),
]

CELL_FALLBACK_ACH = {
    "HCT116": "ACH-000971",
}

CELL_CELLOSAURUS = {
    "KM12": "CVCL_1331",
    "SW48": "CVCL_1724",
    "SW620": "CVCL_0547",
    "SW837": "CVCL_1729",
    "HCT116": "CVCL_0291",
    "OVK18": "CVCL_3770",
    "ES2": "CVCL_3509",
    "SNU1": "CVCL_0099",
    "GCIY": "CVCL_1228",
    "HEC50B": "CVCL_2929",
    "SNGM": "CVCL_1707",
    "HEK293T": "CVCL_0063",
}

# Named biological reagents, vectors, projects, datasets, tools & instruments
DOMAIN_RESOURCES: List[Tuple[str, str, str, str]] = [
    # Organoid
    ("organoid_cclf_core_0001_t", "wrn_ent:PatientDerivedOrganoid", "CCLF_CORE_0001_T", "Patient-derived MSI-H stage II colon cancer organoid with MLH1/PMS2 IHC loss and MLH1 promoter methylation."),
    # CRISPR sgRNAs
    ("reagent_sgwrn1", "wrn_ent:CrisprGuideRna", "sgWRN1", "WRN-targeting CRISPR sgRNA #1 cloned in pXPR_BRD003."),
    ("reagent_sgwrn2", "wrn_ent:CrisprGuideRna", "sgWRN2", "WRN-targeting CRISPR sgRNA #2 hitting both endogenous WRN and exogenous WRN cDNA."),
    ("reagent_sgwrn3", "wrn_ent:CrisprGuideRna", "sgWRN3", "WRN-targeting CRISPR sgRNA #3 cloned in pXPR_BRD003."),
    ("reagent_sgwrn_eij", "wrn_ent:CrisprGuideRna", "sgWRN-EIJ", "Exon-intron junction CRISPR sgRNA (5'-AGCACGTACATAAGCATCAG-3') silencing endogenous WRN while sparing exogenous WRN cDNA."),
    ("reagent_seq_sgwrn_eij", "wrn_ent:ProtospacerSequence", "AGCACGTACATAAGCATCAG", "20-nt protospacer target sequence of exon-intron junction guide sgWRN-EIJ."),
    ("reagent_sgch2_2", "wrn_ent:CrisprGuideRna", "sgCh2-2", "Chromosome 2 intergenic cutting negative-control CRISPR sgRNA #2."),
    ("reagent_sgch2_4", "wrn_ent:CrisprGuideRna", "sgCh2-4", "Chromosome 2 intergenic cutting negative-control CRISPR sgRNA #4."),
    ("reagent_sgpolr2d", "wrn_ent:CrisprGuideRna", "sgPolR2D", "Pan-essential positive-control CRISPR sgRNA targeting POLR2D."),
    ("reagent_sgmyc", "wrn_ent:CrisprGuideRna", "sgMyc", "Pan-essential positive-control CRISPR sgRNA targeting MYC."),
    ("reagent_sgmlh1_1", "wrn_ent:CrisprGuideRna", "sgMLH1-1", "MLH1-knockout CRISPR sgRNA #1 in pXPR_BRD051 for HCT116 Ch3+5 re-sensitization."),
    ("reagent_sgmlh1_2", "wrn_ent:CrisprGuideRna", "sgMLH1-2", "MLH1-knockout CRISPR sgRNA #2 in pXPR_BRD051 for HCT116 Ch3+5 re-sensitization."),
    # shRNAs
    ("reagent_shwrn1", "wrn_ent:ShortHairpinRna", "shWRN1", "WRN-targeting short hairpin RNA #1 (constitutive pLKO.1 and doxycycline-inducible Cellecta)."),
    ("reagent_shwrn2", "wrn_ent:ShortHairpinRna", "shWRN2", "WRN-targeting short hairpin RNA #2 selected from Project DRIVE."),
    ("reagent_shwrn1_c911", "wrn_ent:ShortHairpinRna", "shWRN1-C911", "C911 seed-matched off-target control shRNA with nucleotides 9-11 of shWRN1 complemented."),
    ("reagent_shwrn2_c911", "wrn_ent:ShortHairpinRna", "shWRN2-C911", "C911 seed-matched off-target control shRNA with nucleotides 9-11 of shWRN2 complemented."),
    ("reagent_shrfp", "wrn_ent:ShortHairpinRna", "shRFP", "Non-targeting red-fluorescent-protein negative-control shRNA."),
    ("reagent_shpsmd2", "wrn_ent:ShortHairpinRna", "shPSMD2", "Pan-essential positive-control shRNA targeting PSMD2."),
    ("reagent_shrps6", "wrn_ent:ShortHairpinRna", "shRPS6", "Pan-essential positive-control shRNA targeting RPS6."),
    # Vectors
    ("vector_pxpr_brd111", "wrn_ent:ExpressionVector", "pXPR_BRD111", "Cas9 lentiviral expression vector (Addgene #78166) from Project Achilles."),
    ("vector_pxpr_brd003", "wrn_ent:ExpressionVector", "pXPR_BRD003", "Lentiviral sgRNA expression vector for validation CRISPR guides."),
    ("vector_pxpr_brd051", "wrn_ent:ExpressionVector", "pXPR_BRD051", "All-in-one Cas9 + sgRNA lentiviral vector used for MLH1 knockout."),
    ("vector_plx_trc209", "wrn_ent:ExpressionVector", "pLX_TRC209", "Lentiviral cDNA expression vector with neomycin resistance for ectopic WT/mutant WRN rescue."),
    ("vector_plko1_puro", "wrn_ent:ExpressionVector", "pLKO1-puro", "Constitutive U6 lentiviral shRNA vector with puromycin selection."),
    ("vector_cellecta_tet", "wrn_ent:ExpressionVector", "pRSITEP-U6Tet-sh-EF1-TetRep-2A-Puro", "Doxycycline-inducible Cellecta lentiviral shRNA vector used in xenografts, organoids, and PNA-FISH."),
    # Biological complexes, gene sets & markers
    ("family_recq_helicases", "wrn_ent:ProteinFamily", "RecQ_helicases", "Human RecQ 3'-5' DNA helicase family (WRN, BLM, RECQL, RECQL4, RECQL5)."),
    ("protein_cas9", "wrn_ent:Endonuclease", "Cas9", "Streptococcus pyogenes Cas9 RNA-guided DNA endonuclease."),
    ("reporter_apple_53bp1", "wrn_ent:FluorescentReporter", "Apple-53BP1-trunc", "mApple-tagged truncated 53BP1 live/fixed nuclear DSB focus reporter."),
    ("marker_phospho_tp53_ser15", "wrn_ent:PostTranslationalMarker", "phospho-p53_Ser15", "Phosphorylated p53(Ser15) ATM/ATR DNA damage and p53 activation immunofluorescence marker."),
    ("geneset_hallmark_e2f_targets", "wrn_ent:GeneSet", "HALLMARK_E2F_TARGETS", "MSigDB Hallmark E2F cell-cycle target gene signature."),
    ("geneset_hallmark_g2m_checkpoint", "wrn_ent:GeneSet", "HALLMARK_G2M_CHECKPOINT", "MSigDB Hallmark G2/M cell-cycle checkpoint gene signature."),
    # Screening projects, datasets & repositories
    ("project_achilles", "wrn_ent:ScreeningProject", "Project_Achilles", "Broad Institute Project Achilles genome-scale CRISPR-Cas9 cancer dependency screen (517 lines)."),
    ("dataset_avana_18q4", "wrn_ent:ScreeningDataset", "DepMap_Avana_18Q4", "DepMap 18Q4 Avana CRISPR-CERES gene-dependency release."),
    ("project_drive", "wrn_ent:ScreeningProject", "Project_DRIVE", "Novartis Project DRIVE deep-coverage RNAi cancer dependency screen (398 lines)."),
    ("project_ccle", "wrn_ent:ScreeningProject", "CCLE", "Cancer Cell Line Encyclopedia omics and Phase II microsatellite instability characterization."),
    ("portal_depmap", "wrn_ent:DataPortal", "DepMap_Portal", "Broad Institute Cancer Dependency Map portal (depmap.org)."),
    ("dataset_gse126464", "wrn_ent:SequencingAccession", "GSE126464", "NCBI GEO accession GSE126464: mRNA-seq of WRN knockout in SW48 and OVK18 MSI lines."),
    ("repo_figshare", "wrn_ent:DataPortal", "Figshare_DepMap_WRN", "Figshare repository hosting pinned DepMap 18Q4 dependency and omics datasets."),
    ("repo_addgene", "wrn_ent:ReagentRepository", "Addgene", "Addgene plasmid repository (#46035-46038 WRN cDNAs, #78166 pXPR_BRD111)."),
    ("org_dfci", "wrn_ent:ResearchInstitution", "DFCI", "Dana-Farber Cancer Institute (patient organoid IRB protocol and NextSeq 500 sequencing)."),
    # Software tools, statistical methods, assays & instruments
    ("tool_demeter2", "wrn_ent:SoftwareTool", "DEMETER2", "DEMETER2 hierarchical model for estimating gene dependencies from Project DRIVE RNAi screens."),
    ("tool_limma", "wrn_ent:SoftwareTool", "limma", "Bioconductor R package limma for linear modeling and empirical-Bayes moderated t-statistics."),
    ("tool_voom", "wrn_ent:SoftwareTool", "voom", "Mean-variance precision-weighting transformation for RNA-seq linear modeling in limma."),
    ("tool_lsmeans", "wrn_ent:SoftwareTool", "lsmeans", "R package lsmeans/emmeans for least-squares mean contrast tests on nuclear IF log-intensities."),
    ("tool_lme4", "wrn_ent:SoftwareTool", "lme4", "R package lme4 for maximum-likelihood linear mixed-effects models of xenograft growth."),
    ("tool_gsea", "wrn_ent:SoftwareTool", "GSEA", "Gene Set Enrichment Analysis (fgsea over MSigDB Hallmark v6.2)."),
    ("tool_flowjo", "wrn_ent:SoftwareTool", "FlowJo", "FlowJo v10 cytometry gating software for EdU cell-cycle and Annexin V / PI apoptosis analyses."),
    ("tool_deskgen", "wrn_ent:SoftwareTool", "DESKGEN_Cloud", "DESKGEN Cloud CRISPR design tool used to design sgWRN-EIJ."),
    ("method_wilcoxon", "wrn_ent:StatisticalMethod", "Wilcoxon_rank_sum", "Two-sample Wilcoxon rank-sum test for non-parametric dependency and deletion-count comparisons."),
    ("method_pearson", "wrn_ent:StatisticalMethod", "Pearson_colocalization", "Weighted Pearson correlation coefficient for WRN-fibrillarin nucleolar colocalization."),
    ("assay_telomere_pna_fish", "wrn_ent:ExperimentalAssay", "Telomere_PNA_FISH", "Metaphase chromosome spread telomere peptide-nucleic-acid fluorescence in situ hybridization."),
    ("reagent_celltiter_glo", "wrn_ent:AssayReagent", "CellTiter-Glo", "Promega CellTiter-Glo / CellTiter-Glo 3D luminescent ATP cell viability reagent."),
    ("reagent_dual_glo", "wrn_ent:AssayReagent", "Dual-Glo_Luciferase", "Promega Dual-Glo Firefly/Renilla competitive growth luminescence assay."),
    ("reagent_tryple", "wrn_ent:AssayReagent", "TrypLE_Express", "Gibco TrypLE Express dissociation enzyme used for CRC organoid passaging."),
    ("reagent_alexa_fluor", "wrn_ent:AssayReagent", "Alexa_Fluor_conjugate", "Alexa Fluor 488 / 555 secondary antibody fluorophore conjugates for immunofluorescence."),
    ("instrument_zeiss_lsm510", "wrn_ent:LaboratoryInstrument", "Zeiss_LSM510", "Carl Zeiss LSM510 laser-scanning confocal / Axio Imager Z2 microscopy platform."),
    ("instrument_perkinelmer_envision", "wrn_ent:LaboratoryInstrument", "PerkinElmer_EnVision", "PerkinElmer EnVision multi-label plate reader for luminescence and absorbance."),
    ("instrument_illumina_nextseq500", "wrn_ent:LaboratoryInstrument", "Illumina_NextSeq_500", "Illumina NextSeq 500 sequencing instrument used for WRN-KO mRNA-seq."),
    ("instrument_nikon_eclipse", "wrn_ent:LaboratoryInstrument", "Nikon_Eclipse_E800", "Nikon Eclipse fluorescence microscope used for metaphase spread PNA-FISH capture."),
]

# Post-parse 1-to-1 Stage-A (`doc:ni_*` / `doc:unk_*`) -> `wrn_ent:*` alignments (D103 §6.1)
STAGE_A_ALIGNMENTS: List[Tuple[str, str, str]] = [
    # Cell lines (both apposition `ni_line_*` and recurrent `ni_*`)
    ("doc:ni_line_km12", "wrn_ent:cell_km12", "Cell line KM12 (MSI-H, TP53-null colorectal, ACH-000969)."),
    ("doc:ni_line_sw48", "wrn_ent:cell_sw48", "Cell line SW48 (MSI-H, TP53-proficient colorectal, ACH-000958)."),
    ("doc:ni_sw48", "wrn_ent:cell_sw48", "Cell line SW48 (MSI-H, TP53-proficient colorectal, ACH-000958)."),
    ("doc:ni_line_sw620", "wrn_ent:cell_sw620", "Cell line SW620 (MSS colorectal comparator, ACH-000651)."),
    ("doc:ni_sw620", "wrn_ent:cell_sw620", "Cell line SW620 (MSS colorectal comparator, ACH-000651)."),
    ("doc:ni_line_sw837", "wrn_ent:cell_sw837", "Cell line SW837 (MSS colorectal comparator, ACH-000421)."),
    ("doc:ni_sw837", "wrn_ent:cell_sw837", "Cell line SW837 (MSS colorectal comparator, ACH-000421)."),
    ("doc:ni_line_hct116", "wrn_ent:cell_hct116", "Cell line HCT116 (MSI-H MLH1/MSH3-mutant colorectal, ACH-000971)."),
    ("doc:ni_hct116", "wrn_ent:cell_hct116", "Cell line HCT116 (MSI-H MLH1/MSH3-mutant colorectal, ACH-000971)."),
    ("doc:ni_line_ovk18", "wrn_ent:cell_ovk18", "Cell line OVK18 (MSI-H, TP53-proficient ovarian, ACH-000947)."),
    ("doc:ni_ovk18", "wrn_ent:cell_ovk18", "Cell line OVK18 (MSI-H, TP53-proficient ovarian, ACH-000947)."),
    ("doc:ni_line_es2", "wrn_ent:cell_es2", "Cell line ES2 (MSS ovarian comparator, ACH-000906)."),
    ("doc:ni_line_snu1", "wrn_ent:cell_snu1", "Cell line SNU1 (MSI-H gastric suspension line, ACH-000932)."),
    ("doc:ni_snu1", "wrn_ent:cell_snu1", "Cell line SNU1 (MSI-H gastric suspension line, ACH-000932)."),
    ("doc:ni_line_gciy", "wrn_ent:cell_gciy", "Cell line GCIY (MSS gastric comparator, ACH-000047)."),
    ("doc:ni_gciy", "wrn_ent:cell_gciy", "Cell line GCIY (MSS gastric comparator, ACH-000047)."),
    ("doc:ni_line_hec50b", "wrn_ent:cell_hec50b", "Cell line HEC50B (MSS endometrial comparator, ACH-000831)."),
    ("doc:ni_hec50b", "wrn_ent:cell_hec50b", "Cell line HEC50B (MSS endometrial comparator, ACH-000831)."),
    ("doc:ni_line_sngm", "wrn_ent:cell_sngm", "Cell line SNGM (MSI-H endometrial line, ACH-000974)."),
    ("doc:ni_sngm", "wrn_ent:cell_sngm", "Cell line SNGM (MSI-H endometrial line, ACH-000974)."),
    ("doc:unk_hek293t", "wrn_ent:cell_hek293t", "HEK293T lentiviral packaging cell line (CVCL_0063)."),
    # Patient-derived organoid
    ("doc:ni_organoid_cclf_core_0001_t", "wrn_ent:organoid_cclf_core_0001_t", "Patient-derived MSI-H colon cancer organoid CCLF_CORE_0001_T."),
    ("doc:ni_cclf_core_0001_t", "wrn_ent:organoid_cclf_core_0001_t", "Patient-derived MSI-H colon cancer organoid CCLF_CORE_0001_T."),
    # Protein alleles, genes, complexes & gene sets
    ("doc:ni_e84a", "wrn_ent:allele_wrn_e84a", "Exonuclease-dead WRN point mutant NP_000544.2:p.Glu84Ala."),
    ("doc:ni_k577m", "wrn_ent:allele_wrn_k577m", "Helicase-dead WRN Walker-A point mutant NP_000544.2:p.Lys577Met."),
    ("doc:ni_helicase_sgs1", "wrn_ent:gene_sgs1", "Yeast RecQ DNA helicase homolog SGS1."),
    ("doc:ni_sgs1", "wrn_ent:gene_sgs1", "Yeast RecQ DNA helicase homolog SGS1."),
    ("doc:ni_recq", "wrn_ent:family_recq_helicases", "Human RecQ 3'-5' DNA helicase family."),
    ("doc:ni_cas9", "wrn_ent:protein_cas9", "Streptococcus pyogenes Cas9 endonuclease."),
    ("doc:ni_apple_53bp1", "wrn_ent:reporter_apple_53bp1", "mApple-tagged truncated 53BP1 DSB focus reporter."),
    ("doc:unk_phospho_p53", "wrn_ent:marker_phospho_tp53_ser15", "Phospho-p53(Ser15) nuclear DDR marker."),
    ("doc:ni_e2f", "wrn_ent:geneset_hallmark_e2f_targets", "MSigDB Hallmark E2F target gene signature."),
    ("doc:ni_g2_m", "wrn_ent:geneset_hallmark_g2m_checkpoint", "MSigDB Hallmark G2/M checkpoint signature."),
    # CRISPR sgRNAs, shRNAs & vectors
    ("doc:ni_sgwrn1", "wrn_ent:reagent_sgwrn1", "WRN validation CRISPR guide sgWRN1."),
    ("doc:ni_sgwrn2", "wrn_ent:reagent_sgwrn2", "WRN validation CRISPR guide sgWRN2 (targets endogenous + cDNA)."),
    ("doc:ni_sgwrn3", "wrn_ent:reagent_sgwrn3", "WRN validation CRISPR guide sgWRN3."),
    ("doc:ni_sgwrn_eij", "wrn_ent:reagent_sgwrn_eij", "WRN exon-intron junction CRISPR guide sgWRN-EIJ."),
    ("doc:unk_agcacgtacataagcatcag", "wrn_ent:reagent_seq_sgwrn_eij", "Protospacer sequence of sgWRN-EIJ."),
    ("doc:ni_sgch2_2", "wrn_ent:reagent_sgch2_2", "Chromosome 2 intergenic negative-control guide sgCh2-2."),
    ("doc:ni_sgch2_4", "wrn_ent:reagent_sgch2_4", "Chromosome 2 intergenic negative-control guide sgCh2-4."),
    ("doc:unk_sgpolr2d", "wrn_ent:reagent_sgpolr2d", "Pan-essential positive-control guide sgPolR2D."),
    ("doc:unk_sgmyc", "wrn_ent:reagent_sgmyc", "Pan-essential positive-control guide sgMyc."),
    ("doc:unk_sgmlh1_1", "wrn_ent:reagent_sgmlh1_1", "MLH1 knockout guide sgMLH1-1."),
    ("doc:unk_sgmlh1_2", "wrn_ent:reagent_sgmlh1_2", "MLH1 knockout guide sgMLH1-2."),
    ("doc:ni_shwrn1", "wrn_ent:reagent_shwrn1", "WRN-targeting short hairpin RNA shWRN1."),
    ("doc:ni_shwrn2", "wrn_ent:reagent_shwrn2", "WRN-targeting short hairpin RNA shWRN2."),
    ("doc:ni_shwrn1_c911", "wrn_ent:reagent_shwrn1_c911", "C911 seed-matched off-target control shWRN1-C911."),
    ("doc:unk_shwrn2_c911", "wrn_ent:reagent_shwrn2_c911", "C911 seed-matched off-target control shWRN2-C911."),
    ("doc:ni_shrfp", "wrn_ent:reagent_shrfp", "Non-targeting negative-control shRNA shRFP."),
    ("doc:ni_shpsmd2", "wrn_ent:reagent_shpsmd2", "Pan-essential positive-control shRNA shPSMD2."),
    ("doc:ni_shrps6", "wrn_ent:reagent_shrps6", "Pan-essential positive-control shRNA shRPS6."),
    ("doc:ni_pxpr_brd111", "wrn_ent:vector_pxpr_brd111", "Cas9 lentiviral vector pXPR_BRD111."),
    ("doc:unk_pxpr_brd003", "wrn_ent:vector_pxpr_brd003", "Validation sgRNA lentiviral vector pXPR_BRD003."),
    ("doc:unk_pxpr_brd051", "wrn_ent:vector_pxpr_brd051", "Cas9 + sgRNA lentiviral vector pXPR_BRD051."),
    ("doc:unk_plx_trc209", "wrn_ent:vector_plx_trc209", "WRN cDNA expression vector pLX_TRC209."),
    ("doc:unk_plko1_puro", "wrn_ent:vector_plko1_puro", "Constitutive shRNA lentiviral vector pLKO.1-puro."),
    ("doc:unk_cellecta", "wrn_ent:vector_cellecta_tet", "Doxycycline-inducible Cellecta shRNA vector."),
    # Projects, datasets, portals & institutions
    ("doc:ni_project_achilles", "wrn_ent:project_achilles", "Project Achilles genome-scale CRISPR screen."),
    ("doc:ni_avana", "wrn_ent:dataset_avana_18q4", "DepMap 18Q4 Avana CRISPR-CERES dataset."),
    ("doc:ni_18q4", "wrn_ent:dataset_avana_18q4", "DepMap 18Q4 data release."),
    ("doc:ni_project_drive", "wrn_ent:project_drive", "Project DRIVE deep RNAi dependency screen."),
    ("doc:ni_ccle", "wrn_ent:project_ccle", "Cancer Cell Line Encyclopedia (CCLE)."),
    ("doc:ni_depmap", "wrn_ent:portal_depmap", "Broad Institute Cancer Dependency Map portal."),
    ("doc:unk_gse126464", "wrn_ent:dataset_gse126464", "NCBI GEO RNA-seq accession GSE126464."),
    ("doc:ni_figshare", "wrn_ent:repo_figshare", "Figshare repository hosting pinned DepMap datasets."),
    ("doc:unk_addgene", "wrn_ent:repo_addgene", "Addgene plasmid repository."),
    ("doc:ni_dfci", "wrn_ent:org_dfci", "Dana-Farber Cancer Institute."),
    # Software, methods, assays & instruments
    ("doc:unk_demeter2", "wrn_ent:tool_demeter2", "DEMETER2 RNAi dependency inference model."),
    ("doc:ni_package_limma", "wrn_ent:tool_limma", "Bioconductor R package limma."),
    ("doc:ni_limma", "wrn_ent:tool_limma", "Bioconductor R package limma."),
    ("doc:unk_voom", "wrn_ent:tool_voom", "voom RNA-seq precision-weights transformation."),
    ("doc:unk_lsmeans", "wrn_ent:tool_lsmeans", "R package lsmeans for linear-model contrasts."),
    ("doc:unk_lme4", "wrn_ent:tool_lme4", "R package lme4 for mixed-effects modeling."),
    ("doc:ni_gsea", "wrn_ent:tool_gsea", "Gene Set Enrichment Analysis (fgsea)."),
    ("doc:ni_flowjo", "wrn_ent:tool_flowjo", "FlowJo flow-cytometry gating software."),
    ("doc:unk_deskgen", "wrn_ent:tool_deskgen", "DESKGEN Cloud sgRNA designer."),
    ("doc:ni_wilcoxon", "wrn_ent:method_wilcoxon", "Wilcoxon rank-sum statistical test."),
    ("doc:ni_pearson", "wrn_ent:method_pearson", "Weighted Pearson colocalization correlation."),
    ("doc:ni_telomere_pna_fish", "wrn_ent:assay_telomere_pna_fish", "Telomere PNA-FISH metaphase spread assay."),
    ("doc:ni_telomere_fish", "wrn_ent:assay_telomere_pna_fish", "Telomere PNA-FISH metaphase spread assay."),
    ("doc:ni_pna_fish", "wrn_ent:assay_telomere_pna_fish", "Telomere PNA-FISH metaphase spread assay."),
    ("doc:ni_celltiter_glo", "wrn_ent:reagent_celltiter_glo", "CellTiter-Glo luminescent viability reagent."),
    ("doc:unk_dual_glo", "wrn_ent:reagent_dual_glo", "Dual-Glo Firefly/Renilla luciferase assay."),
    ("doc:unk_tryple", "wrn_ent:reagent_tryple", "Gibco TrypLE Express organoid dissociation reagent."),
    ("doc:ni_alexa_fluor", "wrn_ent:reagent_alexa_fluor", "Alexa Fluor secondary antibody fluorophore."),
    ("doc:ni_zeiss", "wrn_ent:instrument_zeiss_lsm510", "Carl Zeiss confocal/epifluorescence microscopy platform."),
    ("doc:unk_lsm510", "wrn_ent:instrument_zeiss_lsm510", "Carl Zeiss LSM510 laser-scanning confocal microscope."),
    ("doc:ni_perkinelmer", "wrn_ent:instrument_perkinelmer_envision", "PerkinElmer EnVision multi-label plate reader."),
    ("doc:unk_nextseq", "wrn_ent:instrument_illumina_nextseq500", "Illumina NextSeq 500 sequencing instrument."),
    ("doc:unk_nikon", "wrn_ent:instrument_nikon_eclipse", "Nikon Eclipse fluorescence microscope."),
]

# CiTO citation types for the remaining 31 bibliography entries (beyond the 18 in 02-literature.esl)
EXTRA_REF_CITO: Dict[str, Tuple[str, str]] = {
    "R2": ("reference:obtains_background_from", "DNA repair pathway defects create synthetic-lethal dependencies in cancer."),
    "R3": ("reference:obtains_background_from", "Clinical success of PARP1 inhibition in homologous-recombination-deficient cancers."),
    "R5": ("reference:obtains_background_from", "Microsatellite instability prevalence across colon, gastric, endometrial, and ovarian cancers."),
    "R6": ("reference:obtains_background_from", "Lynch syndrome germline MMR gene mutations causing hereditary MSI cancers."),
    "R7": ("reference:obtains_background_from", "Somatic MLH1 promoter hypermethylation as the predominant sporadic cause of MSI."),
    "R9": ("reference:obtains_background_from", "Incomplete response rates and immune-related toxicity limiting immune checkpoint blockade in MSI."),
    "R18": ("reference:obtains_background_from", "Biallelic germline WRN inactivation causing Werner syndrome and chromosomal instability."),
    "R21": ("reference:obtains_background_from", "Inactivating RPL22 mutations creating synthetic-lethal RPL22L1 paralog dependency in MSI."),
    "R23": ("reference:uses_method_in", "Microcell-mediated chromosome 3 transfer restoring MLH1 mismatch repair in HCT116."),
    "R24": ("reference:obtains_background_from", "Secondary DNA structures and homeologous recombination loops formed at expanded repeats."),
    "R25": ("reference:obtains_background_from", "Mismatch repair recognition of insertion-deletion and homeologous displacement loops."),
    "R26": ("reference:obtains_background_from", "Yeast Sgs1 helicase requirement to resolve homeologous displacement loops in MMR-deficient cells."),
    "R27": ("reference:obtains_background_from", "Prior nomination of WRN and RecQ DNA helicases as candidate cancer therapeutic targets."),
    "R28": ("reference:cites_as_evidence", "Companion study (Behan et al. 2019) independently identifying WRN synthetic lethality in MSI."),
    "R29": ("reference:cites_as_source_document", "DEMETER2 RNAi gene-dependency dataset and methodology."),
    "R30": ("reference:cites_as_source_document", "DepMap/CCLE Phase II multi-omics expansion dataset ( expression, CN, mutation, MSI calls )."),
    "R31": ("reference:cites_as_source_document", "Nutlin-3 pharmacogenomic sensitivity dataset used for functional TP53 status annotation."),
    "R32": ("reference:cites_as_source_document", " Nutlin-3 screening compendium used for functional TP53 classification across 966 lines."),
    "R33": ("reference:uses_method_in", "Transcriptional p53 target expression signature for functional TP53 status calling."),
    "R35": ("reference:uses_method_in", "MSIsensor next-generation sequencing microsatellite instability detection framework."),
    "R37": ("reference:uses_method_in", "Benjamini-Hochberg false discovery rate procedure."),
    "R38": ("reference:uses_method_in", "Broad Institute lentiviral Cas9 / sgRNA screening library protocols."),
    "R39": ("reference:uses_method_in", "edgeR TMM library-size normalization for RNA-seq count matrices."),
    "R41": ("reference:uses_method_in", "Gene Set Enrichment Analysis (GSEA) statistical framework."),
    "R42": ("reference:uses_method_in", "fgsea fast preranked Gene Set Enrichment Analysis algorithm."),
    "R44": ("reference:uses_method_in", "Patient-derived colorectal cancer 3D Matrigel organoid culture protocol."),
    "R45": ("reference:uses_method_in", "Optimized human sgRNA on-target activity design rules (Broad sgRNA Designer)."),
    "R46": ("reference:uses_method_in", "Immunofluorescence fixation and nuclear focus staining protocol."),
    "R47": ("reference:uses_method_in", "lsmeans R package for linear-model least-squares mean contrast estimation."),
    "R48": ("reference:uses_method_in", "Double immunofluorescence protocol for WRN and nucleolar fibrillarin."),
    "R49": ("reference:uses_method_in", "Fluorescence-based multiplexed host-cell reactivation (FM-HCR) mismatch-repair assay."),
}


def esc(s: str) -> str:
    return s.replace("\\", "\\\\").replace('"', '\\"')


def build_domain_entities() -> Tuple[str, int]:
    lines: List[str] = [
        "// Phase-2 typed domain entities & per-cell-line DepMap measurements for Chan et al. (2019),",
        "// generated deterministically by `build_entity_alignment.py`.",
        "",
        'namespace core          = "urn:eigenius:core";',
        'namespace eigentt       = "urn:eigenius:eigentt";',
        'namespace lexicon       = "urn:eigenius:lexicon";',
        'namespace prov          = "urn:eigenius:prov";',
        'namespace justification = "urn:eigenius:justification";',
        'namespace variant       = "urn:eigenius:variant";',
        'namespace structure     = "urn:eigenius:structure";',
        'namespace bench         = "urn:eigenius:benchmark";',
        'namespace onco          = "urn:eigenius:benchmark:onco";',
        'namespace wrn           = "urn:eigenius:pub:wrn";',
        'namespace wrnact        = "urn:eigenius:pub:wrn:activity";',
        'namespace wdoc          = "urn:eigenius:pub:wrn-doc";',
        'namespace wrn_ent       = "urn:eigenius:pub:wrn-ent";',
        "",
        "// ── Domain subclasses of lexicon:Entity for post-parse alignment (D103 §6.1) ──────────",
        "",
    ]
    count = 0

    subclasses = [
        ("PatientDerivedOrganoid", "A patient-derived 3D tumor organoid model."),
        ("CrisprGuideRna", "A CRISPR-Cas9 single-guide RNA perturbation or control reagent."),
        ("ProtospacerSequence", "A 20-nt CRISPR protospacer DNA target sequence."),
        ("ShortHairpinRna", "An RNAi short-hairpin RNA perturbation or seed-matched control reagent."),
        ("ExpressionVector", "A plasmid or lentiviral expression vector."),
        ("ProteinFamily", "A homologous protein or enzyme family."),
        ("Endonuclease", "An RNA-guided or site-specific DNA endonuclease."),
        ("FluorescentReporter", "An engineered fluorescent fusion reporter construct."),
        ("PostTranslationalMarker", "A site-specific post-translational modification readout marker."),
        ("GeneSet", "A curated transcriptional pathway or signature gene set."),
        ("ScreeningProject", "A functional-genomic or multi-omic cell-line screening consortium."),
        ("ScreeningDataset", "A versioned functional-genomic dependency dataset release."),
        ("DataPortal", "A public repository or web portal hosting datasets."),
        ("SequencingAccession", "An archived high-throughput sequencing dataset accession."),
        ("ReagentRepository", "A biological plasmid or cell-line distribution repository."),
        ("ResearchInstitution", "A clinical or academic research institution."),
        ("SoftwareTool", "A statistical or bioinformatic analysis software package."),
        ("StatisticalMethod", "A statistical hypothesis test or correlation estimator."),
        ("ExperimentalAssay", "A wet-lab cellular, cytogenetic, or molecular assay protocol."),
        ("AssayReagent", "A chemical, enzymatic, or luminescent laboratory reagent."),
        ("LaboratoryInstrument", "A microscopy, sequencing, or plate-reader laboratory instrument."),
    ]
    for cls_name, cls_desc in subclasses:
        lines += [
            f"class wrn_ent:{cls_name} : lexicon:Entity {{",
            f'    description = "{esc(cls_desc)}";',
            "}",
        ]
        count += 1

    lines += [
        "",
        'resource wrn_ent:warrant_supp_table_1_status : prov:Source {',
        "    prov:was_attributed_to = wrn:authors;",
        '    core:short_name = "warrant_supp_table_1_status";',
        '    core:description = "Supplementary Table 1 (NIHMS1522798) CCLE Phase II MSI, MMR-loss, and functional TP53 classifications.";',
        "}",
        "",
        "// ── Genes (`onco:Gene, lexicon:Entity`) ───────────────────────────────────────────────",
        "",
    ]
    count += 1

    for gid, sym, entrez, uniprot, desc in GENES:
        lines += [
            f"resource wrn_ent:{gid} : onco:Gene, lexicon:Entity {{",
            f'    core:short_name  = "{sym}";',
            f'    core:description = "{esc(desc)}";',
            f'    onco:symbol      = "{sym}";',
            f'    onco:entrez      = "{entrez}";',
            f'    onco:uniprot     = "{uniprot}";',
            "}",
        ]
        count += 1

    lines += [
        "",
        "// ── WRN protein structure, domains, catalytic point mutants & DDR phosphosites ────────",
        "",
        "resource wrn_ent:protein_wrn : structure:ProteinEntry {",
        '    core:short_name             = "WRN_Q14191";',
        '    core:description            = "Canonical human Werner syndrome ATP-dependent helicase isoform (UniProtKB Q14191, 1,432 aa).";',
        '    structure:uniprot_accession = "Q14191";',
        '    structure:gene_symbol       = "WRN";',
        "    structure:sequence_length   = 1432;",
        "}",
        "resource wrn_ent:ref_wrn_p : variant:ProteinProduct {",
        '    core:short_name   = "HGNC_12791_p";',
        '    variant:accession = "HGNC:12791:p";',
        "    variant:gene      = wrn_ent:gene_wrn;",
        "}",
        "resource wrn_ent:loc_wrn_exo : variant:Location {",
        '    core:short_name   = "WRN_aa38_236";',
        '    variant:reference = "HGNC:12791:p";',
        "    variant:start     = 38;",
        "    variant:end       = 236;",
        "}",
        "resource wrn_ent:dom_wrn_exonuclease : structure:ProteinDomain {",
        '    core:short_name           = "WRN_exonuclease_domain";',
        '    core:description          = "WRN 3\'-5\' exonuclease domain (aa 38-236; dispensable for MSI survival).";',
        "    structure:of_protein      = wrn_ent:protein_wrn;",
        '    structure:domain_name     = "3\'-5\' exonuclease";',
        "    structure:domain_location = wrn_ent:loc_wrn_exo;",
        "}",
        "resource wrn_ent:loc_wrn_hel : variant:Location {",
        '    core:short_name   = "WRN_aa500_859";',
        '    variant:reference = "HGNC:12791:p";',
        "    variant:start     = 500;",
        "    variant:end       = 859;",
        "}",
        "resource wrn_ent:dom_wrn_helicase : structure:ProteinDomain {",
        '    core:short_name           = "WRN_helicase_domain";',
        '    core:description          = "WRN ATPase / 3\'-5\' RecQ helicase core domain (aa 500-859; required for MSI survival).";',
        "    structure:of_protein      = wrn_ent:protein_wrn;",
        '    structure:domain_name     = "3\'-5\' RecQ helicase";',
        "    structure:domain_location = wrn_ent:loc_wrn_hel;",
        "}",
        "resource wrn_ent:allele_wrn_e84a : variant:ProteinAllele {",
        '    core:short_name   = "WRN_E84A";',
        '    core:description  = "Exonuclease-dead WRN missense variant p.Glu84Ala (Addgene #46036; rescues sgWRN-EIJ in KM12).";',
        '    variant:reference = "HGNC:12791:p";',
        "    variant:start     = 84;",
        "    variant:end       = 84;",
        '    variant:ref_state = "Glu";',
        '    variant:alt       = "Ala";',
        '    variant:hgvs      = "NP_000544.2:p.Glu84Ala";',
        "}",
        "resource wrn_ent:allele_wrn_k577m : variant:ProteinAllele {",
        '    core:short_name   = "WRN_K577M";',
        '    core:description  = "Helicase-dead Walker-A WRN missense variant p.Lys577Met (Addgene #46035; fails to rescue sgWRN-EIJ in KM12).";',
        '    variant:reference = "HGNC:12791:p";',
        "    variant:start     = 577;",
        "    variant:end       = 577;",
        '    variant:ref_state = "Lys";',
        '    variant:alt       = "Met";',
        '    variant:hgvs      = "NP_000544.2:p.Lys577Met";',
        "}",
        "resource wrn_ent:loc_tp53_ser15 : variant:Location {",
        '    core:short_name   = "TP53_Ser15";',
        '    variant:reference = "NP_000537.3";',
        "    variant:start     = 15;",
        "    variant:end       = 15;",
        '    variant:ref_state = "Ser";',
        "}",
        "resource wrn_ent:loc_atm_ser1981 : variant:Location {",
        '    core:short_name   = "ATM_Ser1981";',
        '    variant:reference = "NP_000042.3";',
        "    variant:start     = 1981;",
        "    variant:end       = 1981;",
        '    variant:ref_state = "Ser";',
        "}",
        "resource wrn_ent:loc_chek2_thr68 : variant:Location {",
        '    core:short_name   = "CHEK2_Thr68";',
        '    variant:reference = "NP_009125.1";',
        "    variant:start     = 68;",
        "    variant:end       = 68;",
        '    variant:ref_state = "Thr";',
        "}",
    ]
    count += 11

    # Cell lines from Supplementary Table 1 + Achilles sample_info
    with SAMPLE_INFO_CSV.open(encoding="utf-8") as f:
        ccle_to_ach = {row["CCLE_name"]: row["DepMap_ID"] for row in csv.DictReader(f)}

    targets = {
        "KM12", "SW48", "SW620", "SW837", "HCT116",
        "OVK18", "ES2", "SNU1", "GCIY", "HEC50B", "SNGM",
    }
    rows_by_short: Dict[str, dict] = {}
    with SUPP1_CSV.open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            short = row["CCLE_ID"].split("_")[0]
            if short in targets:
                rows_by_short[short] = row

    lines += [
        "",
        "// ── Cancer cell lines (`onco:CellLine, lexicon:Entity`), DepMap scores & statuses ─────",
        "",
    ]
    for short in sorted(targets):
        row = rows_by_short[short]
        cid = f"cell_{short.lower()}"
        ccle_id = row["CCLE_ID"]
        ach_id = ccle_to_ach.get(ccle_id) or CELL_FALLBACK_ACH[short]
        lineage = row["Lineage"]
        cvcl = CELL_CELLOSAURUS[short]
        msi_call = row["CCLE_MSI"]
        tp53_call = row["TP53_status"]
        mmr_loss = row["MMR_loss"] == "1"
        ms_del = float(row["ms_deletions_normed"])
        desc = (
            f"{short} ({ccle_id}, {ach_id}): {msi_call} {lineage} cancer cell line, "
            f"{tp53_call}, normalized MS deletions = {ms_del:.1f}."
        )
        lines += [
            f"resource wrn_ent:{cid} : onco:CellLine, lexicon:Entity {{",
            f'    core:short_name   = "{short}";',
            f'    core:description  = "{esc(desc)}";',
            f'    onco:cell_line_id = "{ach_id}";',
            f'    onco:ccle_name    = "{ccle_id}";',
            f'    onco:lineage      = "{lineage}";',
            f'    onco:cellosaurus  = "{cvcl}";',
            "}",
        ]
        count += 1

        # Emit observed DependencyScore measurements + ObservationTraces
        cell_iri = f"urn:eigenius:pub:wrn-ent:{cid}"
        for col, screen_tag, unit_tag, act_curie in [
            ("CRISPR_WRN_CERES", "CRISPR-CERES", "CERES_gene_effect", "wrnact:figshare_achilles"),
            ("DRIVE_WRN_D2", "RNAi-DEMETER2", "DEMETER2_gene_dep", "wrnact:figshare_drive"),
            ("avg_WRN_dep", "aggregate", "mean_CRISPR_RNAi_dep", "wrnact:depmap_18q4"),
        ]:
            raw_val = row[col]
            if raw_val == "NA":
                continue
            fval = float(raw_val)
            score_id = f"dep_{short.lower()}_{screen_tag.lower().replace('-', '_')}"
            lines += [
                f"resource wrn_ent:{score_id} : onco:DependencyScore {{",
                f'    core:short_name       = "{score_id}";',
                f"    prov:was_generated_by = {act_curie};",
                '    onco:of_gene          = "urn:eigenius:pub:wrn-ent:gene_wrn";',
                f'    onco:in_cell_line     = "{cell_iri}";',
                f'    onco:screen           = "{screen_tag}";',
                f"    bench:value           = {fval:.6f};",
                f'    bench:unit            = "{unit_tag}";',
                '    bench:quantity        = "WRN_dependency";',
                "}",
                f"resource wrn_ent:{score_id}_obs : prov:ObservationTrace {{",
                f"    prov:resource         = wrn_ent:{score_id};",
                f"    prov:was_generated_by = {act_curie};",
                '    prov:timestamp        = "2019-01-01T00:00:00Z";',
                "}",
            ]
            count += 2

        # Emit MSI / MSS status declaration
        status_pred = "onco:MSI" if msi_call == "MSI" else "onco:MSS"
        st_id = f"status_{short.lower()}_{msi_call.lower()}"
        lines += [
            f"resource wrn_ent:{st_id} : justification:Declaration {{",
            "    prov:was_attributed_to  = wrn:authors;",
            "    prov:had_primary_source = wrn_ent:warrant_supp_table_1_status;",
            f'    prov:rationale          = "Supplementary Table 1 classifies {ccle_id} ({ach_id}) as {msi_call} (MS deletions = {ms_del:.1f}).";',
            f'    eigentt:proposition     = type_expr({status_pred}("{short}"));',
            "}",
            f"resource wrn_ent:{st_id}_trace : prov:DeclarationTrace {{",
            f"    prov:resource           = wrn_ent:{st_id};",
            "    prov:was_attributed_to  = wrn:authors;",
            "    prov:had_primary_source = wrn_ent:warrant_supp_table_1_status;",
            '    prov:timestamp          = "2019-04-10T00:00:00Z";',
            "}",
        ]
        count += 2

        if mmr_loss:
            mmr_id = f"status_{short.lower()}_mmrloss"
            mmr_gene = row["MMR_loss_gene"]
            lines += [
                f"resource wrn_ent:{mmr_id} : justification:Declaration {{",
                "    prov:was_attributed_to  = wrn:authors;",
                "    prov:had_primary_source = wrn_ent:warrant_supp_table_1_status;",
                f'    prov:rationale          = "Supplementary Table 1 annotates {ccle_id} with MMR loss ({mmr_gene}).";',
                f'    eigentt:proposition     = type_expr(onco:MMRloss("{short}"));',
                "}",
                f"resource wrn_ent:{mmr_id}_trace : prov:DeclarationTrace {{",
                f"    prov:resource           = wrn_ent:{mmr_id};",
                "    prov:was_attributed_to  = wrn:authors;",
                "    prov:had_primary_source = wrn_ent:warrant_supp_table_1_status;",
                '    prov:timestamp          = "2019-04-10T00:00:00Z";',
                "}",
            ]
            count += 2

        if tp53_call == "TP53_proficient":
            tp_id = f"status_{short.lower()}_tp53intact"
            lines += [
                f"resource wrn_ent:{tp_id} : justification:Declaration {{",
                "    prov:was_attributed_to  = wrn:authors;",
                "    prov:had_primary_source = wrn_ent:warrant_supp_table_1_status;",
                f'    prov:rationale          = "Supplementary Table 1 annotates {ccle_id} as TP53_proficient.";',
                f'    eigentt:proposition     = type_expr(onco:TP53intact("{short}"));',
                "}",
                f"resource wrn_ent:{tp_id}_trace : prov:DeclarationTrace {{",
                f"    prov:resource           = wrn_ent:{tp_id};",
                "    prov:was_attributed_to  = wrn:authors;",
                "    prov:had_primary_source = wrn_ent:warrant_supp_table_1_status;",
                '    prov:timestamp          = "2019-04-10T00:00:00Z";',
                "}",
            ]
            count += 2

    # Packaging cell line HEK293T
    lines += [
        "resource wrn_ent:cell_hek293t : onco:CellLine, lexicon:Entity {",
        '    core:short_name   = "HEK293T";',
        '    core:description  = "HEK293T human embryonic kidney packaging cell line used for lentivirus production.";',
        '    onco:cell_line_id = "CVCL_0063";',
        '    onco:ccle_name    = "HEK293T_KIDNEY";',
        '    onco:lineage      = "kidney";',
        '    onco:cellosaurus  = "CVCL_0063";',
        "}",
        "",
        "// ── Organoid, reagents, vectors, projects, datasets, software & instruments ───────────",
        "",
    ]
    count += 1

    for rid, cls_curie, short_name, desc in DOMAIN_RESOURCES:
        lines += [
            f"resource wrn_ent:{rid} : {cls_curie} {{",
            f'    core:short_name  = "{esc(short_name)}";',
            f'    core:description = "{esc(desc)}";',
            "}",
        ]
        count += 1

    return "\n".join(lines) + "\n", count


def build_alignment_layer() -> Tuple[str, int]:
    lines: List[str] = [
        "// Phase-2 post-parse Stage-A entity alignment (`doc:ni_*` / `doc:unk_*` -> `wrn_ent:*`)",
        "// and full 49-entry CiTO bibliography alignment (`wdoc:work_R*` <-> `02-literature.esl`),",
        "// generated deterministically by `build_entity_alignment.py` (D103 §6.1).",
        "",
        'namespace core          = "urn:eigenius:core";',
        'namespace eigentt       = "urn:eigenius:eigentt";',
        'namespace lexicon       = "urn:eigenius:lexicon";',
        'namespace prov          = "urn:eigenius:prov";',
        'namespace justification = "urn:eigenius:justification";',
        'namespace reference     = "urn:eigenius:reference";',
        'namespace align         = "urn:eigenius:align";',
        'namespace doc           = "urn:eigenius:doc";',
        'namespace lit           = "urn:eigenius:reference:lit";',
        'namespace wrn           = "urn:eigenius:pub:wrn";',
        'namespace wdoc          = "urn:eigenius:pub:wrn-doc";',
        'namespace wrn_ent       = "urn:eigenius:pub:wrn-ent";',
        'namespace wrn_align     = "urn:eigenius:pub:wrn-align";',
        "",
        "// Cross-walk predicate equating a JATS document-model `reference:Reference` (`wdoc:work_R*`)",
        "// with the curated chain `reference:Reference` (`lit:*`) sharing the same DOI and PMID.",
        "axiom wrn_align:SamePublishedWork : reference:Reference -> reference:Reference -> Prop",
        "",
        "resource wrn_align:warrant_entity_alignment : prov:Source {",
        "    prov:was_attributed_to = wdoc:encoding_agent;",
        '    core:short_name        = "warrant_entity_alignment";',
        '    core:description       = "Deterministic symbol, accession, and Cellosaurus/DepMap cross-walk from Stage-A document-local tokens to typed WRN domain entities (D103 Decision D2).";',
        "}",
        "",
        "// ── Stage-A `doc:*` -> `wrn_ent:*` entity alignments (`align:DenotesEntity`) ──────────",
        "",
    ]
    count = 1  # warrant_entity_alignment (axiom is also a resource in ESL: +1 below)
    count += 1

    for idx, (doc_curie, ent_curie, rationale) in enumerate(STAGE_A_ALIGNMENTS, start=1):
        local_slug = doc_curie.split(":", 1)[1]
        decl_id = f"denotes_{idx:03d}_{local_slug}"
        decl_iri = f"urn:eigenius:pub:wrn-align:{decl_id}"
        lines += [
            f"resource wrn_align:{decl_id} : justification:Declaration {{",
            f'    core:short_name         = "{decl_id}";',
            "    prov:was_attributed_to  = wdoc:encoding_agent;",
            "    prov:had_primary_source = wrn_align:warrant_entity_alignment;",
            f'    prov:rationale          = "{esc(rationale)}";',
            f"    eigentt:proposition     = type_expr(align:DenotesEntity({doc_curie}, {ent_curie}));",
            "}",
            f"resource wrn_align:{decl_id}_trace : prov:DeclarationTrace {{",
            f"    prov:resource           = wrn_align:{decl_id};",
            "    prov:was_attributed_to  = wdoc:encoding_agent;",
            "    prov:had_primary_source = wrn_align:warrant_entity_alignment;",
            '    prov:timestamp          = "2026-11-30T18:00:00Z";',
            "}",
            f"resource wrn_align:{decl_id}_concl : justification:Conclusion {{",
            "    justification:grounds_judgement =",
            "        holds(eigentt:logic_kernel,",
            f'              type_expr(declared("{decl_iri}", align:DenotesEntity({doc_curie}, {ent_curie}), ())),',
            f"              type_expr(justification:Grounds(align:DenotesEntity({doc_curie}, {ent_curie}))));",
            "}",
        ]
        count += 3

    # Bibliography cross-walk for the 18 curated references in 02-literature.esl
    doc_model = json.loads(DOC_JSON.read_text(encoding="utf-8"))
    bib_by_rid = {r["rid"]: r for r in doc_model["bibliography"]}
    lit_esl = LIT_ESL.read_text(encoding="utf-8")

    covered_rids = set()
    lines += [
        "",
        "// ── JATS `wdoc:work_R*` <-> `02-literature.esl` `lit:*` cross-walk (18 works) ─────────",
        "",
    ]
    for m in re.finditer(r"resource (wrnlit:\S+) : reference:Citation \{([^}]+)\}", lit_esl):
        cites = re.search(r"reference:cites\s*=\s*(\S+);", m.group(2)).group(1)
        label = re.search(r'reference:reference_label\s*=\s*"(\d+)"', m.group(2)).group(1)
        rid = f"R{label}"
        covered_rids.add(rid)
        b = bib_by_rid[rid]
        eq_id = f"same_work_{rid}"
        eq_iri = f"urn:eigenius:pub:wrn-align:{eq_id}"
        pmid = b.get("pmid", "")
        doi = b.get("doi", "")
        lines += [
            f"resource wrn_align:{eq_id} : justification:Declaration {{",
            f'    core:short_name         = "{eq_id}";',
            "    prov:was_attributed_to  = wdoc:encoding_agent;",
            "    prov:had_primary_source = wrn_align:warrant_entity_alignment;",
            f'    prov:rationale          = "JATS ref [{label}] (wdoc:work_{rid}) and {cites} share PMID {pmid} / DOI {doi}.";',
            f"    eigentt:proposition     = type_expr(wrn_align:SamePublishedWork(wdoc:work_{rid}, {cites}));",
            "}",
            f"resource wrn_align:{eq_id}_trace : prov:DeclarationTrace {{",
            f"    prov:resource           = wrn_align:{eq_id};",
            "    prov:was_attributed_to  = wdoc:encoding_agent;",
            "    prov:had_primary_source = wrn_align:warrant_entity_alignment;",
            '    prov:timestamp          = "2026-11-30T18:00:00Z";',
            "}",
            f"resource wrn_align:{eq_id}_concl : justification:Conclusion {{",
            "    justification:grounds_judgement =",
            "        holds(eigentt:logic_kernel,",
            f'              type_expr(declared("{eq_iri}", wrn_align:SamePublishedWork(wdoc:work_{rid}, {cites}), ())),',
            f"              type_expr(justification:Grounds(wrn_align:SamePublishedWork(wdoc:work_{rid}, {cites}))));",
            "}",
        ]
        count += 3

    # CiTO Citation resources for the remaining 31 JATS bibliography works (49 / 49 total)
    lines += [
        "",
        "// ── Additional CiTO `reference:Citation`s completing all 49 JATS references ───────────",
        "",
    ]
    for b in doc_model["bibliography"]:
        rid = b["rid"]
        if rid in covered_rids:
            continue
        label = b["label"]
        cito_type, rationale = EXTRA_REF_CITO[rid]
        lines += [
            f"resource wrn_align:cite_{rid} : reference:Citation {{",
            f'    core:short_name           = "cite_{rid}";',
            "    prov:was_attributed_to    = wdoc:authors;",
            f"    reference:cites           = wdoc:work_{rid};",
            f"    reference:citation_type   = {cito_type};",
            f'    reference:reference_label = "{label}";',
            f'    prov:rationale            = "{esc(rationale.strip())}";',
            "}",
        ]
        count += 1

    return "\n".join(lines) + "\n", count


def main() -> int:
    ent_esl, ent_n = build_domain_entities()
    OUT_ENTITIES.write_text(ent_esl, encoding="utf-8")
    align_esl, align_n = build_alignment_layer()
    OUT_ALIGN.write_text(align_esl, encoding="utf-8")
    print(
        f"OK: wrote {OUT_ENTITIES.relative_to(REPO_ROOT)} ({ent_n} resources) and "
        f"{OUT_ALIGN.relative_to(REPO_ROOT)} ({align_n} resources, {len(STAGE_A_ALIGNMENTS)} Stage-A alignments, 49/49 CiTO refs)."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
