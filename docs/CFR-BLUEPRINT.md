# CFR 蓝图与有界索引（S1）

2026-12-02。基于严格读器`1bd0fcc2c467fe263e5d99e880e486de060be7fe`，新增离线候选翻前蓝图与同进程查询。原生解和profile1–7不改义；不解读缓存为行动EV，不重复109项Python/98转牌/4666权益认证工作。

## 离线导出与恢复

```powershell
engines/postflop/target/release/riverline-solver.exe export-cfr-blueprint source.cfr request.json new-directory
engines/postflop/target/release/riverline-solver.exe verify-cfr-blueprint new-directory EXPECTED_BLUEPRINT_FILE_SHA256
engines/postflop/target/release/riverline-solver.exe catalog-cfr catalog-request.json
```

导出请求（字段全部必须，未知字段拒绝）：

```json
{"expectedSha256":"SOURCE_SHA256","schemaSha256":"fe41b81d8b10b354956d98a32096ff63b8044b5f85899143700c573ba732ca3d","id":"scenario-id","label":"source label","sourceKind":"cfr-candidate","zeroRakeAssumed":true}
```

共享合同的逐字节副本在[contracts/reference](../contracts/reference/hu-blueprint-v1.schema.json)，原件由产品负责人独占。JSON schema与生产者/消费者的语义门分开：完整169牌类和1326物理组合、反序去重、完整根因子、路径/菜单/actor/最小加注、概率和、身份和treeHash均校验。`treeHash`仅绑定递归字典序的contract/rules/节点菜单形状；实际文件SHA另列。

每份来源单独导出，原始单位必须可整除成centibb；`limp`映射为公开`call`，call不携带金额，范围交接账本另列本次增投。前(k−1)行动按原读器uint16/65535解释，末行动补余；非法补余标`unavailable/invalid-frequency`，不生成均匀或零频率。唯一菜单动作由结构确定概率1，manifest列出对应offset，原生查询仍保留`only-legal-action` origin。两方rootRanges是BB、SB各自的独立reach因子，不是联合边缘权重。

v1仅精确100BB、50/100、无ante及零抽水假设。检查全源费用与第三投入字段，不能只看所选分支或文件名。非100BB和含未解释扣费的来源进入能力目录，明确拒绝v1。目录请求为`{"sources":[{"identity":"label","path":"absolute source","sha256":"source hash"}]}`，最多64项，身份不重复；输出包含原生读取能力、深度、全源费用门和v1资格。读取其他深度不等于将其套成100BB。

输出目录必须不存在；创建后先写`STATUS.json=incomplete`，各JSON通过临时文件+sync+原子rename写入。blueprint上限16MiB，manifest固定schema/source/tree/文件SHA、字节数、可用节点、转换比例和全源费用结果；全部写出和验证完成后才发布complete。错误写failed，中断保留incomplete。验证器要求外部固定的blueprint文件SHA，同时核验状态、manifest、数据哈希和语义；重复目录不覆盖旧文件。`synthetic-test`仅供明确测试，不列为真实训练来源。

## 同进程不可变索引

```powershell
engines/postflop/target/release/riverline-solver.exe serve-cfr-index
```

标准输入/输出逐行JSON，无HTTP、共享产品服务或后台线程。每行最多1MiB；每次query最多64项，单项仍为32子节点或64范围行。

```json
{"operation":"open","sourcePath":"absolute source.cfr","expectedSha256":"SOURCE_SHA256"}
{"operation":"query","sourceSha256":"SOURCE_SHA256","queries":[{"path":[0],"hand":"AsAh"},{"path":[0],"rangePlayer":0,"rangeStart":0}]}
{"operation":"handoff","sourceSha256":"SOURCE_SHA256","path":[{"actor":"SB","kind":"raise","raiseTo":250}],"board":["As","Kd","Qh"]}
{"operation":"stats"}
{"operation":"close","sourceSha256":"SOURCE_SHA256"}
```

每次open严格读取、校验SHA并索引一次；后续query复用按来源SHA固定的内存快照，原`query-cfr`命令行为不变。LRU至多两项、accounted 640MiB，计入原始bytes/index和保守蓝图估算；这是缓存记账上限，不是OS硬RSS隔离。打开新来源会按容量/数量驱逐旧项；已驱逐handle明确拒绝，错误SHA不产生新handle。open响应记录首次索引时间、源单位与内存记账。

handoff返回两个完整1326槽因子、当前公开路径、公牌、整段账本、来源/树身份和联合兼容质量。先只按各自祖先行动频率更新因子，再按明确公牌冲突置零；聚合联合阻断一次，绝不把对手边缘质量再次乘进某方因子。已知零保留，零联合到达、离树、无效祖先或正权重下溢明确拒绝。完整范围不以真实Hero/对手私牌过滤。该数据是候选研究输入，尚不是可发布Solver spec：下游仍须明确街道/树/资源/质量门。

