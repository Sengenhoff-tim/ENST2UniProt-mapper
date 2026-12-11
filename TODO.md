# TODO

## Open

- [ ] **Remove EBI from main** (branch off first to keep it), then on main:
  - remove `src/ebi/` and `//mod ebi;`
  - remove the commented-out EBI blocks in `main.rs`, `pipeline/run.rs` and
    `pipeline/uniprot_entries.rs`
  - remove the `--ebi-variants` and `--source-type` flags
  - remove the EBI mentions in the help texts of `--sample-variants`,
    `--include-uniprot-variants` and `--api-timeout-secs`
  - update the workflow doc in `pipeline/mod.rs` (steps 5–6) and the
    "async kept for EBI" comments (`MAX_CONCURRENT_ENTRIES`, `process_entries` call)
  - replace the concurrency in `process_entries` with a sequential loop
    (see the TODO comment in `pipeline/uniprot_entries.rs`)
- [ ] **Validation safety net**: keep `//TODO move upstream` in
  `src/variant/collection.rs` and watch whether `VALIDATION SAFETY NET` ever
  shows up in the rejection summary.
- [ ] **`*` inside an ENST sequence**: decide how to handle an internal stop
  in an Ensembl protein sequence, e.g. write it as the amino acid code `X`.

## Done

- [x] **Dependency upgrades**: quick-xml 0.37 → 0.42 (rust-version 1.86),
  reqwest 0.12 → 0.13.
