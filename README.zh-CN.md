# btc-ckb-kit

[English](README.md) | 简体中文

让 CKB 合约核实一笔 Bitcoin 交易，以及这笔交易对某个 Cell 的承诺。

合约拿到一笔 Bitcoin 交易的原始字节和 SPV 证明，自己算出 txid，确认它已经被 Bitcoin 收录到足够深，再读它的输入和输出做业务判断。不需要任何人签名担保「这笔交易发生过」。

接入方要知道它依赖两个前提。合约只接受业务 Cell 创建时绑定的那个 SPV 实例给出的证明，验证时不能换实例。设计假设这个实例的运营者持续并如实更新它。实例改为任何人都能更新的公共锁之前，实例的 Client Cell 所记的链上达到深度的交易，合约都当作已确认。

![示意图：一笔带 OP_RETURN 承诺的 Bitcoin 交易和它的 SPV 证明，由 CKB 合约对照 SPV Client Cell 和被承诺的 Cell 核对。](docs/images/overview.zh-CN.svg)

> **测试网 PoC 开发中。** 已可计算 txid，读取输入 outpoint、输出金额和脚本。

## 它做三件事

1. **核实一笔 Bitcoin 交易。** 提交者给出去掉 witness 的交易字节和证明。合约算出 txid，用链上的 SPV Client 确认它在哪个高度、是块内第几笔、上面还有多少个区块。
2. **核对 Bitcoin 交易承诺了哪个 Cell。** Bitcoin 交易带一个 `OP_RETURN` 输出，里面是 4 字节的标记和一个 32 字节的承诺哈希。这个哈希由固定的域标签、用途标记、Cell 的 outpoint 和生成它的 CKB 区块哈希算出，部分用途另带一小段附加数据。合约按被承诺的那枚 Cell 的引用复算这个哈希，也就是它的 outpoint 和生成它的区块哈希。两者都由合约自己取得：取自正在消费的输入，或者取自这枚 Cell 被替换时记在链上的引用。合约不采用提交者自报的区块哈希。区块哈希在出块前无法预知，所以承诺对得上，就说明这枚 Cell 在那笔 Bitcoin 交易构造之前已经上链。匹配分成两项检查，由业务合约选用：在输出里找到与期望承诺相等的那一个；核对带标记的输出在整笔交易里恰好一个。付款两项都用。赛马只用第一项，同一笔交易里另有带标记的输出也可以。
3. **按位置核对 CKB 交易的输出。** 钱付给谁、付多少、手续费最多扣多少，用同一组基础函数检查。

## 谁会用到

凡是「CKB 合约要根据 Bitcoin 上发生的事来动作」的应用。眼下有两个：

