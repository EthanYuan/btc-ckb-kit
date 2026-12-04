# btc-ckb-kit 共用设计

> 候选设计，尚未实现。本文是这个仓库的规范，节选自专题《PoC 工作分解与共用设计》，保留原来的节号：第 3 节网络与环境，第 4 节用 SPV 核实一笔 Bitcoin 交易，第 5 节让 Bitcoin 交易承诺一个 CKB Cell，第 8 节实现约定。两个下游仓库的详细设计按这些节号引用本文。
> 目前只有中文稿，英文版等规则稳定以后再出。
> 依据设计稿 v0.23（2026-12-01）整理，个别句子与原稿不同。
> 原专题的第 1、2、6、7、9 节（工作分解、对 SPV 的需求、探针清单、留待评审的设计选择）没有随仓库公开，文中引用它们和探针编号的地方保留原文。A 线指矿池赛马，B 线指原生 BTC 付款。

## 3. 网络与环境

**筹码和作品都在 CKB 测试网，Bitcoin 一侧优先用 Testnet4。** SPV 对 Testnet4 的支持已经做出来，在三个仓库的合并请求里。Testnet4 的实例和取证端点登记进部署信息以后，买 Spore 的三条路线和赛马都移到 Testnet4 上联调和演示。在这之前用 Testnet3 的现行实例，设计和编码不等它。换网络不改两条线的合约规则，换的是部署信息里的实例标识、Bitcoin 数据源和按区块数取的期限。赛马按收款地址判定，测试网的出块地址本身就能作选项，不需要真实矿池的标签。真实矿池只在 Bitcoin 主网，属于主网部署的范围。[验证库的合并请求](https://github.com/RGBPlusPlus/ckb-bitcoin-spv/pull/1) · [合约的合并请求](https://github.com/RGBPlusPlus/ckb-bitcoin-spv-contracts/pull/1) · [取证服务的合并请求](https://github.com/RGBPlusPlus/ckb-bitcoin-spv-service/pull/1)

| Bitcoin 网络 | 赛马的选项从哪里来 | SPV 实例 | BTC 一侧的花费 | 用途 |
| --- | --- | --- | --- | --- |
| Testnet4 | 最近区块里收到出块奖励的地址 | 支持在合并请求里。2026-11-29 在 CKB 测试网上还没有见到带 Testnet4 标志的实例，也没有公开的取证端点，标识待登记 | 测试币 | 实例就绪后，两条线的链上联调与演示优先用它 |
| Testnet3 | 最近区块里收到出块奖励的地址 | CKB 测试网上 RGB++ 配置和公开取证服务共同指向的实例，32 枚 Client。2026-11-23 换过一次，被换下的实例仍在更新，公开服务不再为它取证 | 测试币 | Testnet4 的实例就绪前，两条线的链上联调与演示 |
| 主网历史区块（测试夹具） | 同上，取自真实矿池的区块 | 在合约测试里构造 Client 数据 | 无 | 合约单测、矿池判定规则回放 |
| 主网 | 真实矿池的收款地址 | CKB 主网上 RGB++ 配置指向的实例，2026-11-25 换过一次。测试网不另外维护跟踪主网的实例 | 真实的聪 | 主网部署时 |
| Signet | — | 有实例且在更新 | 测试币 | 本轮不使用 |

**测试网用测试网的 SPV，主网用主网的。** 实例的容量和更新手续费是必要的预算。合约测试用主网历史区块做夹具，链上联调和演示用测试网：优先 Testnet4，它的实例就绪前用 Testnet3。

**两网现行实例（2026-11-27 核对）。** 标识取自 RGB++ Lock 和 BTC Time Lock 两份链上配置，与取证服务实际返回的 Client 一致。Testnet4 的实例登记以后补进本表。

| Bitcoin 网络 | 现行实例的 type script hash | 覆盖起始高度 | Client 数 | 配置改指它的时间 |
| --- | --- | --- | --- | --- |
| Testnet3 | `0xba9d95de114a38f42097b7a3a06eff2d6d661a77835a1d13d25bb87a3d78c5ae` | 5,370,624 | 32 | 2026-11-23 |
| 主网 | `0xc9240c4c600ab3687e91d0b2dda9549fd8a6530ed3666418a6406435828d55e2` | 975,744 | 32 | 2026-11-25 |

**实例会被换掉，被换下的实例看上去一切正常。** 两网此前使用的实例到 11 月 27 日仍在更新，高度和区块哈希与现行实例相同，取证服务却只返回现行实例的 Client。业务 Cell 的 `spv_type_hash` 由各仓库的部署信息给出，不写死在代码里；建单、建局和付款前向取证服务取一份证明，核对返回的 Client 属于登记的实例。覆盖起始高度之前的 Bitcoin 交易，现行实例证明不了。

**两条测试网与主网有三点不同。** 出块几乎没有成本：按 20 分钟规则出的最低难度区块，在 Testnet3 约占三分之二（2026-11-21，最近 360 个区块），在 Testnet4 占 86%（2026-11-29，最近 1,000 个区块）。赛马的结果因此可以被操纵，深度 c 在测试网上不代表安全。出块节奏不均匀：Testnet3 在 11 月下旬每小时 5 至 15 个区块；Testnet4 每小时约 7 个，一个实际难度的区块后面跟着一串最低难度区块。用区块数表示的期限要按建单、建局当时所用网络的节奏取值。区块头时间戳普遍超前约两小时，设计中的时间条件一律用 CKB 时间或 Bitcoin 高度，合约不读 Bitcoin 区块时间戳。例外有两处。一处是哈希锁的 BTC 退款，它用 Bitcoin 自己的时间型锁定，由 Bitcoin 共识比较，时间戳最多超前两小时。另一处是赛马提前性的只读做法，它读目标区块头的时间戳，并把这两小时的超前上限算进门槛，见第 9 节第 13 项。两条测试网上都有一半以上的区块只含 coinbase、不打包其他交易。Testnet3 最近 360 个区块的 coinbase 收款地址只有 4 个，Testnet4 最近 200 个区块有 13 个。钱包能否在测试网上签带 `OP_RETURN` 输出的交易，列为探针 付-1。

**Testnet3 特有的问题列为限制，不处理。** Testnet3 的难度调整以上一周期最后一个区块的难度为基数，这个区块是最低难度区块时，下一周期的难度被压到最低，整个周期都可以密集出块，这是 Testnet3 区块风暴的已知成因。2026-11-29 上午半小时出了约 90 个区块。这时按 Bitcoin 高度计的期限很快走完；SPV 跟着逐块更新，一枚 Client 活不满一小时；SPV 也落后链尖上千个区块。Testnet3 的 SPV 实例另有不做校验的整组重置，重组不比较累计工作量。Testnet4 按 BIP-94 改用上一周期首块的难度作基数，堵住了难度被压到最低这条路；按合并请求里的版本，它的 SPV 实例没有整组重置，重组要求累计工作量严格更大。设计不为这些情形加规则、检查或用例。在 Testnet3 上联调时碰到，等它过去再试，或者移到 Testnet4。[BIP-94](https://github.com/bitcoin/bips/blob/master/bip-0094.mediawiki)

**换到 Testnet4，按区块数取的期限和 Client 的存活时间仍然没有保证。** BIP-94 没有规定现实时间里最多出多少块。实际难度的区块只受算力限制：有人带着远高于当前难度的算力进来，下一次难度调整之前可以密集出块，每个实际难度的区块后面还能跟上几个最低难度区块。2026-11-29 的样本里实际难度的区块约每小时 1 个，没有见到这种情形。SPV 的运营者也可能停更或追得慢，实例落后链尖在哪条网络上都会有。所以期限仍按建单、建局当时的节奏留余量，直付订单的取回按 Client 实际的链上年龄判断，SPV 停更的规则照常适用，不另加规则。主网的难度跟着全网算力调整，出块速度稳定。

## 4. 用 SPV 核实一笔 Bitcoin 交易

### 4.1 验证库实际提供什么

SPV 实例由一枚 Info Cell 和 n 枚 Client Cell 组成，同一实例的 Cell 共用一个 type script，args 为 type id、Client 数量和标志位。每枚 Client 保存自己的序号、tip 区块哈希、区块头 MMR 根和难度调整信息。更新时写入数据最旧的那枚 Client，n 枚 Client 轮流被消费和重建。每次更新同时消费并重新生成 Info Cell，至少追加一个通过工作量校验的区块头。type script 不要求任何签名，谁能更新由这些 Cell 上的 lock 决定。重组同样会换掉 Info Cell，主网上要求新分叉的累计工作量严格更大，一次最多改写 Client 数减一枚。Testnet3 上重组不比较工作量，另有不做校验的整组重置。两网现行实例用的是同一份 type script，对应上游 `dd3c613` 的构建，已经没有销毁分支；它按 Type ID 引用，代码 Cell 的持有者可以换成别的版本。[现行版本的操作分支](https://github.com/RGBPlusPlus/ckb-bitcoin-spv-contracts/blob/dd3c613a416b5c97b925ffa16f77e575722880f8/contracts/ckb-bitcoin-spv-type-lock/src/entry.rs#L61-L93) · [重组规则](https://github.com/RGBPlusPlus/ckb-bitcoin-spv-contracts/blob/dd3c613a416b5c97b925ffa16f77e575722880f8/contracts/ckb-bitcoin-spv-type-lock/src/operations/reorg.rs#L56-L99) · [构建校验值](https://github.com/RGBPlusPlus/ckb-bitcoin-spv-contracts/blob/dd3c613a416b5c97b925ffa16f77e575722880f8/checksums.txt) · [SPV type script 说明](https://github.com/RGBPlusPlus/ckb-bitcoin-spv-contracts/blob/master/contracts/ckb-bitcoin-spv-type-lock/README.md) · [数据结构定义](https://github.com/RGBPlusPlus/ckb-bitcoin-spv/blob/master/verifier/schemas/types.mol)

应用合约把一枚 Client Cell 放进 cell\_deps，读出它的数据，调用验证库：

```txt
SpvClient::verify_transaction(txid, tx_proof, confirmations) -> Header
SpvClient::verify_transaction_data(tx_bytes, tx_proof, confirmations) -> (Header, Transaction)

tx_proof = { tx_index, height, transaction_proof（Merkle block）, header_proof（MMR 证明） }
```

验证库依次核对四件事：`height` 落在该 Client 覆盖的高度范围内；`max_height − height ≥ confirmations`；`txid` 位于 Merkle block 中的第 `tx_index` 个位置；该区块头按 `height` 位于 Client 的 MMR 根之下。通过后返回这个区块头。**高度和块内序号都经过验证，应用可以直接用它们做业务判断。**[验证库实现](https://github.com/RGBPlusPlus/ckb-bitcoin-spv/blob/master/verifier/src/types/extension/packed.rs)

**验证库必须用 `3f7a0dd` 或更新的版本。** 更早的 `verify_transaction` 没有采用区块头 MMR 证明的检查结果，建立在伪造区块头上的交易证明也会通过。维护中的仓库在 `RGBPlusPlus` 组织下，`utxostack` 下的同名仓库停在旧版本，不能作为依赖。[SPV type script 说明中的版本要求](https://github.com/RGBPlusPlus/ckb-bitcoin-spv-contracts/blob/master/contracts/ckb-bitcoin-spv-type-lock/README.md) · [修复的合并请求](https://github.com/RGBPlusPlus/ckb-bitcoin-spv/pull/2)

链下的证明来自 SPV 服务的 `getTxProof(txid, tx_index, confirmations)`，返回证明字节和所对应的 Client Cell outpoint。现行源码会拿调用者给出的 `tx_index` 与交易在区块里的实际位置核对，对不上时返回 `Invalid params`，这项核对在 2026-11-24 合入。此前的版本不检查：11 月 20 日的探针在 Testnet3 公开端点上传错序号，服务照样返回了证明。公开端点现在部署的是哪个版本没有核实。合约不依赖服务的这项核对，块内位置照旧由链上验证把关。[SPV 服务说明](https://github.com/RGBPlusPlus/ckb-bitcoin-spv-service) · [核对 tx_index 的合并请求](https://github.com/RGBPlusPlus/ckb-bitcoin-spv-service/pull/9)

**假设：SPV 的运营者持续并如实更新。** SPV 实例改为任何人都能更新的公共锁之前，两条线都以运营者持续把 Bitcoin 主链的区块头如实更新到 CKB 为前提。更新停下以后，绑定实例的存活 Client 已经满足所需深度、并且取得到有效证明的，赛马仍可照常结算，直付仍可照常交货。赛马到结果截止以后可以申请整局退款；申请确认只是开始等待期，等待期满后可以退款，退款交易确认以前仍可凭有效证明结算。直付订单在 SPV 停更满订单约定的期限以后卖家可以取回，交货和取回哪一笔先确认，哪一笔生效；订单被卖家取回以后，买家已付的 BTC 不退。更新的不是 Bitcoin 主链时合约分辨不出来：SPV 所记的链上达到深度的交易，合约都当作已确认。

### 4.2 两条线共同遵守的规则

1. **固定实例。** 业务 Cell 在创建时记下 `spv_type_hash`。验证时只接受 type script hash 与之相等的 Client Cell。同一实例的 Info Cell 也带这个 type，合约按数据格式区分，只接受能解析为 Client 的那一枚。实例决定了 Bitcoin 网络和初始化高度，不能在结算时更换。创建业务 Cell 时，实例的 type hash 取自部署信息，签名前用取证服务实际返回的 Client 核对；部署信息里的值与 RGB++ 的链上配置对过。按被换下的实例创建的业务 Cell 不会改用新实例，公开服务返回的证明对它们无效：要么按原实例自己生成证明，要么走各自的退款或取回路径。
2. **提交原始交易，合约自己算 txid。** 提交者给出去掉 witness 的交易字节，合约做两次 SHA256 得到 txid，再从同一份字节解析输入和输出。txid 不承诺 witness，凡是需要「持有人签了什么」的判断，都不能读提交者附带的 witness 字段，B3 的验签规则单独处理这一点。
3. **拒绝恰为 64 字节的交易。** Merkle 树的内部节点正好是 64 字节，这条规则避免把内部节点当成交易。
4. **深度的口径。** 验证库的 `confirmations` 指目标区块之上还有多少个区块。本组设计统一称为深度 c，通常说的「k 个确认」对应 c = k − 1。
5. **多笔交易用同一枚 Client 验证。** 赛马的封盘交易和 coinbase 交易在同一枚 Client 下验证，才能保证两者在同一条链上。取证时两份证明按同一个目标高度请求，也就是把较早那笔交易的深度相应调高，取回后比较两个 Client 的 outpoint，不同就重取。`confirmations` 表示最低深度，接口没有用来指定 Client outpoint 的参数。
6. **接受实例内任一存活的 Client。** SPV 合约处理重组时，会把共同祖先之后的 Client 一并改写，所以停在旧分叉上的 Client 只存在于 Bitcoin 已经重组、CKB 上的 SPV 还没有处理的那段时间。一枚 Client 若停在已被淘汰的分叉上，它要通过验证，仍需要该分叉在目标区块之上有 c 个区块，这与应用选定深度 c 时已经接受的重组风险相同。只引用 Client、不引用 Info，可以少一个每次更新都会被消费的依赖。直付订单在 SPV 停更时的取回是例外：它特意引用 Info，SPV 一更新这笔取回就失效。同一笔交易换一枚 Client，区块头 MMR 证明的长度会不同，体积临界的业务交易可以换一枚证明更短的 Client。
7. **Client 被轮换后重建交易。** Client Cell 被更新消费后，尚未确认的业务交易会失效。此时换一枚存活的 Client，重新取证明并重建交易。两条线里凭证明执行的分支都不需要业务方签名，重建不用找任何人重签。

### 4.3 交易解析的范围

合约只解析本线用到的字段。赛马读 coinbase 全部输出的金额和脚本，以及封盘交易的输出脚本。直付订单读付款交易的输出金额和脚本，需要核对付款人时再读一个输入的 outpoint。

确认付款人身份不需要第二份 SPV 证明。付款交易的输入里写着前一笔交易的 txid，提交者给出前一笔交易的原始字节，合约复算 txid 并比对，就能读到被花费输出的脚本和金额。付款交易已被 SPV 证明收录，说明 Bitcoin 节点已经验证过这个输入的花费条件。

## 5. 让 Bitcoin 交易承诺一个 CKB Cell

**承诺同时绑定 Cell 的 outpoint 和生成它的 CKB 区块哈希。** 区块哈希在区块产生前无法预知，Bitcoin 交易里出现这个哈希，就说明该 Cell 在这笔 Bitcoin 交易构造之前已经上链。赛马用它证明封盘名单早于目标区块。直付订单用它排除创建订单以前的旧付款，并把一笔付款对应到唯一卖单。

```txt
body   = out_point ‖ block_hash ‖ payload
commit = ckbhash( "ckb-btc/commit/v0" ‖ purpose ‖ body )

Bitcoin 输出脚本 = 6a 24 42 54 43 43 ‖ commit[32]                共 38 字节

purpose   0x01 赛马封盘              payload 为空
          0x02 订单付款              payload = pay_vout（u32，小端）
          0x03 订单付款并指定收件人   payload = pay_vout ‖ recipient_lock_hash
out_point   被承诺 Cell 的 outpoint，36 字节
block_hash  生成该 Cell 的 CKB 区块哈希，32 字节
ckbhash     BLAKE2b，输出 32 字节，personalization 为 ASCII ckb-default-hash
```

四字节标记 `BTCC` 表示 BTC Commitment。三种用途的 `body` 分别为 68、72、104 字节。`pay_vout` 是卖家收款输出从零开始的序号，`recipient_lock_hash` 是完整 Molecule `Script` 的 CKB 哈希。

合约核对承诺时不接受调用者自报的区块哈希。它用 `load_input_out_point` 取得被消费 Cell 的 outpoint，用 `load_header` 读取该输入的生成区块头并复算哈希，交易须把这个区块列入 header\_deps。[CKB 交易结构：Header Deps](https://github.com/nervosnetwork/rfcs/blob/master/rfcs/0022-transaction-structure/0022-transaction-structure.md#header-deps)

**发 Bitcoin 交易前先等 CKB 确认。** 若生成该 Cell 的 CKB 区块被重组，Cell 即使重新上链，区块哈希也变了，已经发出的 Bitcoin 承诺不再匹配。赛马封盘后、买家付款前，都先等该 Cell 达到约定的 CKB 确认数，首版取 24 个区块，发送前复查生成区块仍在主链上。

**一个承诺输出只承诺一个 Cell；一笔交易里带标记的输出许不许有多个，由业务合约决定。** 订单付款的规则要求交易里以 `OP_RETURN OP_PUSHBYTES_36 "BTCC"` 开头的输出恰好一个，即使长度错误也计入，同一笔付款无法结算两张卖单。赛马封盘只要求存在一个与本局匹配的输出，同一笔交易里另有带标记的输出也照常通过。共用的承诺代码因此提供两项分开的检查，由业务合约选用：在交易的输出里找到与期望承诺逐字节相等的那一个；核对带标记的输出在整笔交易里恰好一个。付款两项都用，赛马只用第一项。

## 8. 实现约定

合约用 Rust 和 ckb-std 编写，直接依赖 SPV 验证库的 no\_std 接口，版本不低于 `3f7a0dd`。共用部分做成一个库：交易解析、txid 计算、承诺复算、收款输出核对。两条线的合约各自引用。

合约测试用 ckb-testtool。Bitcoin 一侧的夹具取自真实区块：用真实区块头构造 Client 数据，用真实交易生成证明。每条用例对应详细设计里用例表的一行。

**工具链的实测情况。** CKB-VM 不支持原子指令，合约编译要加 `-C passes=lower-atomic`，否则执行时报非法指令。用 `-a` 关扩展的旧写法在 Rust 1.100 上编不过 `bytes`，不要再用。Rust 1.100 配 ckb-std 1.1 可以正常编译。SPV 验证库依赖的 rust-bitcoin 带有 C 代码，编译到 RISC-V 必须有 clang 和 `ckb-c-stdlib` 的头文件。测试用 ckb-testtool 0.15。

**链下部分也用 Rust。** 取证、Bitcoin 交易构造、CKB 交易构造、运营方后台和命令行工具都用 Rust 写。承诺、交易解析和矿池判定这类规则因此只写一次，合约和链下工具引用同一份代码。取证直接调用 SPV 服务。链下的 CKB 交易构造用哪个 Rust 库，在第一个链下模块开工前确定。

**只有确实需要前端的地方用别的语言。** 目前有两处，都到开工时再定做法。赛马的玩家页面要连浏览器钱包。付款 SDK 的使用者是钱包和市场的前端，可以用 Rust 写核心再给前端做一层封装，也可以直接写成基于 CCC 的 TypeScript 包。前端里的钱包连接和 Spore 操作复用 CCC，需要钱包签名的 Bitcoin 交易用 PSBT 构造后交钱包签名。

**代码分三个仓库。** 共用工具箱 `btc-ckb-kit`，矿池赛马 `btc-mining-pool-race`，付款协议 `btc-ckb-pay`。赛马和付款都依赖工具箱，彼此不依赖。
