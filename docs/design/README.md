# Detailed designs

| File | Contents |
| --- | --- |
| `phase1.md` | CRS model and database |
| `phase2.md` | Operations, pipelines, and planning |
| `phase3.md` | Grids and network |
| `phase4.md` | Batches on threads and GPUs |
| `phase5.md` | Programs and the remaining operations |
| `quint/` | Models of behavior over time |
| `lean/` | Proofs about formats and searches |

```sh
cd docs/design/quint
quint test catalog_lookup.qnt
quint run --invariant=safe catalog_lookup.qnt                  # random runs, seconds
quint verify --invariant=safe --max-steps=4 catalog_lookup.qnt # every run up to 4 steps

cd docs/design/lean
lake build
```

`cargo xtask gen-models` writes test cases from the models of Phases 2 to 5 to
`tests/data/models`. Run it after changing one of them.

Use `--max-steps=8` for `connection_pool.qnt`, `--max-steps=5` for `gie_run.qnt`, and `--max-steps=3` for
`insert_session.qnt`. `quint verify` needs Java and downloads Apalache once. When
checking several models at the same time, give each its own `--server-endpoint`.