- [`btc-mining-pool-race`](https://github.com/EthanYuan/btc-mining-pool-race)：猜某个 Bitcoin 区块由哪个矿池挖出，合约凭 coinbase 交易判定结果。
- [`btc-ckb-pay`](https://github.com/EthanYuan/btc-ckb-pay)（还没开工）：买家在 Bitcoin 上付原生 BTC，合约凭付款证明把 CKB 上的资产交给买家。

工具箱不带业务。它不知道什么是一局比赛，什么是一张订单。

## 设计稿

共用设计见 [docs/design.zh-CN.md](docs/design.zh-CN.md)：网络与 SPV 实例、怎样用 SPV 核实一笔 Bitcoin 交易、承诺格式和实现约定。目前只有中文稿，英文版等规则稳定以后再出。

## 进度

| 里程碑 | 状态 |
| --- | --- |
| 解析 Bitcoin 交易，算 txid，认出输出类型 | 已完成输入 outpoint、输出金额与脚本读取，以及原生 P2WPKH、OP_RETURN 和 coinbase 识别 |
| 承诺的生成与匹配 | 三种 PoC 用途均使用固定 v0 域，支持精确匹配和标记计数 |
| 在合约里验证 SPV 证明 | CKB-VM 测试合约已按固定实例核实真实区块的两笔交易、块内位置及最低深度 |
| 在合约里核对承诺指向的 Cell | CKB-VM 已将已确认的承诺交易与所消费输入的 outpoint 和生成区块头连在一起核验 |
| 输出核对的基础函数 | 已覆盖输入边界、lock 授权、定点付款、有界金额和时间戳型 since |
| 链下取 Bitcoin 证明 | 已支持按登记实例取得并验证共用同一枚 Client 的证明。 |
| 构造和查找 Bitcoin 承诺交易 | 已支持为钱包构造 PSBT，并在 Bitcoin Core 的区块范围内找出全部匹配交易。 |

## 运行检查

Linux 构建使用 Clang、Python 3 和 Make。在仓库根目录准备一次 stable Rust 和锁定版本的依赖，之后可以离线运行检查。

```sh
rustup toolchain install stable --profile minimal --component rustfmt,clippy --target riscv64imac-unknown-none-elf
cargo +stable fetch --locked
RUSTUP_TOOLCHAIN=stable make check
```

`make check` 检查格式、对原生与 RISC-V 代码运行 Clippy、构建测试合约，并在 ckb-testtool 的 CKB-VM 中运行样本。固定版本的 SPV 验证库通过 rust-bitcoin 0.31 的 `no_std` 模式依赖 `core2 0.3.3`。维护者已撤回全部版本，锁文件沿用上游锁定的条目，下游合约解析依赖时也需保留它。[RustSec 维护状态](https://rustsec.org/advisories/RUSTSEC-2026-0105.html)

`btc_tx::StrippedTransaction::parse(bytes)?.txid()` 返回 Bitcoin 线格式顺序的 32 字节摘要。将字节倒序即可得到区块浏览器显示的 txid。样本包括创世块的 coinbase、一笔含三个输入的传统交易，以及同一笔 SegWit 交易去掉和保留 witness 的两种编码。后两笔位于区块 481824 的第 10 和第 12 号位置，从 0 开始计数。[创世区块](https://blockstream.info/block/000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f) · [区块 481824](https://blockstream.info/block/0000000000000000001c8018d9cb3b742ef25114f27563e3fc4a1902167f9893)

用 `input_outpoints()` 和 `outputs()` 按交易内的顺序读取。每个输出提供聪数 `value_sats` 和原始 `script_pubkey`。`p2wpkh_key_hash()` 提取原生 v0 的 20 字节公钥哈希，`is_op_return()` 核对首个操作码，`is_coinbase()` 核对交易是否恰有一个输入且前序 outpoint 为空。原生 P2WPKH 样本取自区块 650000 中序号为 21 的交易，从 0 计数。[样本交易](https://blockstream.info/tx/55cb1060faf3ed84b597a603e12b6d1e1cd70abee533986a29a5066840c7eb8d)

三种 PoC 用途统一使用 ASCII 域 `ckb-btc/commit/v0`。用 Cell 的 outpoint、生成区块哈希和用途调用 `digest(&cell, purpose)`，再用 `output_script` 生成 38 字节脚本。`has_matching_output` 匹配完整脚本。付款还须调用 `has_exactly_one_marked_output`，带有六字节前缀但长度错误的脚本也计入数量。[协议测试向量](vectors/cell-commitment-v0.json)

发送 Bitcoin 封盘承诺或付款前，PoC 客户端等待封盘 Cell 或订单 Cell 达到 24 个 CKB 确认。若 CKB 重组改变生成区块哈希，承诺会失配，卖家已收到的 BTC 仍归卖家。

[承诺测试向量](vectors/cell-commitments.json) 使用 CKB 创世 cellbase 的第 1 号输出、生成区块和该输出的 lock hash。三组期望摘要用 Python 的个性化 BLAKE2b 独立算出。[CKB 来源交易](https://explorer.nervos.org/transaction/0xe2fb199810d49a4d8beec56718ba2593b665db9d52299a0f9e6e75416d73ff5c)

`btc-ckb-testkit` 以 Bitcoin 主网高度 100800 至 100803 的四个历史区块头构造 SPV Client。`mainnet_100801(0)` 和 `mainnet_100801(1)` 分别生成同一区块内 coinbase 和普通交易的原始交易及证明，两者上方都有两个区块。原生测试离线核验 Client 更新和交易证明。[区块 100801](https://blockstream.info/block/000000000001cc8b34e984092a1eb4b51fe0b9b991b7283f6c859467a662230d)

`btc_ckb_spv::Client::load(dep_index, &type_hash)` 读取指定的 cell dep，核对它的 type hash 与应用创建时绑定的实例一致。`client.verify(stripped_tx, proof, minimum_depth)` 用原交易算出的 txid 验证证明，返回交易、高度、块内序号和实际深度。需要同链的多笔交易共用这枚 Client。`tests/contracts/spv-check/` 中的测试合约在 CKB-VM 里执行这条路径。

启用 `btc-ckb-commit` 的 `ckb-vm` 特性即可调用 `CellReference::from_input(index)`。它按交易中的输入序号读取 outpoint，复算该输入生成区块的完整区块头哈希，包含 nonce。交易的 `header_deps` 须列入该生成区块。

承诺集成测试在 ckb-testtool 中消费测试 Cell。Bitcoin Core 29.0 在隔离的 regtest 链上挖出交易 `68b1896610093fde7ec9bcc3b22fbde04598163945c6b6624cc30c052be979cf`，它花费已成熟的 coinbase，按 v0 域承诺测试创建交易的第 1 号输出，所在区块上方还有一个区块。同一次 CKB-VM 执行同时核验 SPV 证明和承诺脚本。前述主网区块样例单独覆盖公开链的交易收录证明。[regtest 区块样本](vectors/spv-regtest/2017.block.hex)

`btc-ckb-cell-rules` 核对带 type 的输入归属于应用、交易中存在授权用的输入 lock，并检查指定序号的付款输出。普通付款要求没有 type 且 data 为空；保留资产的付款要求同序号输入输出的 type 相同、data 逐字节相同。两者都核对收款 lock 和最低容量。金额函数提供检查溢出的求和、按两种上限中较小者扣费，以及用 128 位中间值计算向下取整的份额。时间函数核对绝对或相对时间戳型 since。

### 链下取证

原生 crate `btc-ckb-offchain` 通过 `HttpRpc` 连接可信的 CKB 节点和 SPV 服务。用登记的 type script 和应用固定的 type hash 创建 `spv::ProofClient`。每份 `ProofRequest` 传入去 witness 的交易、区块高度、块内序号和最低深度。`fetch` 将请求对齐到同一目标高度，遇到 Client 轮换时重新取证，按请求顺序返回已验证的证明以及应放入 cell dep 的存活 outpoint。

交易体积接近上限时，`alternatives` 通过 CKB 索引器枚举符合高度条件的 Client。调用者提供能为指定 outpoint 取证或生成证明的回调。返回值将验证通过的组按证明总字节数排序，并单独列出未取得证明的候选。公开服务按最低深度选择 Client。[SPV 取证接口](https://github.com/RGBPlusPlus/ckb-bitcoin-spv-service/blob/4ef4e5ce8a35cbae406e824727d2a23c15a08db2/README.md#L63-L94)

### 构造和查找承诺交易

向 `commitment::build_psbt` 传入选好的前序交易、要花费的输出序号、收款与找零输出及确切手续费。函数在末尾追加零金额的承诺输出，保留原有输出的序号。PSBT 带有前序交易，可交给钱包核对和签名。广播前，应用等到约定的 CKB 确认数，再核对 Cell 的生成区块。

向 `commitment::find_commitments` 传入 Bitcoin Core RPC 和含首尾的高度范围。每个结果包含区块哈希、高度、交易在块中的序号、txid、匹配的输出序号和可用来取证的去 witness 交易字节。付款须只有一个带标记的输出，卖家收款脚本和金额由应用核对。扫描时遇到链重组，可重试整段区块。

## 计划中的目录

交易解析器在 `crates/btc-tx/`，承诺模块在 `crates/commit/`，共用样本在 `vectors/`。

```txt
crates/     Rust crate：交易解析、SPV 核对、承诺、输出核对、测试夹具，以及链下的取证和 Bitcoin 交易构造
vectors/    测试样本：真实的 Bitcoin 交易、txid 和承诺
```

## 依赖

- [ckb-bitcoin-spv](https://github.com/RGBPlusPlus/ckb-bitcoin-spv)：SPV 验证库，版本不低于 `3f7a0dd`。更早的版本会放过建立在伪造区块头上的证明。
- CKB 上已部署的 SPV 实例，和它的取证服务。

## 许可证

[MIT](LICENSE)
