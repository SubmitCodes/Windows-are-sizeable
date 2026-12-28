# Repository Agent Instructions

<!-- OPENSPEC-GRAPHIFY:START -->
## OpenSpec + Graphify Workflow

- **Explore & Propose:** Before drafting or finalizing an OpenSpec proposal/design (`openspec/`), query `graphify-out/graph.json` (`graphify affected`, `graphify query`, `graphify callers`, `graphify importers`, `graphify god-nodes`, `graphify cycles`) to map dependencies and blast radius.
- **Implement:** Prefer terse `graphify` lookups (`def`, `callers`, `callees`, `importers`, `chain`, `tests`, `outline`) over broad raw grep when `graphify-out/graph.json` exists.
- **Archive & Keep Fresh:** After archiving an OpenSpec change (or landing a refactor), refresh the graph with `graphify update .` (add `--force` if symbols/files were deleted). Commits in the primary checkout also trigger the detached git hook when installed.
- **Worktrees (e.g. T3 Code):** If `graphify-out/graph.json` is absent in a linked worktree, pass `--graph <primary-checkout>/graphify-out/graph.json` or run `graphify update .` locally.
<!-- OPENSPEC-GRAPHIFY:END -->
