# 验证方式

先按[根目录](../README.md)构建。独立 oracle 用冻结问题和枚举或 LP/BR 对照；资源限制与质量是否达标分别记录。

```powershell
py -m venv .artifacts/solver/oracle-venv
.artifacts/solver/oracle-venv/Scripts/python.exe -m pip install -r benchmarks/solver/requirements.txt
npm run benchmark:solver:small
npm run benchmark:solver:tree
npm run benchmark:solver:turn
npm run benchmark:solver:flop
```

证据：[schema8](GENERAL-POSTFLOP.md) / [schema9](COMPRESSED-POSTFLOP.md) · [profile6](WIDE-FLOP.md) / [profile7](WIDE-POSTFLOP.md) · [蓝图](CFR-BLUEPRINT.md) · [终态](UTILITY-MODELS.md) · [翻前参考](PREFLOP-REFERENCE.md) · [旧收据](archive/README.md)。多街容量与别的平台需另验，不把过往结果写成新运行。

忽略目录 .artifacts/solver 和 .artifacts/af 保存大树与日志。对外提供原生文件前，另核对最终文件摘要、实际源码提交、补丁、锁件、功能开关及构建脚本；上游引擎提交不等于最终可执行文件的源码身份。