## 真实验收与复现

现有环境执行，不安装依赖：

```powershell
node scripts/solver-tool.mjs format
node scripts/solver-tool.mjs test
node scripts/solver-tool.mjs build
node scripts/solver-tool.mjs clippy
node --import tsx scripts/contracts-check.ts
python -X utf8 benchmarks/solver/cfr_blueprint_acceptance.py --binary engines/postflop/target/release/riverline-solver.exe --receipt FULL_RECOVERY_RECEIPT --schema SHARED_SCHEMA --rules-python RULES_PYTHON --rules-helper RULES_HELPER --output EXCLUSIVE_OWNER_DIRECTORY --run-id NEW_RUN_ID
```

验收脚本依赖已有jsonschema/PokerKit环境，输入原件只读，output需已存在且没有已发布handoff；新run目录拒绝覆盖。对旧`100bb_25x_Limp.cfr`和新`HU_NoRake/100bb_HU.cfr`分别导出、验证共享schema和独立treeHash；每节点169行逐动作对照原生读取，完整1326×双方因子对照原生分页，并做公牌剔除；PokerKit重放双物理按钮映射。两次导出blueprint/manifest/STATUS逐字节一致。所有新发布数据保留候选资格，没有行动EV。

2026-12-02实测：两份12/23节点，143576/264467字节；5915牌类列、16731行动概率、185640范围槽比对，70次公共前缀/双按钮重放。三种暖查询各120样本：单手P95≤0.094ms、64范围行≤0.341ms、64手批次≤3.243ms；首次对象索引61.4/68.2ms，旧CLI单手冷调用约69–89ms。冷指新对象索引，不声称清空OS文件缓存。两来源索引峰值工作集177496064字节；三来源LRU回归峰值193052672字节。每次测量在单线程/独占计算窗口、无Bot强度负载下完成。

33项Rust测试、格式/Clippy和旧19个schema门通过。额外拒绝门覆盖SHA/schema错误、非100BB、全源费用、原件/蓝图截断、manifest损坏、缺失/未完成状态、非法频率、反序组合、精确树外尺寸、重复目录、LRU驱逐、65查询上限和未知字段；complete状态也必须绑定实际文件SHA和treeHash，旧制品不覆盖。最终二进制回验两份制品和35个AA列，并独立检查双按钮70前缀的198个行动菜单合法性。实际收据和源文件只留产品专属忽略目录，不入Git。

S1完成后封版；S2的完整1128转牌一般下注/有界再加注、路径相关河牌菜单是下一增量，尚未改profile或运行大树。不把现有数据读取与一个阶段成功宣称通用全街/完整GTO。

## S1.1：事务性 open 修复（2026-12-03）

主负责人在满缓存A/B下复现了S1的P2：尚未验证新文件/SHA就预先驱逐，失败open会丢A；重复open也可能错误移除另一项。现在先完整准备一份候选，所有文件/SHA/结构及记账拒绝都不改原缓存/LRU；仅成功的新快照进入commit时按两项/640MiB限制驱逐。未移除任何容量门。

每次open仍实际读取并验证请求路径、SHA与结构；命中已缓存SHA后才复用旧不可变快照并刷新其MRU，不重复编译蓝图。响应增加`validatedPathOnOpen:true`与`reusedSnapshot`；`opens`仍计成功验证的open次数，不是当前条目数。错误路径、错SHA和损坏文件不会因为SHA曾缓存而悄悄成功。

准备候选时，原缓存和一份新原件/索引/候选编译可能同时驻留。640MiB仅约束提交后缓存记账，不是瞬时RSS上限；原件512MiB与索引原门保留。**排队项**：`compile`当前先展开再检查5000节点/16MiB，须在独立增量前置预算；本次不顺带修改，两份小蓝图不受影响，不宣称候选编译有硬RSS上限。

针对命令为`node scripts/solver-tool.mjs test-cfr-index`（4通过，11过滤）；release构建、fmt/Clippy通过。`benchmarks/solver/cfr_index_transactional_acceptance.py`用最终release二进制运行两真实来源A/B与轻量合成C：错误SHA、错路径、损坏/缺失/超限保持满缓存，A/B仍可查询；重复A复用且保留B；成功C才驱逐B。7场景、11个真实AA查询通过，峰值工作集260124672字节。15份既有S1发布文件SHA不变，未重跑逐列/全范围/时延/策略认证。S1.1收据与集成清单另版本，不覆盖S1证据。
