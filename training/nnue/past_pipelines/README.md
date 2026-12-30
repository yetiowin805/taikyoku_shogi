# Past training pipelines

The v4.5 and v7 networks were trained from branches that never reached `main`.
Each patch below is one of those branches in full. They are records: nothing in
`main` uses them, and they were not updated for later rule or engine changes.

| Patch | Applies to | What it holds | From |
|---|---|---|---|
| [v45-training.patch](v45-training.patch) | `00bdd24` | v4.5: continues the 512 and 384 v3 networks on recent games, with harder positions sampled more often | [#146](https://github.com/yetiowin805/taikyoku_shogi/pull/146) |
| [v7-training.patch](v7-training.patch) | `b5edce9` | v7: the seven-recipe pilot, then 30 networks (widths 256 and 384, datasets S1–S3, recipes A, Ao, C, Cu and E) | [#221](https://github.com/yetiowin805/taikyoku_shogi/pull/221), [#225](https://github.com/yetiowin805/taikyoku_shogi/pull/225) |
| [v7-admission.patch](v7-admission.patch) | `8595e05` | v7: checks each finished network and enters it in the tournament | [#227](https://github.com/yetiowin805/taikyoku_shogi/pull/227) |

To read or run one, apply it to its own base in a separate checkout:

```sh
base=b5edce9 patch=v7-training.patch
git worktree add --detach ../old-pipeline "$base"
git -C ../old-pipeline apply "$PWD/training/nnue/past_pipelines/$patch"
```

Each v7 patch applies to its own base only. For v7, start with
`training/nnue/V7_FULL.md` in the patched checkout.

**Version 2 inputs.** v7 networks use a larger input format than v6. The engine
in `main` reads version 1 only. Both v7 patches contain the version 2 loader, and
the [search lab](../../../benchmarks/search_review_20261224/lab/README.md#building-from-source)
has a smaller patch with just that part.
