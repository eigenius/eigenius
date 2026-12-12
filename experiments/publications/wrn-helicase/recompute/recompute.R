# Recompute the statistics behind observations 1, 2, 3 and 5 of the author note.
#
# Usage: Rscript recompute.R <slices_dir> <prepared_dir>
#   slices_dir   = ../data/slices (Supplementary Table 1 CSV, if_ed5_long.csv)
#   prepared_dir = output of prepare.py (ed3b_day10.csv, ed10_long.csv)
suppressMessages(library(lme4))
args <- commandArgs(trailingOnly = TRUE)
slices <- args[1]; prep <- args[2]
cat(R.version.string, "\n\n")

# ── Observation 1: ED Fig. 2b counts and test; 2c/2d Spearman correlations (generate_figs.Rmd:54, 316-357) ──
cat("== Observation 1: WRN dependency vs MS deletions, Spearman\n")
x <- read.csv(file.path(slices, "wrn_supplementary_table_1.csv"),
              na.strings = c("NA", "NaN", ""), stringsAsFactors = FALSE)
m <- subset(x, CCLE_MSI == "MSI")
cat(sprintf("MSI lines: %d; CRISPR score: %d; DRIVE score: %d; both: %d; avg_WRN_dep: %d\n",
            nrow(m), sum(!is.na(m$CRISPR_WRN_CERES)), sum(!is.na(m$DRIVE_WRN_D2)),
            sum(!is.na(m$CRISPR_WRN_CERES) & !is.na(m$DRIVE_WRN_D2)), sum(!is.na(m$avg_WRN_dep))))
cm <- subset(m, as.character(common_MSI_lineage) %in% c("1", "TRUE"))
cat(sprintf("MSI lines in MSI-predominant lineages (ED Fig. 2b n): %d\n", nrow(cm)))
raw <- subset(read.csv(file.path(slices, "wrn_supplementary_table_1.csv"), na.strings = "NA",
                       colClasses = "character"), CCLE_MSI == "MSI")
keep <- !is.na(raw$avg_WRN_dep)
cat(sprintf("avg_WRN_dep coded \"NaN\": %d MSI lines; an NA-only filter keeps %d (all MSI), %d (MSI-predominant)\n",
            sum(raw$avg_WRN_dep == "NaN", na.rm = TRUE), sum(keep),
            sum(keep & raw$common_MSI_lineage %in% c("1", "TRUE"))))
# ED Fig. 2b (generate_figs.Rmd:316-320 plot, 355-357 test): every line with an MS-deletion value
um <- subset(m, !(as.character(common_MSI_lineage) %in% c("1", "TRUE")))
mss <- subset(x, CCLE_MSI == "MSS" & !is.na(ms_deletions_normed))
cat(sprintf("ED Fig. 2b: MSS plotted %d (screened %d); MSI infrequent / predominant %d / %d, rank-sum P = %.3g\n",
            nrow(mss), sum(!is.na(mss$avg_WRN_dep)), nrow(um), nrow(cm),
            wilcox.test(cm$ms_deletions_normed, um$ms_deletions_normed)$p.value))
cat(sprintf("ED Fig. 2b, screened MSI only: %d / %d, rank-sum P = %.3g\n",
            sum(!is.na(um$avg_WRN_dep)), sum(!is.na(cm$avg_WRN_dep)),
            wilcox.test(cm$ms_deletions_normed[!is.na(cm$avg_WRN_dep)],
                        um$ms_deletions_normed[!is.na(um$avg_WRN_dep)])$p.value))
