# btc-ckb-kit

English | [简体中文](README.zh-CN.md)

Let a CKB contract verify a Bitcoin transaction, and the commitment that transaction makes to a cell.

The contract takes the raw bytes of a Bitcoin transaction and an SPV proof. It computes the txid itself, checks that Bitcoin has buried the transaction deep enough, and then reads the inputs and outputs to make its own decision. Nobody has to vouch that "this transaction happened".

This rests on two things an integrator should know. The contract accepts proofs only from the SPV instance that the application cell was bound to when it was created; the instance cannot be swapped at verification time. And the design assumes the operator of that instance keeps it updated, with the real Bitcoin chain. Until the instance is under a lock that lets anyone update it, whatever its client cells record as buried deep enough is what the contract treats as confirmed.

![Diagram: a Bitcoin transaction with an OP_RETURN commitment and its SPV proof are checked by a CKB contract against the SPV client cell and the committed cell.](docs/images/overview.svg)

> **Testnet PoC in development.** The transaction reader computes txids and reads input outpoints, output values and scripts.

## What it does

1. **Verify a Bitcoin transaction.** The submitter provides the transaction bytes with the witness stripped, plus a proof. The contract computes the txid and uses an on-chain SPV client to confirm the block height, the position in the block, and how many blocks sit on top.
2. **Check which cell a Bitcoin transaction commits to.** The Bitcoin transaction carries an `OP_RETURN` output that holds a 4-byte marker and a 32-byte commitment hash. The hash covers a fixed domain tag, a purpose tag, the cell's outpoint and the hash of the CKB block that created the cell; some purposes add a short payload. The contract recomputes the hash from the reference to the committed cell, which is that cell's outpoint and the hash of its creation block. It obtains both itself, either from the input being spent or from a reference recorded on chain when that cell was replaced, and never takes a block hash from the submitter. A block hash cannot be known before the block exists, so a matching commitment shows the cell was already on chain when the Bitcoin transaction was built. Matching is offered as two separate checks, and the application contract chooses: find the output that equals the expected commitment, and require that exactly one output in the transaction carries the marker. Payments use both. The race uses only the first, so other marked outputs may sit in the same transaction.
3. **Check CKB transaction outputs by position.** Who gets paid, how much, and the maximum fee that may be deducted are all checked with the same small set of functions.

## Who needs it

Any application where a CKB contract acts on something that happened on Bitcoin. Two for now:

