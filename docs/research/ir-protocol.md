<a name="v1-共用-ir-与外部协议草案"></a>

# 共用 IR 与外部协议：v1 设计草案

本草案解决两类歧义：不同后端怎样确认求解的是同一棵树，产品怎样识别可查询并可重新打开的同一份结果。它规定拟议的 v1 语义，不表示当前 CLI 或产品已实现整套协议。旧命令与旧档案格式仍需分别识别。

## 输入与规范化

外部传输拟采用 UTF-8 JSON。请求携带 v=1、op、requestId、args；回复以 v/requestId 关联请求，并返回 result 或 error{code,field,message,retryable}。金额字段后缀 Cbb，整数 100 centibb=1 bb。动作目标是本街该方累计投入。根为街首 OOP 先行动、双方本街投入为零；首版限等有效筹码、无前注无抽水，其他起始状态返回 UNSUPPORTED_RULE。示例 prepare.args：

~~~json
{"board":["2c","3d","7h","9s","Jc"],"rangeOOP":[["AcAd",1]],"rangeIP":[["KcKd",1]],"potCbb":200,"stackCbb":400,"chipCbb":1,"minBetCbb":100,"sizes":{"river":{"OOP":{"betPotBps":[5000],"raisePotBps":[10000]},"IP":{"betPotBps":[5000],"raisePotBps":[10000]}}},"maxRaises":2}
~~~

牌面和手牌必须先规范化，避免输入顺序造成虚假的身份差异。每张牌为 4×rank+suit，顺序 23456789TJQKA、cdhs；手牌两张递增，稳定 combo ID=b(b−1)/2+a (a<b)。公共翻牌三张排序，转河保序。重复牌、重复 combo、负/非有限权重、非正粒度、金额非粒度倍数报字段错误；移除被公共牌阻断的 combo 并报告数量。保留输入权重；共同尺度变化只改变未归一化质量。J=Σ兼容 w₀w₁，J=0 返回 EMPTY_JOINT。发牌概率按每对私牌分别计算：翻牌候选 49、合法 45；转牌候选 48、合法 44。带中间决策的两街逐次有序展开。

树生成以离散筹码而非显示百分比为准。开注按行动前底池乘 bps/10000；加注先补跟注，再以跟注后底池计算加注增量。增量就近量化到粒度，半格向上，至少达最小下注或上次完整加注增量，封顶有效筹码，目标相同去重。面对欠额可 fold/call，可加注时增加 raiseTo；未欠额可 check，有筹码时可 betTo。上限仅计加注（含短全下），短全下不重开已行动者加注权；全下后的另一方仅处理欠额。连续过牌或跟平关街；全下跟平发完余牌。弃牌或跟不满时先退未匹配筹码。支付=分得最终匹配底池−从根新增的匹配投入−根底池/2；平分保留半 centibb，双方支付和为零。根本来不对称的历史投入由子游戏中心化约定消去。

## IR 与身份

布局可以变，合法历史及边序不能变。参照编译器在 CPU 上按 BFS 编译，子节点按 check/fold/call/betTo/raiseTo 顺序、同类目标升序、机会按 card ID 排序。节点唯一历史，不合并语义不同的下注路径。静态 SoA 每节点记录 kind、player、street、boardId、parent、firstEdge、edgeCount、pot、双方本街投入及剩余筹码、最小完整加注增量和剩余次数；边列存目标节点、动作类型、目标金额或发牌 ID。层切片按深度和类型；叶子另表存弃牌方或 showdown 支付参数。金额 i64、ID u32、偏移及元素数 u64，小端；发射前检查乘加溢出及设备寻址范围。每牌面每方有过滤后的全局 combo ID 表与局部行逆索引。行动表按 node→action→本方局部 combo 连续，R/S 共用偏移；reach/CFV 按玩家及活跃层分别分配，禁止跨街直接复用局部行号。

区分输入、树和已求得结果三个层级的身份，便于审计和重开。规范化输入先按上述规则排序范围、尺度与牌面，补全显式默认值，然后按 RFC 8785 规范 JSON，用 SHA-256 得 inputId。v1 线上的整数字段限 JSON 安全整数；超出报 OVERFLOW。treeId 对 inputId、规则版本、IR 版本和有序节点边列的定宽字节做 SHA-256（版本和 inputId 均定宽，列加 u64 元素数）；snapshotId 对 treeId、算法参数、完整轮数及快照负载摘要再哈希。格式升级分配新版本。CPU/GPU 持有相同 treeId；不同布局转换需 round-trip 验证边序和 combo ID。

## 生命周期与查询

将编译、预检、求解和发布分开，才能指出任务实际停在哪里，而非把所有未完成任务归为失败。

|op|必填 args → result|契约|
|---|---|---|
|prepare|上例 → inputId、J、过滤计数|固定规范化输入|
|tree|inputId → treeId、层/边/槽统计|支持 inspect(nodeId) 返回边及公共状态|
|preflight|treeId、route、budgetBytes → 逐项峰值、可用量、候选路线|超限给 CAPACITY 与最小所需字节；显式 GPU 请求回报失败，auto 可记录 CPU 回退|
|solve|treeId、algorithm、targetCbb、maxRounds、route → jobId|轮末按 manifest 周期独立审计；status(jobId) 返回 running/ready/limit/cancelled/failed、完整轮数、实测质量及路线|
|query|snapshotId、nodeId → 公共状态、actor、action 列、combo 行|每行按 action 顺序输出 averagePolicy、actionEvCbb、comboEvCbb、inputWeight、ownPathReach、posterior、defined；节点输出汇总 actionFrequency|
|archive/open|snapshotId 或档案位置 → 版本、摘要、可查询快照|只发布完整的查询快照，含树、combo 映射、平均策略、EV、质量及算法/后端/精度/压缩/近似标签；临时文件校验后原子替换，重开校验摘要和版本|
|cancel|jobId → 状态|幂等；半轮中断丢弃未提交数据，释放流和缓冲。已完成任务返回原终态|

查询必须使用快照里的平均策略，而不是中间训练策略。沿路径逐次相乘得到到达质量。节点兼容联合质量 M(h,k)=w₀(h)w₁(k)π₀(h)π₁(k)πchance(h,k)；当前行动 combo 后验等于其边缘除以总质量。行动频率是后验加权的平均策略。action EV 用给定本方手牌及公共路径的敌手条件分布强制该行动再按平均策略延续；combo EV 为策略加权。零质量后验或无法定义的 EV 输出 null 及原因，合法但频率零的行动可有反事实 EV。质量字段注明根牌面、双方 BR、半 NashConv、单位、评估器版本。错误还包括 UNKNOWN_ID、BAD_VERSION、CORRUPT、NUMERIC、NOT_READY。预算耗尽且质量未达者返回 limit 并标质量，不作成功样本。