spear <- function(d, label) {
  n <- sum(complete.cases(d$ms_deletions_normed, d$avg_WRN_dep))
  e <- cor.test(d$ms_deletions_normed, d$avg_WRN_dep, method = "spearman")
  a <- cor.test(d$ms_deletions_normed, d$avg_WRN_dep, method = "spearman", exact = FALSE)
  cat(sprintf("%s: rho = %.3f, n = %d, P (AS 89 exact method) = %.3g, P (t approximation) = %.3g, P (normal) = %.3g\n",
              label, e$estimate, n, e$p.value, a$p.value, 2 * pnorm(-abs(e$estimate) * sqrt(n - 1))))
}
spear(m, "all MSI (ED Fig. 2c)")
spear(cm, "MSI-predominant lineages (ED Fig. 2d)")
# Exact permutation P by importance sampling. Proposal: assign ranks in a random order, each drawn
# from the unused ones with weight exp(-theta * (j - (n + 1 - i))^2 / n); the proposal probability of
# every permutation is computed exactly, so mean(1{rho <= r} / (n! q)) is unbiased for P(rho <= r).
is_tail <- function(r, n, theta, N) {
  avail <- matrix(1, N, n); Tsum <- numeric(N); logq <- numeric(N); J <- 1:n
  for (i in sample(n)) {
    w <- avail * matrix(exp(-theta * (J - (n + 1 - i))^2 / n), N, n, byrow = TRUE)
    cum <- w; for (k in 2:n) cum[, k] <- cum[, k - 1] + w[, k]
    j <- pmin(n, 1 + rowSums(cum < runif(N) * cum[, n]))
    logq <- logq + log(w[cbind(1:N, j)]) - log(cum[, n])
    avail[cbind(1:N, j)] <- 0; Tsum <- Tsum + i * j
  }
  rho <- 1 - 6 * (2 * sum(J^2) - 2 * Tsum) / (n^3 - n)
  v <- (rho <= r + 1e-12) * exp(-lgamma(n + 1) - logq)
  c(p = mean(v), rel_se = sd(v) / sqrt(N) / mean(v))
}
set.seed(11)
nm <- sum(complete.cases(m$ms_deletions_normed, m$avg_WRN_dep))
rho_obs <- cor(m$ms_deletions_normed, m$avg_WRN_dep, method = "spearman", use = "complete.obs")
v <- is_tail(-0.55, nm, 0.06, 50000)
cat(sprintf("importance sampling check, rho <= -0.55: one-sided P = %.3g (rel SE %.2f); AS 89 = %.3g\n",
            v["p"], v["rel_se"], .Call(stats:::C_pRho, round((1 + 0.55) * (nm^3 - nm) / 6) - 1, nm, FALSE)))
v <- is_tail(rho_obs, nm, 0.2, 100000)
cat(sprintf("all MSI, exact permutation P (importance sampling): two-sided %.3g (rel SE %.2f)\n",
            2 * v["p"], v["rel_se"]))
cat("AS 89 exact-method P against rho at n = 51 (synthetic ranks):\n")
set.seed(1); n <- 51; xs <- 1:n
for (target in c(-0.60, -0.65, -0.70, -0.72, -0.74)) {
  best <- NULL
  for (k in 1:4000) {
    y <- rank(target * scale(xs) + sqrt(1 - target^2) * rnorm(n))
    r <- cor(xs, y, method = "spearman")
    if (is.null(best) || abs(r - target) < abs(best$r - target)) best <- list(r = r, y = y)
  }
  cat(sprintf("  rho = %.3f: AS 89 = %.3g, t approximation = %.3g\n", best$r,
              cor.test(xs, best$y, method = "spearman")$p.value,
              cor.test(xs, best$y, method = "spearman", exact = FALSE)$p.value))
}