- [`btc-mining-pool-race`](https://github.com/EthanYuan/btc-mining-pool-race): bet on which mining pool mines a given Bitcoin block. The contract settles from the coinbase transaction.
- [`btc-ckb-pay`](https://github.com/EthanYuan/btc-ckb-pay) (not started): the buyer pays native BTC on Bitcoin, and the contract hands over an asset on CKB against the payment proof.

The kit carries no business logic. It does not know what a round or an order is.

## Design

The shared design is in [docs/design.zh-CN.md](docs/design.zh-CN.md): networks and SPV instances, how a Bitcoin transaction is verified with SPV, the commitment format and the implementation conventions. It is in Chinese for now; an English version will follow once the rules settle.

## Progress

| Milestone | Status |
| --- | --- |
| Parse a Bitcoin transaction, compute the txid, recognise output types | Complete for input outpoints, output amounts and scripts, native P2WPKH, OP_RETURN and coinbase. |
| Build and match commitments | All three PoC purposes use the fixed v0 domain, with exact matching and marker counting. |
| Verify an SPV proof inside a contract | The CKB-VM test contract verifies both mined transactions, their positions and minimum depth against a pinned client. |
| Check inside a contract which cell a commitment points to | CKB-VM verifies the mined commitment against the consumed input and its creation header. |
| Basic functions for checking outputs | Input ownership, lock authorization, positional payouts, bounded amounts and timestamp since are checked. |
| Fetch Bitcoin proofs off-chain | Fetch and verify proof groups against the registered instance. |
| Build and locate Bitcoin commitment transactions | Build wallet PSBTs and find all matching transactions in a Bitcoin Core block range. |

## Run the checks

The Linux build uses Clang, Python 3 and Make. From the repository root, prepare stable Rust and the locked dependencies once, then run the offline checks.

```sh
rustup toolchain install stable --profile minimal --component rustfmt,clippy --target riscv64imac-unknown-none-elf
cargo +stable fetch --locked
RUSTUP_TOOLCHAIN=stable make check
```

`make check` checks formatting, lints native and RISC-V code, builds the test contract and runs the fixtures in ckb-testtool's CKB-VM. The pinned SPV verifier uses rust-bitcoin 0.31 in `no_std` mode. The lockfile retains its upstream `core2 0.3.3` dependency, whose maintainer yanked all versions. Keep this lock entry when resolving a downstream contract. [RustSec maintenance advisory](https://rustsec.org/advisories/RUSTSEC-2026-0105.html)

`btc_tx::StrippedTransaction::parse(bytes)?.txid()` returns the 32 digest bytes in Bitcoin wire order. Reverse the bytes for explorer display. The fixtures cover the genesis coinbase, a three-input legacy transaction, and a SegWit spend in both stripped and witness serialization. The latter two are at zero-based positions 10 and 12 in block 481824. [Genesis block](https://blockstream.info/block/000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f) · [Block 481824](https://blockstream.info/block/0000000000000000001c8018d9cb3b742ef25114f27563e3fc4a1902167f9893)

Use `input_outpoints()` and `outputs()` to iterate in wire order. Each output exposes `value_sats` and the original `script_pubkey`. `p2wpkh_key_hash()` extracts a native v0 20-byte key hash, `is_op_return()` checks the leading opcode, and `is_coinbase()` checks for exactly one null input outpoint. The native P2WPKH fixture comes from transaction 21 (zero-based) in block 650000. [Fixture transaction](https://blockstream.info/tx/55cb1060faf3ed84b597a603e12b6d1e1cd70abee533986a29a5066840c7eb8d)

The three PoC purposes use the fixed ASCII domain `ckb-btc/commit/v0`. Call `digest(&cell, purpose)` with the CKB outpoint and creation block hash, then `output_script` to build the 38-byte script. Use `has_matching_output` to match the entire script. Payments also require `has_exactly_one_marked_output`, which counts any script with the six-byte prefix, even one with the wrong length. [Protocol test vectors](vectors/cell-commitment-v0.json)

Before sending the Bitcoin seal commitment or payment, the PoC clients wait for 24 CKB confirmations on the sealed cell or order. A reorganization can change the creation block hash and invalidate the commitment after the seller has received BTC.

The [commitment vectors](vectors/cell-commitments.json) use output 1 of the CKB genesis cellbase, its creation block and its lock hash. The three expected digests were calculated independently with Python's personalized BLAKE2b. [CKB source transaction](https://explorer.nervos.org/transaction/0xe2fb199810d49a4d8beec56718ba2593b665db9d52299a0f9e6e75416d73ff5c)

`btc-ckb-testkit` builds an SPV client from four archived Bitcoin mainnet headers (100800–100803). `mainnet_100801(0)` and `mainnet_100801(1)` produce the transaction and its proofs for the coinbase and the ordinary spend in the same block. Both have two blocks above them. The native tests verify the client update and the transaction proofs offline. [Block 100801](https://blockstream.info/block/000000000001cc8b34e984092a1eb4b51fe0b9b991b7283f6c859467a662230d)

`btc_ckb_spv::Client::load(dep_index, &type_hash)` reads the selected cell dep and compares its type hash to the instance pinned by the consuming application. `client.verify(stripped_tx, proof, minimum_depth)` checks the computed txid and returns the transaction, mined height, index and actual depth. Use the same loaded client for transactions that must share a chain. The test contract in `tests/contracts/spv-check/` exercises this path in CKB-VM.

Enable the `ckb-vm` feature of `btc-ckb-commit` to call `CellReference::from_input(index)`. It reads the absolute input's outpoint and hashes that input's full creation header, including its nonce. Include the creation block in `header_deps`.

The commitment integration test consumes a ckb-testtool cell and verifies a Bitcoin transaction mined by Bitcoin Core 29.0 on an isolated regtest chain. Transaction `68b1896610093fde7ec9bcc3b22fbde04598163945c6b6624cc30c052be979cf` spends a mature coinbase, uses the v0 domain to commit to output 1 of the test cell-creation transaction and has one block above it. The test executes the SPV proof and the exact commitment check together in CKB-VM. The independent mainnet fixture above covers public-chain inclusion. [Archived regtest block](vectors/spv-regtest/2017.block.hex)

`btc-ckb-cell-rules` checks that typed inputs belong to the application, finds an authorizing input lock, and verifies a payout at the designated output index. A plain payout has no type and empty data. A preserved payout compares the input and output at the same index, including their type and every data byte. Both enforce the requested recipient and minimum capacity. The crate also provides checked sums, fee deduction, proportional shares with a 128-bit intermediate, and strict absolute or relative timestamp-since decoding.

### Fetching proofs off-chain

The native `btc-ckb-offchain` crate accepts a trusted CKB node and an SPV service through `HttpRpc`. Create a `spv::ProofClient` with the registered type script and the type hash pinned by the application. Construct each `ProofRequest` from stripped transaction bytes, block height, block index and minimum depth. `fetch` aligns the requested depths, retries a rotated Client, and returns proofs in request order plus the exact live outpoint for the CKB cell dep.

Near a transaction size limit, `alternatives` enumerates eligible clients using the CKB indexer. Supply a callback that can fetch or generate proofs for a specific outpoint. The verified groups are sorted by total proof bytes; candidates without available proofs are returned separately. The public service accepts a minimum depth and selects the client itself. [SPV service RPC](https://github.com/RGBPlusPlus/ckb-bitcoin-spv-service/blob/4ef4e5ce8a35cbae406e824727d2a23c15a08db2/README.md#L63-L94)

### Building and finding a commitment transaction

Pass the selected previous transactions, output indices, payment/change outputs and exact fee to `commitment::build_psbt`. It appends the zero-value commitment after the supplied outputs and preserves their indices. The PSBT includes the previous transactions for the wallet to inspect and sign. Before broadcasting, the application waits for the required CKB confirmations and rechecks the creation block.

Use `commitment::find_commitments` with a Bitcoin Core RPC endpoint and an inclusive height range. Each result contains the block hash, height, transaction index, txid, matching output indices and witness-stripped bytes for a proof request. Payments require a single marked output. The application checks the seller script and amount. Retry the range if the chain changes during the scan.

## Planned layout

Transaction parsing is in `crates/btc-tx/`, commitments in `crates/commit/`, and shared fixtures in `vectors/`.

```txt
crates/     Rust crates: transaction parsing, SPV checks, commitments, output checks, test fixtures,
            plus off-chain proof fetching and Bitcoin transaction building
vectors/    Test vectors: real Bitcoin transactions, txids and commitments
```

## Dependencies

- [ckb-bitcoin-spv](https://github.com/RGBPlusPlus/ckb-bitcoin-spv): the SPV verifier, at `3f7a0dd` or later. Earlier versions accept proofs built on forged block headers.
- An SPV instance deployed on CKB, and its proof service.

## License

[MIT](LICENSE)
