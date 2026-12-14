# D-DIFF robustness (DRIVE, GDSC PCR-MSI labels, ED Fig 1b right volcano):
# WRN is STILL the top preferential dependency in Project DRIVE RNAi when MSI
# is called by the orthogonal GDSC PCR panel (MSI-H vs MSS/MSI-L).
suppressMessages({ library(data.table); library(limma) })
dt  <- fread("drive_D2_DRIVE_gene_dep_scores.csv")
g   <- dt[[1]]; M <- as.matrix(dt[, -1]); rownames(M) <- g
s1  <- fread("wrn_supplementary_table_1.csv", fill = TRUE)
gd  <- s1$GDSC_MSI[match(colnames(M), s1$CCLE_ID)]
keep <- !is.na(gd) & gd %in% c("MSI-H", "MSS/MSI-L")
M <- M[, keep]; grp <- factor(gd[keep], levels = c("MSS/MSI-L", "MSI-H"))
M <- M[rowSums(!is.na(M)) >= 3, ]
cat(sprintf("cell lines: %d (MSI-H %d / MSS/MSI-L %d), genes: %d\n",
             ncol(M), sum(grp == "MSI-H"), sum(grp == "MSS/MSI-L"), nrow(M)))
fit <- eBayes(lmFit(M, model.matrix(~ grp)))
tt  <- topTable(fit, coef = 2, number = Inf, sort.by = "none"); tt$gene <- rownames(tt)
neg <- tt[tt$logFC < 0, ]; neg <- neg[order(neg$P.Value), ]
w   <- which(grepl("^WRN \\(", neg$gene))[1]
cat(sprintf("WRN rank: %d of %d; logFC=%.3f modt=%.2f Q=%.3g\n",
            w, nrow(neg), neg$logFC[w], neg$t[w], neg$adj.P.Val[w]))
