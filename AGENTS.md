# Working conventions for agents

This repository is the shared kit: it lets a CKB contract verify a Bitcoin transaction and its commitment to a cell. Read [README.md](README.md) for the purpose. The slice plan lives in `PLAN.md`, a local file that is not committed. If it is missing, ask the owner which slice comes next. Slice IDs from the plan stay out of commits, code and documents: readers of the repository cannot look them up.

## Boundaries

- **No business logic.** There is no "round" or "order" here. Code belongs in the kit when it verifies Bitcoin facts on CKB in a way another application could reuse, even if only one of our two lines uses it today. The BIP143 signature hash and reading the creation time of the SPV Info cell are examples: only the payment line needs them now, and both are on the kit's completion list.
- **No dependency on downstream.** `btc-mining-pool-race` and `btc-ckb-pay` depend on the kit. The kit never references them.
- **On-chain code is no_std.** Test fixtures never end up in contract binaries.

## How to work

1. **One slice at a time.** Write the tests first, name them after the rule or case IDs in the design docs, then write the implementation.
2. **Done means `make check` is green.** It uses fixtures only and never touches the network.
3. **A slice lands on main as one commit.** Work on a short-lived branch. The commit message says what is now possible and which rule IDs are covered. Refactors, toolchain changes and doc fixes get their own commits, never mixed with a feature.
4. **Update progress in the same commit.** Update the progress table in both READMEs, and tick the slice in your local `PLAN.md`.
5. **Negative tests must prove they can fail.** Every rule that guards verification or funds has at least one negative test. Before committing, remove the rule temporarily, confirm the test turns red, then restore it.
6. **Stop and report when the implementation disagrees with the design docs.** Do not change a rule on your own. The design doc is fixed first, the code second.
7. **No empty directories or modules up front.** A directory appears with the first code that needs it.

## Languages

- English comes first. Code, comments, commit messages and this file are English only.
- Reader-facing documents exist in English and Chinese: `NAME.md` is English, `NAME.zh-CN.md` is the Chinese translation. Today that means the README; later also anything under `docs/`.
- Change both versions in the same commit. If they disagree, the English one wins.
- The design doc is the exception for now: `docs/design.zh-CN.md` exists in Chinese only, and it is the authority until an English version is added.

## Commits and pushes

- Never push or add a remote without an explicit instruction.
- By default, commit as the machine account `Chengxing-Alter-Ego` and open pull requests from its fork. Use the repository owner's identity only when the owner says so in that very request.
- Name the identity explicitly in every git and gh command. Do not rely on the globally active account. Check the author of the last commit before pushing.
- Approving and merging are done by a human, never by an agent.

## Toolchain

Use `rustup toolchain install` from the repository root to install the compiler, components and RISC-V target pinned in `rust-toolchain.toml`. Run `cargo fetch --locked` once, then `make check` from the repository root for formatting, linting, offline fixture tests and a release build of `btc-tx` for RISC-V.

- Contracts build with the pinned stable Rust release for `riscv64imac-unknown-none-elf`. CKB-VM has no atomic instructions, so compile with `-C passes=lower-atomic`; otherwise the contract fails at runtime with an invalid instruction. Do not use the older approach of switching off the `a` extension.
- The SPV verifier depends on rust-bitcoin, which contains C code. Building it for RISC-V needs clang and the headers from `ckb-c-stdlib`.
- Contract tests use ckb-testtool. Bitcoin-side fixtures come from real blocks.
- Use the SPV verifier from `RGBPlusPlus/ckb-bitcoin-spv`, at `3f7a0dd` or later. The repository of the same name under `utxostack` is an old version; do not use it.

## Design docs

Rules come from [docs/design.zh-CN.md](docs/design.zh-CN.md), written in Chinese. It is an excerpt of 《PoC 工作分解与共用设计》 (work breakdown and shared design) and keeps the original section numbers: section 3, networks and SPV instances; section 4, verifying a Bitcoin transaction with SPV; section 5, the commitment format; section 8, implementation conventions.

Not in this repository: the other sections of that document, and 《PoC 交付物与仓库拆分》 (deliverables and repository split) with the module table for the kit. Their location on the owner's machine is in `AGENTS.local.md`, which is not committed. If you cannot read them, ask the owner.
