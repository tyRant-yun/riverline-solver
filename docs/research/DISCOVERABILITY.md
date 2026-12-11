# GitHub discovery checklist

## Context

Riverline Solver is the standalone Rust research repository for heads-up
no-limit hold’em postflop solving. The [English README](../../README.md) and
[简体中文说明](../../README.zh-CN.md) should let a first-time visitor distinguish it
from the desktop application or a public installer.

## Problem

Visitors may arrive through a result chart, a topic, or a direct repository link
without knowing which solver, game, or timing boundary it describes. A claim such
as “faster” loses meaning without the comparison baseline, output quality, and
whether the result is train-only, saved, or reopened and ready to query.

## Decision

- **Suggested description:** Rust heads-up no-limit hold’em postflop solver
  research: betting-tree IR, CFR-family training, independent best-response
  verification, and reproducible CPU/CUDA experiments.
- **Suggested topics:** `poker-solver`, `heads-up-poker`, `no-limit-holdem`,
  `game-theory`, `counterfactual-regret-minimization`, `rust`, `cuda`,
  `benchmarking`. Use exact terms where they match the contents; see
  [GitHub's guidance on topics](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/classifying-your-repository-with-topics).
- **Entry points:** Put scope, limitations, and reproduction commands in the root
  README; use the [documentation map](../README.md) for navigation and the
  [research index](README.md) for architecture and algorithm reading. Point readers
  interested in the CPU or CUDA code to the [CPU map](../../src/cpu/README.md) or
  [CUDA lab](../../cuda/README.md).
- **Benchmark links:** Put each figure's workload, protocol, and raw evidence within
  easy reach. Link the [benchmark atlas](../../benchmarks/README.md),
  [baseline identities](../../benchmarks/BASELINES.md), and
  [head-to-head protocol](../../benchmarks/HEAD-TO-HEAD.md) rather than promoting
  isolated numbers. Use alt text and nearby tables or raw-data links so the
  conclusions are useful without reading a chart visually. Treat “full-width
  solved” and “benchmarked” as separate from “could count the tree.”

## Evidence and publishing checks

Before sharing a result, check the repository owner, default branch, scope and
visibility; remove private paths and non-public data, and review
[source provenance](source-provenance.md) and reuse permissions separately. Link
the exact commit or archived result for measured claims. To check discovery,
open the public default branch while signed out, follow the reading paths in both
languages, and search GitHub for the repository name and relevant topics.
[GitHub discovery](https://docs.github.com/en/get-started/exploring-projects-on-github/discovering-projects-on-github)
is not a guarantee of indexing or search rank. This checklist proposes no
repository rename, publish, or settings change.
