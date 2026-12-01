"""Controlled-English (CNL) rendering of all 25 Methods subsections,
Code & Data Availability, and Supplementary Material descriptors
(`241` source discourse units in `03-methods-avail.txt`) for Chan et al., Nature 2019.

Follows `docs/method/controlled-english-style-guide.md` and incorporates the verified
D93/D95 quantity sentences from `experiments/parsing/quantities/corpus.tsv`.
"""

from __future__ import annotations

from typing import Dict, List

METHODS_AND_AVAILABILITY_CNL: Dict[str, List[str]] = {
    # ── 1. Genetic dependency data (7 units) ─────────────────────────────────────────────────────
    "#methods/genetic-dependency-data.p0.s0": [
        "CRISPR dependency data were taken from the 18Q4 Avana dataset.",
    ],
    "#methods/genetic-dependency-data.p0.s1": [
        "The Avana dataset contains gene dependencies estimated for each gene and cell line with the algorithm CERES.",
    ],
    "#methods/genetic-dependency-data.p0.s2": [
        "RNAi dependency data were derived from project DRIVE.",
        "RNAi dependency data were reprocessed with the algorithm DEMETER2.",
    ],
    "#methods/genetic-dependency-data.p0.s3": [
        "Aggregate WRN dependency scores were computed for each cell line by averaging RNAi and CRISPR dependency scores.",
    ],
    "#methods/genetic-dependency-data.p0.s4": [
        "The lower hinge corresponds to the 25th percentile.",
        "The upper hinge corresponds to the 75th percentile.",
    ],
    "#methods/genetic-dependency-data.p0.s5": [
        "Whiskers extend from each hinge to extreme values within 1.5 interquartile ranges.",
    ],
    "#methods/genetic-dependency-data.p0.s6": [
        "A dependency score of 0 represents the median score of negative control genes.",
        "A dependency score of -1 represents the median score of pan-essential genes.",
    ],
    # ── 2. Genomics data (5 units) ───────────────────────────────────────────────────────────────
    "#methods/genomics-data.p0.s0": [
        "The DepMap 18Q4 release supplied cell line expression, copy number and mutation data.",
    ],
    "#methods/genomics-data.p0.s1": [
        "RPPA protein abundance data were taken from CCLE.",
    ],
    "#methods/genomics-data.p0.s2": [
        "The DepMap portal provides the cell line omics datasets.",
    ],
    "#methods/genomics-data.p0.s3": [
        "In Extended Data Figure 2b, the lower hinge corresponds to the 25th percentile.",
        "In Extended Data Figure 2b, the upper hinge corresponds to the 75th percentile.",
    ],
    "#methods/genomics-data.p0.s4": [
        "Whiskers extend from each hinge to extreme values within 1.5 interquartile ranges.",
    ],
    # ── 3. Cell line annotations (2 units) ───────────────────────────────────────────────────────
    "#methods/cell-line-annotations.p0.s0": [
        "The DepMap 18Q4 release provides primary disease site annotations for each cell line.",
    ],
    "#methods/cell-line-annotations.p0.s1": [
        "Functional TP53 status in 966 cell lines was annotated from nutlin-3 sensitivity datasets and a CCLE p53 expression signature.",
    ],
    # ── 4. Microsatellite classification (7 units) ───────────────────────────────────────────────
    "#methods/microsatellite-classification.p0.s0": [
        "MSI classifications were obtained from Phase II of the CCLE project.",
    ],
    "#methods/microsatellite-classification.p0.s1": [
        "CCLE classifications used total deletion counts and microsatellite deletion fractions.",
        "Sequencing sources included WES, WGS and hybrid-capture datasets.",
    ],
    "#methods/microsatellite-classification.p0.s2": [
        "Deletion features classified each cell line into MSI lines, microsatellite-stable lines or indeterminate lines.",
    ],
    "#methods/microsatellite-classification.p0.s3": [
        "Analyses excluded indeterminate cell lines unless stated otherwise.",
    ],
    "#methods/microsatellite-classification.p0.s4": [
        "We averaged microsatellite deletion counts and deletion fractions across available data sources for each cell line.",
    ],
    "#methods/microsatellite-classification.p0.s5": [
        "Linear regression models removed scale differences and offset differences across sequencing data sources.",
    ],
    "#methods/microsatellite-classification.p0.s6": [
        "Supplementary Table 1 provides the normalized microsatellite deletion counts and deletion fractions.",
    ],
    # ── 5. MMR status (7 units) ──────────────────────────────────────────────────────────────────
    "#methods/mmr-status.p0.s0": [
        "MMR status was determined from omics data for the genes MSH2 and MSH6.",
        "MMR status also used omics data for the genes MLH1 and PMS2.",
    ],
    "#methods/mmr-status.p0.s1": [
        "Each MMR gene was evaluated for deleterious mutation, copy-number deletion or low mRNA expression.",
    ],
    "#methods/mmr-status.p0.s2": [
        "An MMR gene was classified as inactivated under deleterious mutation, deletion or low expression.",
        "Inactivation of any MMR gene classified a cell line as having MMR loss.",
    ],
    "#methods/mmr-status.p0.s3": [
        "Cell lines lacking expression data or copy-number data received an unassigned MMR status.",
    ],
    "#methods/mmr-status.p0.s4": [
        "MSI cell lines with RPPA levels below -1 were annotated with low MSH2 or MSH6 protein expression.",
    ],
    "#methods/mmr-status.p0.s5": [
        "RPPA data were not used to call MMR loss because many cell lines lacked RPPA measurements.",
    ],
    "#methods/mmr-status.p0.s6": [
        "CCLE variant annotations classified POLE mutation status as damaging, hotspot-missense or other.",
    ],
    # ── 6. Differential dependency analysis (3 units) ────────────────────────────────────────────
    "#methods/differential-dependency-analysis.p0.s0": [
        "Linear models in the package Limma identified genes with preferential dependency in MSI cell lines compared to MSS cell lines.",
    ],
    "#methods/differential-dependency-analysis.p0.s1": [
        "Moderated t-statistics estimated mean dependency differences between MSS and MSI cell lines.",
        "Empirical-Bayes moderated t-statistics also provided P values for each gene.",
    ],
    "#methods/differential-dependency-analysis.p0.s2": [
        "The Benjamini-Hochberg method computed false-discovery-rate Q values.",
    ],
    # ── 7. Dependency and biomarker analysis (4 units) ───────────────────────────────────────────
    "#methods/dependency-and-biomarker-analysis.p0.s0": [
        "Cell lines with an average dependency score below -0.5 were classified as dependent.",
    ],
    "#methods/dependency-and-biomarker-analysis.p0.s1": [
        "We computed positive predictive value and sensitivity for each biomarker relationship.",
    ],
    "#methods/dependency-and-biomarker-analysis.p0.s2": [
        "MSI status predicted WRN dependency across all cell lines or within MSI-predominant lineages.",
    ],
    "#methods/dependency-and-biomarker-analysis.p0.s3": [
        "Equivalent biomarker analyses evaluated KRAS, BRAF and PIK3CA dependencies.",
        "Equivalent biomarker analyses also evaluated MDM2, ERBB2, NRAS and CTNNB1 dependencies.",
    ],
    # ── 8. Assessing potential WRN synthetic lethality (3 units) ─────────────────────────────────
    "#methods/assessing-potential-wrn-synthetic-lethality.p0.s0": [
        "Functional gene loss status across the genome was determined with the MMR gene loss criteria.",
    ],
    "#methods/assessing-potential-wrn-synthetic-lethality.p0.s1": [
        "Linear regression models assessed the contributions of MSI status and individual gene loss to WRN dependency.",
    ],
    "#methods/assessing-potential-wrn-synthetic-lethality.p0.s2": [
        "Extended Data Figure 9a plots linear model coefficients and P values for MSI status after controlling for each gene loss.",
    ],
    # ── 9. mRNA-sequencing (4 units) ─────────────────────────────────────────────────────────────
    "#methods/mrna-sequencing.p0.s0": [
        "Cas9-expressing cell line SW48 was transduced with the guide RNA sgCh2-2, the guide RNA sgWRN2 and the guide RNA sgWRN3.",
        "Cas9-expressing cell line OVK18 was transduced with the guide RNA sgCh2-2, the guide RNA sgWRN2 and the guide RNA sgWRN3.",
    ],
    "#methods/mrna-sequencing.p0.s1": [
        "Cells were selected with puromycin.",
        "The RNA was purified 72 h after transduction.",
    ],
    "#methods/mrna-sequencing.p0.s2": [
        "Duplicate cDNA libraries were sequenced on an Illumina NextSeq 500 instrument at DFCI.",
    ],
    "#methods/mrna-sequencing.p0.s3": [
        "The mRNA sequencing experiment was performed once with two biological replicates.",
    ],
    # ── 10. Differential expression analysis (9 units) ───────────────────────────────────────────
    "#methods/differential-expression-analysis.p0.s0": [
        "Differential expression analysis excluded genes with fewer than 1 count per million in more than half of the samples.",
    ],
    "#methods/differential-expression-analysis.p0.s1": [
        "The weighted trimmed-mean method in the package edgeR normalized library sizes across samples.",
    ],
    "#methods/differential-expression-analysis.p0.s2": [
        "The package Limma estimated log fold-change effects of WRN knockout on each gene in each cell line.",
    ],
    "#methods/differential-expression-analysis.p0.s3": [
        "Linear models fit gene expression with cell line and guide RNA group as covariates.",
    ],
    "#methods/differential-expression-analysis.p0.s4": [
        "The voom transformation in the package Limma modeled the mean-variance relationship of log counts before model fitting.",
    ],
    "#methods/differential-expression-analysis.p0.s5": [
        "We extracted log fold-change effect sizes and moderated t-statistics for WRN knockout in each cell line.",
    ],
    "#methods/differential-expression-analysis.p0.s6": [
        "Gene set enrichment analysis tested for upregulated or downregulated gene sets after WRN knockout.",
    ],
    "#methods/differential-expression-analysis.p0.s7": [
        "The package fgsea estimated normalized enrichment scores and P values across Hallmark gene sets.",
    ],
    "#methods/differential-expression-analysis.p0.s8": [
        "GSEA used gene-level t-statistics with 1,000,000 random permutations per cell line.",
    ],
    # ── 11. Cell line and reagents (28 units) ────────────────────────────────────────────────────
    "#methods/cell-line-and-reagents.p0.s0": [
        "CCLE collected cell line ES2, cell line OVK18 and cell line SW620.",
        "CCLE collected cell line SW837, cell line KM12 and cell line SW48.",
        "CCLE collected cell line GCIY, cell line SNU1, cell line HEC50B and cell line SNGM.",
    ],
    "#methods/cell-line-and-reagents.p0.s1": [
        "The DepMap portal lists the repositories for the cell lines.",
    ],
    "#methods/cell-line-and-reagents.p0.s2": [
        "ATCC supplied cell line ES2, cell line SW620 and cell line SW837.",
        "ATCC also supplied cell line SNU1 and cell line SW48.",
    ],
    "#methods/cell-line-and-reagents.p0.s3": [
        "Cell line KM12 originated from an academic laboratory and belongs to the NCI-60 panel.",
    ],
    "#methods/cell-line-and-reagents.p0.s4": [
        "The RIKEN Cell Bank supplied cell line GCIY and cell line OVK18.",
    ],
    "#methods/cell-line-and-reagents.p0.s5": [
        "The Health Science Research Resources Bank supplied cell line SNGM and cell line HEC50B.",
    ],
    "#methods/cell-line-and-reagents.p0.s6": [
        "SNP microarrays confirmed the identities of the cell lines.",
    ],
    "#methods/cell-line-and-reagents.p0.s7": [
        "Academic collaborators provided cell line HCT116 and its chromosome-transfer derivatives.",
    ],
    "#methods/cell-line-and-reagents.p0.s8": [
        "The HCT116 derivatives were provided by Richard Boland, Ajay Goel and Minoru Koi.",
    ],
    "#methods/cell-line-and-reagents.p0.s9": [
        "Researchers can obtain the cell lines from their respective repositories.",
    ],
    "#methods/cell-line-and-reagents.p0.s10": [
        "The medium was supplemented with 10% FBS, antibiotics and glutamine unless stated otherwise.",
    ],
    "#methods/cell-line-and-reagents.p0.s11": [
        "Each cell line was cultured in its recommended basal medium with appropriate FBS supplementation.",
    ],
    "#methods/cell-line-and-reagents.p0.s12": [
        "Project Achilles provided stable Cas9-expressing cell lines transduced with the lentiviral vector pXPR-BRD111.",
    ],
    "#methods/cell-line-and-reagents.p0.s13": [
        "Addgene distributes the plasmid pXPR-BRD111.",
    ],
    "#methods/cell-line-and-reagents.p1.s0": [
        "The organoid CCLF-CORE-0001-T was derived from a female patient with stage II MSI colon cancer and MLH1 promoter methylation.",
    ],
    "#methods/cell-line-and-reagents.p1.s1": [
        "Patient samples were collected with informed consent at DFCI.",
    ],
    "#methods/cell-line-and-reagents.p1.s2": [
        "All procedures followed a protocol approved by the Institutional Review Board at DFCI.",
    ],
    "#methods/cell-line-and-reagents.p1.s3": [
        "Translational research staff labeled patient samples with unique identifiers before laboratory processing.",
    ],
    "#methods/cell-line-and-reagents.p1.s4": [
        "Authorized research staff maintained the link to protected health information in a restricted database.",
    ],
    "#methods/cell-line-and-reagents.p1.s5": [
        "Sample handling followed institutional medical ethical guidelines.",
    ],
    "#methods/cell-line-and-reagents.p1.s6": [
        "Tumor resections were transported on wet ice in DMEM medium supplemented with 10% FBS and antimicrobials.",
    ],
    "#methods/cell-line-and-reagents.p1.s7": [
        "Tumor resections were digested in 5 ml of DMEM medium containing 10% FBS, collagenase and dispase.",
    ],
    "#methods/cell-line-and-reagents.p1.s8": [
        "The digestion flask was kept on a rotator at 37 °C for 1 h.",
    ],
    "#methods/cell-line-and-reagents.p1.s9": [
        "Dissociated cells were spun for 5 min.",
    ],
    "#methods/cell-line-and-reagents.p1.s10": [
        "Cell pellets were resuspended in medium.",
        "Resuspended cells were embedded in Matrigel.",
    ],
    "#methods/cell-line-and-reagents.p1.s11": [
        "The colorectal cancer organoids reached a confluence of 80–90%.",
        "Confluent colorectal cancer organoids were split with cold PBS and TrypLE Express.",
    ],
    "#methods/cell-line-and-reagents.p1.s12": [
        "The organoid CCLF-CORE-0001-T will be deposited with an external distributor.",
    ],
    "#methods/cell-line-and-reagents.p2.s0": [
        "All cell lines tested negative for mycoplasma.",
    ],
    # ── 12. Generation of ectopic WRN cDNA expressing cell lines (5 units) ───────────────────────
    "#methods/generation-of-ectopic-wrn-cdna-expressing-cell-l.p0.s0": [
        "Academic collaborators provided wild-type WRN cDNA plasmids and double-mutant WRN cDNA plasmids.",
        "Academic collaborators also provided exonuclease-dead E84A WRN cDNA plasmids and helicase-dead K577M WRN cDNA plasmids.",
    ],
    "#methods/generation-of-ectopic-wrn-cdna-expressing-cell-l.p0.s1": [
        "Prior biochemical studies demonstrated loss of enzymatic activity in the missense WRN mutants.",
    ],
    "#methods/generation-of-ectopic-wrn-cdna-expressing-cell-l.p0.s2": [
        "WRN cDNA sequences were cloned into the lentiviral vector pLX-TRC209 with a neomycin selection marker.",
    ],
    "#methods/generation-of-ectopic-wrn-cdna-expressing-cell-l.p0.s3": [
        "Sanger sequencing confirmed sequence identity of the expression vectors and integrated genomic DNA.",
    ],
    "#methods/generation-of-ectopic-wrn-cdna-expressing-cell-l.p0.s4": [
        "Lentiviral transduction generated stable ectopic WRN cDNA lines in Cas9-expressing cell line KM12.",
    ],
    # ── 13. Lentiviral production (1 unit) ───────────────────────────────────────────────────────
    "#methods/lentiviral-production.p0.s0": [
        "Lentivirus was produced in HEK293T cells according to Broad Institute protocols.",
    ],
    # ── 14. sgRNAs (9 units) ─────────────────────────────────────────────────────────────────────
    "#methods/sgrnas.p0.s0": [
        "Validation sgRNAs were designed with the Broad Institute sgRNA Designer.",
    ],
    "#methods/sgrnas.p0.s1": [
        "WRN validation guides included the guide RNA sgWRN1, the guide RNA sgWRN2 and the guide RNA sgWRN3.",
    ],
    "#methods/sgrnas.p0.s2": [
        "The exon-intron junction guide RNA sgWRN-EIJ was designed with the DESKGEN Cloud tool.",
    ],
    "#methods/sgrnas.p0.s3": [
        "The guide RNA sgWRN-EIJ targets the sequence AGCACGTACATAAGCATCAG.",
    ],
    "#methods/sgrnas.p0.s4": [
        "Chromosome 2 intergenic negative controls included the guide RNA sgCh2-2 and the guide RNA sgCh2-4.",
    ],
    "#methods/sgrnas.p0.s5": [
        "Pan-essential CRISPR controls targeted POLR2D and MYC.",
    ],
    "#methods/sgrnas.p0.s6": [
        "Validation sgRNAs were cloned into the lentiviral vector pXPR-BRD003.",
        "Sanger sequencing verified the sgRNA vector inserts.",
    ],
    "#methods/sgrnas.p0.s7": [
        "MLH1 knockout guides included the guide RNA sgMLH1-1 and the guide RNA sgMLH1-2.",
    ],
    "#methods/sgrnas.p0.s8": [
        "MLH1 sgRNAs were cloned into the Cas9 lentiviral vector pXPR-BRD051.",
    ],
    # ── 15. shRNAs (6 units) ─────────────────────────────────────────────────────────────────────
    "#methods/shrnas.p0.s0": [
        "WRN shRNAs were selected from project DRIVE.",
    ],
    "#methods/shrnas.p0.s1": [
        "WRN knockdown reagents included the hairpin RNA shWRN1 and the hairpin RNA shWRN2.",
    ],
    "#methods/shrnas.p0.s2": [
        "Positive pan-essential shRNA controls included the hairpin RNA shPSMD2 and the hairpin RNA shRPS6.",
    ],
    "#methods/shrnas.p0.s3": [
        "Negative shRNA controls included the hairpin RNA shRFP, the hairpin RNA shWRN1-C911 and the hairpin RNA shWRN2-C911.",
    ],
    "#methods/shrnas.p0.s4": [
        "Constitutive shRNAs were cloned into the vector pLKO1-puro.",
        "Doxycycline-inducible shRNAs were cloned into the inducible Cellecta vector.",
    ],
    "#methods/shrnas.p0.s5": [
        "The cells were treated with 0.2 μg/ml of doxycycline for shRNA induction in vitro.",
    ],
    # ── 16. Immunoblotting (8 units) ─────────────────────────────────────────────────────────────
    "#methods/immunoblotting.p0.s0": [
        "Cells were lysed in RIPA buffer supplemented with protease inhibitors and phosphatase inhibitors.",
    ],
    "#methods/immunoblotting.p0.s1": [
        "The cells were treated with 10 μM etoposide and 1 mM hydroxyurea 6 h before collection.",
    ],
    "#methods/immunoblotting.p0.s2": [
        "The lysates were fractionated in 4-12% gels.",
        "Fractionated proteins were transferred to PVDF membranes.",
        "Membranes were blocked for 1 h.",
    ],
    "#methods/immunoblotting.p0.s3": [
        "Immunoblotting used primary antibodies against phospho-Chk2, total Chk2 and gamma-H2AX.",
        "Immunoblotting also used primary antibodies against GAPDH, MLH1, MSH3 and WRN.",
    ],
    "#methods/immunoblotting.p0.s4": [
        "Immunoblotting used infrared-dye secondary antibodies from LI-COR.",
    ],
    "#methods/immunoblotting.p0.s5": [
        "Immunoblots were detected with a near-infrared western blot imaging system.",
    ],
    "#methods/immunoblotting.p0.s6": [
        "Most immunoblots were performed three times.",
        "Selected xenograft and DNA-damage immunoblots were performed twice.",
    ],
    "#methods/immunoblotting.p0.s7": [
        "Figures show representative immunoblot results from one experiment.",
    ],
    # ── 17. Immunofluorescence (27 units) ────────────────────────────────────────────────────────
    "#methods/immunofluorescence.p0.s0": [
        "Immunofluorescence followed an established staining protocol.",
    ],
    "#methods/immunofluorescence.p0.s1": [
        "Cells were seeded onto chamber slides or black microplates 2 days after lentiviral transduction.",
    ],
    "#methods/immunofluorescence.p0.s2": [
        "Immunofluorescence assays seeded cell line SW620, cell line KM12 and cell line SW48 at defined densities.",
        "Immunofluorescence assays also seeded cell line ES2 and cell line OVK18 at defined densities.",
    ],
    "#methods/immunofluorescence.p0.s3": [
        "The cells were fixed 2 days later.",
    ],
    "#methods/immunofluorescence.p0.s4": [
        "Micrographs were acquired by epifluorescence microscopy or laser-scanning confocal microscopy on Zeiss systems.",
    ],
    "#methods/immunofluorescence.p0.s5": [
        "Confocal images represent maximum-intensity projections across five planes with a 0.08 μm step size.",
    ],
    "#methods/immunofluorescence.p0.s6": [
        "Images for quantification were acquired on an Opera Phenix system.",
        "Harmony software analyzed the acquired images.",
    ],
    "#methods/immunofluorescence.p0.s7": [
        "At least 1,000 cells per sample were scored for nuclear signal intensity on background-subtracted images.",
    ],
    "#methods/immunofluorescence.p0.s8": [
        "Box limits represent the 25th percentile and the 75th percentile.",
        "The central bar represents the median value.",
    ],
    "#methods/immunofluorescence.p0.s9": [
        "Error bars represent the 1st percentile and the 99th percentile.",
    ],
    "#methods/immunofluorescence.p0.s10": [
        "Dots represent outliers.",
    ],
    "#methods/immunofluorescence.p0.s11": [
        "Cells exceeding defined nuclear intensity thresholds were classified as having pan-nuclear staining.",
    ],
    "#methods/immunofluorescence.p0.s12": [
        "Spot-detection software counted nuclear foci in the remaining cells.",
    ],
    "#methods/immunofluorescence.p0.s13": [
        "Plots display the proportions of cells with pan-nuclear staining and defined focus counts.",
    ],
    "#methods/immunofluorescence.p0.s14": [
        "Nuclear foci were scored similarly in cells expressing truncated Apple-53BP1.",
    ],
    "#methods/immunofluorescence.p0.s15": [
        "Linear models assessed differences in immunofluorescence intensity after WRN knockout between MSI and MSS cell lines.",
    ],
    "#methods/immunofluorescence.p0.s16": [
        "Linear models fit log-intensity values with guide terms and cell-line intercept terms.",
    ],
    "#methods/immunofluorescence.p0.s17": [
        "The package lsmeans computed contrasts of log-intensity changes after WRN knockout across cell lines.",
    ],
    "#methods/immunofluorescence.p1.s0": [
        "Double immunofluorescence for WRN and fibrillarin followed a published nucleolar staining protocol.",
    ],
    "#methods/immunofluorescence.p1.s1": [
        "Confocal images for WRN localization were acquired on a Zeiss LSM510 microscope.",
    ],
    "#methods/immunofluorescence.p1.s2": [
        "Zeiss Zen Blue software computed weighted Pearson colocalization coefficients across five high-powered fields.",
    ],
    "#methods/immunofluorescence.p1.s3": [
        "Two-tailed t-tests compared colocalization coefficients between MSI cell lines and lineage-matched MSS cell lines.",
    ],
    "#methods/immunofluorescence.p2.s0": [
        "Immunofluorescence used primary antibodies against gamma-H2AX, p21 and phospho-ATM.",
        "Immunofluorescence also used primary antibodies against phospho-Chk2, fibrillarin, phospho-p53 and WRN.",
    ],
    "#methods/immunofluorescence.p3.s0": [
        "Standard immunofluorescence experiments used Alexa Fluor 488 secondary antibodies.",
    ],
    "#methods/immunofluorescence.p3.s1": [
        "Double immunofluorescence experiments used Alexa Fluor 488 secondary antibodies.",
        "Double immunofluorescence experiments also used Alexa Fluor 555 secondary antibodies.",
    ],
    "#methods/immunofluorescence.p3.s2": [
        "Nuclei were counterstained with 1 μg/ml of DAPI after secondary antibody treatment.",
    ],
    "#methods/immunofluorescence.p3.s3": [
        "All immunofluorescence experiments were performed twice.",
    ],
    "#methods/immunofluorescence.p3.s4": [
        "Figures show representative immunofluorescence results from one experiment.",
    ],
    # ── 18. Cell viability assay (21 units) ──────────────────────────────────────────────────────
    "#methods/cell-viability-assay.p0.s0": [
        "Cas9-expressing cell lines were seeded in 100 μl of medium in 96-well plates at line-specific densities.",
    ],
    "#methods/cell-viability-assay.p0.s1": [
        "Adherent cell lines were seeded 1 day before transduction.",
    ],
    "#methods/cell-viability-assay.p0.s2": [
        "Suspension cell line SNU1 was seeded on the day of transduction with 4 μg/ml of polybrene.",
    ],
    "#methods/cell-viability-assay.p0.s3": [
        "Adherent cell lines received medium containing 4 μg/ml of polybrene.",
    ],
    "#methods/cell-viability-assay.p0.s4": [
        "The infection efficiency was >90%.",
    ],
    "#methods/cell-viability-assay.p0.s5": [
        "Experiments were performed in triplicate.",
        "Lentivirus integrated vectors encoding the desired sgRNA.",
        "The plates were spun at 931 RCF for 2 h at 30 °C.",
    ],
    "#methods/cell-viability-assay.p0.s6": [
        "The medium was changed after 1 day.",
        "The medium was changed every 3 days.",
    ],
    "#methods/cell-viability-assay.p0.s7": [
        "Each well received 33 μl of CellTiter-Glo for cell viability measurement.",
    ],
    "#methods/cell-viability-assay.p0.s8": [
        "A PerkinElmer EnVision reader measured luminescence.",
    ],
    "#methods/cell-viability-assay.p0.s9": [
        "Viability values were normalized to the average of negative control sgRNAs in each cell line.",
    ],
    "#methods/cell-viability-assay.p0.s10": [
        "Cell viability experiments were performed three times.",
    ],
    "#methods/cell-viability-assay.p0.s11": [
        "Figures show triplicate measurements from one representative experiment.",
    ],
    "#methods/cell-viability-assay.p0.s12": [
        "Two-way ANOVA tested differences between WRN guides and negative controls while modeling individual guide effects.",
    ],
    "#methods/cell-viability-assay.p1.s0": [
        "Cells of the organoid CCLF-CORE-0001-T were seeded in 40 μl Matrigel domes with or without 0.2 μg/ml of doxycycline.",
    ],
    "#methods/cell-viability-assay.p1.s1": [
        "The medium was changed every 2-3 days.",
    ],
    "#methods/cell-viability-assay.p1.s2": [
        "Nine days after doxycycline treatment, cell viability was assayed with 300 μl of CellTiter-Glo 3D for 45 min.",
    ],
    "#methods/cell-viability-assay.p1.s3": [
        "Three 90 μl aliquots from each well were transferred to a 96-well plate across two biological replicates.",
    ],
    "#methods/cell-viability-assay.p1.s4": [
        "A PerkinElmer EnVision reader measured organoid luminescence.",
    ],
    "#methods/cell-viability-assay.p1.s5": [
        "Organoid viability values represent mean luminescence ratios between doxycycline-treated wells and untreated wells.",
    ],
    "#methods/cell-viability-assay.p1.s6": [
        "Two-tailed t-tests compared each WRN shRNA against its corresponding seed control shRNA.",
    ],
    "#methods/cell-viability-assay.p1.s7": [
        "The organoid viability experiment was performed twice.",
    ],
    # ── 19. Luciferase competitive growth assay (9 units) ────────────────────────────────────────
    "#methods/luciferase-competitive-growth-assay.p0.s0": [
        "Lentiviral transduction generated Cas9 cells expressing firefly luciferase and control cells expressing Renilla luciferase.",
    ],
    "#methods/luciferase-competitive-growth-assay.p0.s1": [
        "Competitive growth assays coseeded firefly-luciferase cells and Renilla-luciferase cells into 96-well plates.",
    ],
    "#methods/luciferase-competitive-growth-assay.p0.s2": [
        "Cells were transduced in six replicates after 1 day.",
        "Transduced cells were selected with puromycin.",
    ],
    "#methods/luciferase-competitive-growth-assay.p0.s3": [
        "Cells were split every 3-4 days.",
        "Cells were assayed with the Dual-Glo Luciferase system every 3-4 days.",
    ],
    "#methods/luciferase-competitive-growth-assay.p0.s4": [
        "A PerkinElmer EnVision reader measured luciferase luminescence.",
    ],
    "#methods/luciferase-competitive-growth-assay.p0.s5": [
        "Competitive growth values represent the ratio of firefly luminescence to Renilla luminescence normalized to negative controls.",
    ],
    "#methods/luciferase-competitive-growth-assay.p0.s6": [
        "Competitive growth assays in Figure 2c were performed three times.",
        "Competitive growth assays in Extended Data Figure 3b were performed three times.",
    ],
    "#methods/luciferase-competitive-growth-assay.p0.s7": [
        "Two-tailed t-tests compared single sgRNAs in Figure 2c.",
    ],
    "#methods/luciferase-competitive-growth-assay.p0.s8": [
        "Two-way ANOVA compared multiple WRN sgRNAs against negative controls in Extended Data Figure 3b.",
    ],
    # ── 20. Clonogenic assay (13 units) ──────────────────────────────────────────────────────────
    "#methods/clonogenic-assay.p0.s0": [
        "Cells were transduced with lentivirus expressing shRNAs.",
    ],
    "#methods/clonogenic-assay.p0.s1": [
        "After 24 h, the medium was replaced with medium containing 2 μg ml⁻¹ puromycin.",
    ],
    "#methods/clonogenic-assay.p0.s2": [
        "After 24 h of puromycin selection, the cells were detached with trypsin.",
        "Detached cells were reseeded into 24-well plates.",
    ],
    "#methods/clonogenic-assay.p0.s3": [
        "Clonogenic assays seeded cell line ES2, cell line OVK18 and cell line SW620 at defined counts.",
        "Clonogenic assays also seeded cell line SW837, cell line KM12, cell line SW48 and cell line HCT116.",
    ],
    "#methods/clonogenic-assay.p0.s4": [
        "The cells were propagated for 2 weeks in puromycin-free medium.",
        "The medium was changed every 3 days.",
    ],
    "#methods/clonogenic-assay.p0.s5": [
        "The cells were fixed with 10% formalin for 30 min.",
        "Fixed cells were stained with 0.1% crystal violet for 30 min.",
    ],
    "#methods/clonogenic-assay.p0.s6": [
        "Cells were washed three times with deionized water for 5 min to remove unbound crystal violet.",
    ],
    "#methods/clonogenic-assay.p0.s7": [
        "Crystal violet dye was extracted with 250 μl of 10% acetic acid for quantification.",
    ],
    "#methods/clonogenic-assay.p0.s8": [
        "Extracted dye aliquots of 50 μl were transferred in triplicate into 96-well plates.",
    ],
    "#methods/clonogenic-assay.p0.s9": [
        "Clonogenic assays were performed three times for Extended Data Figure 3 and twice for Extended Data Figure 10.",
    ],
    "#methods/clonogenic-assay.p0.s10": [
        "A PerkinElmer EnVision reader measured crystal violet absorbance.",
    ],
    "#methods/clonogenic-assay.p0.s11": [
        "Figures show repeat measurements from one representative clonogenic experiment.",
    ],
    "#methods/clonogenic-assay.p0.s12": [
        "Two-way ANOVA evaluated clonogenic survival across chromosome-transferred and MLH1-knockout derivatives of cell line HCT116.",
    ],
    # ── 21. Cell cycle analysis (6 units) ────────────────────────────────────────────────────────
    "#methods/cell-cycle-analysis.p0.s0": [
        "Cas9-expressing cell lines were transduced with lentivirus delivering sgRNAs or shRNAs.",
    ],
    "#methods/cell-cycle-analysis.p0.s1": [
        "The medium was changed after 1 day for antibiotic selection.",
    ],
    "#methods/cell-cycle-analysis.p0.s2": [
        "Four and seven days after transduction, the cells were labeled with EdU.",
        "Labeled cells were harvested for flow cytometry.",
        "Harvested cells were stained for flow cytometry.",
    ],
    "#methods/cell-cycle-analysis.p0.s3": [
        "Stained cells were examined by flow cytometry.",
        "The software FlowJo analyzed the flow-cytometry results.",
    ],
    "#methods/cell-cycle-analysis.p0.s4": [
        "Figures show representative results from two triplicate experiments.",
    ],
    "#methods/cell-cycle-analysis.p0.s5": [
        "Two-way ANOVA compared S-phase cell proportions against the guide RNA sgCh2-2.",
    ],
    # ── 22. Apoptosis assay (7 units) ────────────────────────────────────────────────────────────
    "#methods/apoptosis-assay.p0.s0": [
        "Cas9-expressing cell lines were transduced with lentiviral vectors encoding sgRNAs or shRNAs.",
    ],
    "#methods/apoptosis-assay.p0.s1": [
        "The medium was changed after 1 day without antibiotic selection.",
    ],
    "#methods/apoptosis-assay.p0.s2": [
        "The cells were split 4 days post transduction.",
    ],
    "#methods/apoptosis-assay.p0.s3": [
        "The cells were harvested after seven days for Annexin V and propidium iodide staining.",
    ],
    "#methods/apoptosis-assay.p0.s4": [
        "Stained cells were examined by flow cytometry.",
        "The software FlowJo analyzed the apoptosis flow-cytometry results.",
    ],
    "#methods/apoptosis-assay.p0.s5": [
        "Figures show representative results from two triplicate apoptosis experiments.",
    ],
    "#methods/apoptosis-assay.p0.s6": [
        "Two-way ANOVA compared total apoptotic and dead cell proportions against the guide RNA sgCh2-2.",
    ],
    # ── 23. In vivo xenograft studies (19 units) ─────────────────────────────────────────────────
    "#methods/in-vivo-xenograft-studies.p0.s0": [
        "The Broad Institute IACUC approved the animal studies.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s1": [
        "Animal experiments followed IACUC ethical guidelines.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s2": [
        "Female SHO mice were inoculated subcutaneously in the right hind flank with KM12 cells expressing shWRN1 or shWRN1-C911.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s3": [
        "Calipers measured tumors twice weekly to calculate tumor volumes.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s4": [
        "Primary tumors reached a volume of approximately 100 mm³ before randomization onto control diet or diet containing 625 mg kg⁻¹ doxycycline.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s5": [
        "Mice were kept on assigned diets during the xenograft study.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s6": [
        "Animal body weights were recorded twice weekly for body condition scoring.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s7": [
        "Each xenograft treatment arm included four or five tumors.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s8": [
        "One untreated control mouse was euthanized before day 15 due to tumor ulceration.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s9": [
        "Tumor volumes did not exceed the institutional limit of 2,000 mm³.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s10": [
        "The xenograft study was not blinded.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s11": [
        "No formal sample size calculation was performed.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s12": [
        "One mouse per time point was inoculated on both flanks for target-engagement analysis.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s13": [
        "A linear mixed model with random mouse slopes tested interactions between tumor growth rate and treatment condition.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s14": [
        "The package lme4 fit the maximum-likelihood linear mixed models.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s15": [
        "Likelihood-ratio tests derived P values for growth-rate interactions across treatment conditions.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s16": [
        "Xenograft tumors were harvested at scheduled time points.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s17": [
        "The xenograft growth experiment in Figure 2d was conducted once.",
    ],
    "#methods/in-vivo-xenograft-studies.p0.s18": [
        "Xenograft immunoblots in Figure 2e were performed twice from the same protein lysates.",
    ],
    # ── 24. Telomere PNA-FISH of metaphase spreads (13 units) ────────────────────────────────────
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s0": [
        "Cells were plated in 10 cm dishes without doxycycline.",
    ],
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s1": [
        "Doxycycline-treated dishes received 0.2 μg/ml of doxycycline refreshed every 48 h.",
    ],
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s2": [
        "96 h after the addition of doxycycline, the cells were treated with 10 μg ml⁻¹ of colcemid for three hours.",
        "Colcemid-treated cells were detached with trypsin.",
    ],
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s3": [
        "Half of the cell pellet was saved for immunoblot analysis.",
    ],
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s4": [
        "The remaining cell pellet was treated with hypotonic potassium chloride solution.",
        "Hypotonic-treated cells were fixed in methanol and acetic acid.",
    ],
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s5": [
        "Metaphases were spread onto slides.",
        "Metaphase slides were fixed with 3% formalin.",
    ],
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s6": [
        "Slides received a telomere PNA probe.",
        "The slides were denatured at 85 °C for 3 min.",
    ],
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s7": [
        "Slides were washed sequentially with formamide Tris buffer and sodium chloride Tris buffer.",
    ],
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s8": [
        "A fluorescent DNA probe labeled centromeres.",
    ],
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s9": [
        "A Nikon Eclipse microscope captured metaphase images for processing.",
    ],
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s10": [
        "We analyzed 30–60 metaphases in each experimental condition.",
    ],
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s11": [
        "A two-tailed t-test evaluated metaphase DNA damage in Figure 4e.",
    ],
    "#methods/telomere-pna-fish-of-metaphase-spreads.p0.s12": [
        "Metaphase FISH experiments were performed twice.",
    ],
    # ── 25. Fluorescence-based multiplexed host-cell reactivation (7 units) ──────────────────────
    "#methods/fluorescence-based-multiplexed-host-cell-reactiv.p0.s0": [
        "Multiplexed host-cell reactivation assays measured MMR impairment in isogenic HCT116 cells.",
    ],
    "#methods/fluorescence-based-multiplexed-host-cell-reactiv.p0.s1": [
        "Subconfluent cells were transfected with 50 ng of mismatch-repair reporter plasmid and control plasmid.",
    ],
    "#methods/fluorescence-based-multiplexed-host-cell-reactiv.p0.s2": [
        "Percentage reporter expression was calculated according to the published MMR reporter formula.",
    ],
    "#methods/fluorescence-based-multiplexed-host-cell-reactiv.p0.s3": [
        "Transfected cells were seeded into 12-well plates.",
        "Transfected cells were analyzed by flow cytometry 24 h post transfection.",
    ],
    "#methods/fluorescence-based-multiplexed-host-cell-reactiv.p0.s4": [
        "Host-cell reactivation experiments were performed three times.",
    ],
    "#methods/fluorescence-based-multiplexed-host-cell-reactiv.p0.s5": [
        "Two-tailed t-tests compared parental cell line HCT116 against chromosome-transferred HCT116 derivatives.",
    ],
    "#methods/fluorescence-based-multiplexed-host-cell-reactiv.p0.s6": [
        "Two-way ANOVA compared the guide RNA sgCh2-2 against MLH1 knockout sgRNAs in MMR-restored cell line HCT116.",
    ],
    # ── 26. Code & Data Availability + Supplementary Material (10 units) ─────────────────────────
    "#body/code-data-availability.p0.s0": [
        "Source data for experimental figures are provided with the publication.",
    ],
    "#body/code-data-availability.p0.s1": [
        "Messenger RNA sequencing data were deposited in GEO under accession GSE126464.",
    ],
    "#body/code-data-availability.p0.s2": [
        "Figshare hosts the DepMap omics datasets and dependency datasets used in the analysis.",
    ],
    "#body/code-data-availability.p0.s3": [
        "The Figshare repository contains the DepMap datasets for the WRN study.",
    ],
    "#body/code-data-availability.p0.s4": [
        "The Figshare dataset was published in 2019.",
    ],
    "#body/code-data-availability.p1.s0": [
        "Analysis code is available in the public GitHub repository.",
    ],
    "#body/code-data-availability.p1.s1": [
        "Study materials are accessible through the DepMap WRN portal.",
    ],
    "#supp/sd1.p0.s0": [
        "The Reporting Summary is provided as supplementary material.",
    ],
    "#supp/sd2.p0.s0": [
        "The Supplementary Information Guide is provided as supplementary material.",
    ],
    "#supp/sd3.p0.s0": [
        "Supplementary Table 1 is provided as supplementary material.",
    ],
}
