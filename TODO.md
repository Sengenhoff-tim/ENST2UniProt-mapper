# TODO

## Open

- [ ] **Validation safety net**: keep `//TODO move upstream` in
  `src/variant/collection.rs` and watch whether `VALIDATION SAFETY NET` ever
  shows up in the rejection summary.
- [ ] **`*` inside an ENST sequence**: decide how to handle an internal stop
  in an Ensembl protein sequence, e.g. write it as the amino acid code `X`.

## Done

- [x] **Dependency upgrades**: quick-xml 0.37 → 0.42 (rust-version 1.86),
  reqwest 0.12 → 0.13.
