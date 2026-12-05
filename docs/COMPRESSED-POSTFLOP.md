# 独立压缩多街研究型号9

schema9采用固定上游的u16压缩CFR存储，保持完整输入范围和全部声明的未来街bet/raise菜单。与schema8使用相同的牌面、机会节点和DCFR算法；压缩策略的实际exploitability仍由原生引擎计算，未达目标不当成功。新型号限4GiB估计存储/600秒；2GiB单线程未压缩的schema8和旧原生解保持原义。它是独立研究资源档，不是8秒实时Bot或全扑克GTO资格。

输入结构复用一般多街字段，schemaVersion明确为9；worker/preflight/query分别为`worker-compressed-postflop-page`、`preflight-compressed-postflop-page`、`query-compressed-postflop-page`。原生memo为`riverline-compressed-postflop/9:<inputSha256>`，读取必须匹配模型、输入hash、文件hash和实际压缩模式；旧8不能接纳9输入或解。targetModel为`hu-compressed-postflop/9`，valueModel为`exact-postflop-runouts-all-street-menus-u16/9`。

独立数值验收包括河牌价值/诈唬的2/3混频、行动EV与零和残差、转牌44种未来河牌积分、翻牌已成坚果的两次机会节点与概率和、实际worker保存/分页重载、旧资源域不变以及取消/迭代限制。固定Rust1.85.1离线全工作区54项测试及Clippy通过；27份新旧JSON Schema与TS一致。压缩误差的更宽范围与深树稳定性仍需实测，不从小算例宣称整体GTO或强度。

CLI `measure-compressed-postflop <input.json> <report.json>` 用于隔离资源pilot，会在stderr输出每10迭代残差并保留完整native；它不剪范围或调低目标。计算报告不是强度认证。产品消费仍须固定精确提交，验证UI/MCP/恢复/报告入口，默认Bot不会因源仓新增能力而改变。
