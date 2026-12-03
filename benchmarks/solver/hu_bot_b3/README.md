# HU B3 终局独立 oracle（Q1）

2026-12-03。本目录只提供离线合成回归数据生成与公开输入校验，不修改引擎或策略，不向 Bot 发送请求。源基线 `5c674866f746005ee3000e0eaf5ab5f0989e17f3`；共享计划 SHA256 `27a527606b6b2e0a4606974928e9ce51c19d00f4b600e01920764a6cdd7d7cf7`。

在既有 PokerKit0.7.8 环境运行，产品目录须已有 Node/tsx/zod；无需安装或 Rust 编译。输出目录与同级 `oracle-handoff.json` 必须不存在，复现使用新的独立父目录，不能覆盖已封存交接。

```powershell
& E:/poker_coach/.venv-rules/Scripts/python.exe benchmarks/solver/hu_bot_b3/terminal_oracle.py --product E:/poker_coach --output E:/poker_coach/.data/reference-candidates/hu-bot-b3-oracle-20261203/frozen-v2
```

上述为本次实际成功命令，已存在的输出会拒绝再次覆盖。Python3.14.3、PokerKit0.7.8、Node v24.15.0；单次约6秒。本轮17例、15个合格河牌待跟、9个正例、6个可输反例，另2个不可用边界；共16,875个完整对手组合比较，全部与 PokerKit 一致。11个手工牌型/踢脚/轮子顺子/双三条边界固定检查通过。17个真实规则重放、30个最坏对手见证的 call/fold 终局结算，以及17个产品严格 Bot/2 schema 输入校验通过。

独立 rank5 以牌型及踢脚元组排序，对七张牌的21个五张子集取最大；与 PokerKit 的独立查表比较每一个相容对手结果。河牌已知公牌5张与自身2张，枚举余下45张中的全部990对手组合。最坏权益来自离散胜平负：有输为0、无输有平为1/2、全赢为1；不从牌型数值推导权益，也不把均匀平均权益当作保证。

跟注前底池 P 含对方下注，待跟 C；保守整数下界为 `floor(minEquity*(P+C))-C`。仅 HU 无抽水、河牌、有合法 call 时适用。本轮正例下界分别100或1200centibb，负例−1000。它只比较 call 与 fold，未证明 call 优于 raise。公共皇家同花顺例与主线复现的公开输入逐字段一致，仅更换请求身份和 seed。

用例包括公共皇家同花顺、公共最高四条/最高踢脚、公共最高顺子、自持皇家同花顺/四条/坚果同花/最高顺子；反例包括公共顺子或同花顺可被提高、四同花、对子牌面同花输葫芦、公共四条低踢脚。正负各一例完整置换52张牌的全部花色；另含 Hero BB、无待跟与转牌边界。转牌仅对当前六张牌枚举1035组合以交叉检查当前牌型，其终局 canLose/minEquity/下界为 null，不能消费成终局权益。无待跟例也不可用。

`cases.json` 形状遵循 `riverline-hu-terminal-guard-cases/1`。只允许向 Bot 传递 `cases[*].input`；`expected`、`proofRef`、完整牌堆、对手牌、结算与枚举 CSV 全部离线。`overrideBaseFold` 是旧动作已为 fold 时的许可，未实际调用 Bot，也未断言全部正例旧策略都会 fold。`proofs.json` 含规则输入/输出、最坏见证与结算；`opponent-outcomes.csv` 保留每一个组合的独立排序及胜平负。receipt 绑定数据、生成源码、规则 helper、严格产品输入合同及计划的 SHA；所有门通过后才原子发布 handoff。

制品留产品 Git 忽略目录 `.data/reference-candidates/hu-bot-b3-oracle-20261203/`，不入源仓。首次 frozen-v1 在 PokerKit CardsLike 入参使用字符串列表时报错，只留下未完成文件，未发布交接；改为合法连接字符串后 frozen-v2 通过，旧失败目录保留。没有重算 CFR、98个转牌子游戏或更大树，也没有强度、策略可达性、自然发生率认证。Bot 保护实现、时延/隐私/恢复门及自然对局 pilot 由另一工作线独立验收。