# ── Observation 2: ED Fig. 3b competition assay, day 10 (MOESM6). The authors' model,
#    lm(value ~ is_WRN + guide), is in WRN_stats_calcs.Rmd:34-38; their input sheet is not deposited.
cat("\n== Observation 2: ED Fig. 3b day 10, sgWRN1-3 vs sgCh2-2/-4 (pan-essential controls excluded)\n")
e3 <- subset(read.csv(file.path(prep, "ed3b_day10.csv")), !guide %in% c("sgPolR2D", "sgMYC"))
e3$is_WRN <- factor(grepl("WRN", e3$guide))
for (cl in c("ES2", "OVK18", "SW620", "KM12")) {
  k <- subset(e3, cell_line == cl)
  a <- anova(lm(value ~ is_WRN + guide, k))
  nested_F <- a$"Mean Sq"[1] / a$"Mean Sq"[2]                  # is_WRN tested against guide (1, 3 df)
  m1 <- lmer(value ~ is_WRN + (1 | guide), k, REML = FALSE)
  m0 <- lmer(value ~ 1 + (1 | guide), k, REML = FALSE)
  l <- anova(m0, m1)
  gm <- aggregate(value ~ guide + is_WRN, k, mean)
  s <- t.test(value ~ is_WRN, gm, var.equal = TRUE)
  cat(sprintf("%-5s lm: F(1,%d) = %.1f, P = %.3g | guide F(3,%d) = %.2f, P = %.3g | guide as random effect: F(1,3) = %.1f, P = %.3g (t-test on guide means P = %.3g) | ML LRT P = %.3g\n",
              cl, a$Df[3], a$F[1], a$"Pr(>F)"[1], a$Df[3], a$F[2], a$"Pr(>F)"[2],
              nested_F, pf(nested_F, 1, 3, lower.tail = FALSE), s$p.value, l$"Pr(>Chisq)"[2]))
  cat("      guide means:", paste(sprintf("%s %.4f", gm$guide, gm$value), collapse = ", "), "\n")
}

# ── Observation 3: ED Fig. 5b/d/f mean log fold-changes (intensity_calcs.Rmd: log10) ──
cat("\n== Observation 3: ED Fig. 5 mean log fold-change, sgWRN2/3 vs sgCh2-2\n")
f <- subset(read.csv(file.path(slices, "if_ed5_long.csv")), value > 0)
for (cl in unique(f$cell_line)) for (rd in unique(f$readout)) {
  r <- subset(f, cell_line == cl & readout == rd); if (!nrow(r)) next
  mu10 <- tapply(log10(r$value), r$guide, mean); mue <- tapply(log(r$value), r$guide, mean)
  ko <- setdiff(names(mu10), "sgCh2-2")
  cat(sprintf("%-6s %-6s cells %s: log10 %.3f, ln %.3f\n", cl, rd,
              paste(table(r$guide)[c("sgCh2-2", ko)], collapse = "/"),
              mean(mu10[ko]) - mu10["sgCh2-2"], mean(mue[ko]) - mue["sgCh2-2"]))
}

# ── Observation 5: ED Fig. 10 pairwise two-way ANOVAs (WRN_stats_calcs.Rmd:214-330) ──
cat("\n== Observation 5: ED Fig. 10, lm(value ~ CL + guide) on shRFP-normalized values\n")
d <- read.csv(file.path(prep, "ed10_long.csv"), stringsAsFactors = FALSE)
d$CL <- c("Ch2+sgCh2-2", "Ch3+5+sgCh2-2", "Ch3+5+sgMLH1-1", "Ch3+5+sgMLH1-2")[d$block]
dev <- max(unlist(lapply(split(d, list(d$sheet, d$block), drop = TRUE),
                         function(b) abs(b$norm - b$raw / mean(b$raw[b$guide == "shRFP"])))))
cat(sprintf("max |norm - raw/mean(shRFP)| over all blocks: %.2g\n", dev))
pairs <- list(c("Ch2+sgCh2-2", "Ch3+5+sgCh2-2"), c("Ch3+5+sgCh2-2", "Ch3+5+sgMLH1-1"),
              c("Ch3+5+sgCh2-2", "Ch3+5+sgMLH1-2"))
for (sh in c("ED Fig 10c", "ED Fig 10f")) {
  all_guides <- unique(d$guide[d$sheet == sh])
  for (gs in list(c("shWRN1", "shWRN2"), all_guides)) {
    y <- subset(d, sheet == sh & guide %in% gs)
    ps <- sapply(pairs, function(p) anova(lm(norm ~ CL + guide, subset(y, CL %in% p)))$"Pr(>F)"[1])
    cat(sprintf("%s [%s]: * vs dagger %.3g, dagger vs double-dagger %.3g, dagger vs section %.3g\n",
                sh, paste(gs, collapse = "+"), ps[1], ps[2], ps[3]))
  }
}
