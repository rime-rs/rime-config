# 兼容性与验证

基线：Rabbit librime `32ef5a0a861232fe64f05da650b682d5de9f1ce1`，
普通 YAML 缓存路径，Windows x64 Release，librime 1.19.2。
配置编译行为还包含该基线合入的 indexed append 等上游扩展。

## 回归测试

移植原版 `config_compiler_test.cc` 全部 14 个测试及其 YAML fixture，
包含优先级、局部/外部引用、列表/树合并、可选引用及循环依赖的
best-effort 行为。另测数据类型、复制写入、重复指令、错误路径、
列表限定、alias、tag、自动补丁及 schema 兼容。

## 原生差分

一次运行使用独立 profile，不访问真实用户数据，也不安装输入法。
对比完整持久化配置树，忽略引擎专用的 `__build_info` 元数据，
不要求 YAML 缩进、引号、映射排序的字节形式完全相同。

2027-01-01 本地结果：

| 数据集 | 配置树一致 |
| --- | ---: |
| Origin（Rabbit / Weasel / default + 14 个 schema） | 17/17 |
| 雾凇（Rabbit / Weasel / default + 11 个 schema） | 14/14 |
| 重复指令、标签、UTF-8、LF 多行持久化边界 | 2/2 |
| Weasel / Rabbit 自定义补丁四层覆盖 | 2/2 |

初次差分发现普通 YAML loader 合并重复 `__patch` 键，以及旧 YAML
block literal emitter 会裁剪浅层 LF 多行标量；前者通过有序事件投影修复，
后者通过显式 `legacy_persisted_tree` 兼容视图处理。裸 CR 导致原版
生成无效 YAML 的行为不重现。

运行示例（PowerShell，按实际 DLL、头文件及数据目录调整）：

```powershell
cargo build --release --locked --example snapshot
python tests/oracle.py --dll <librime.dll> --header <rime_api.h> `
    --snapshot <snapshot.exe> --shared tests/fixtures/compat `
    --resource edge multiline
```

Rabbit 四层配置差分需要额外传入 `--rabbit-baseline`，工具会在独立
profile 生成未打补丁的 `build/.rabbit/weasel-base.custom.yaml`。
可通过 `--custom <file.custom.yaml>` 注入多个测试 patch。
使用 `--resource default rabbit weasel ...` 指定目标。

本记录不意味着所有异常 YAML、任意第三方方案或全部平台已通过验证。
后续应扩充真实万象方案、随机合法/非法编译图、性能 A/B，及前端接入后
的部署和热重载测试。
