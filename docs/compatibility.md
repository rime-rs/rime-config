# 兼容性与验证

基线：Rabbit librime `32ef5a0a861232fe64f05da650b682d5de9f1ce1`，
普通 YAML 缓存路径，Windows x64 Release，librime 1.19.2。
配置编译行为还包含该基线合入的 indexed append 等上游扩展。

## 兼容范围

支持 `__include`、`__patch`、`__merge`、`__append`，可选引用，
`/+`、`/=`、索引追加及 `@next`、`@last`、`@before`、`@after`。
默认启用自动 custom patch、schema 默认子树和旧 import_preset 规则；
`CompileOptions::directives_only()` 可关闭这些构建器插件。

源文件解析由 Saphyr 负责，Rime 特有语义使用独立编译器执行。保留
YAML 事件顺序与重复编译指令。配置读取不需要引擎状态或特定缓存目录。

当前为实验实现，并非已经通过所有 Rime 边界行为的等价性证明。明确不实现：

- librime C/C++ ABI、插件执行、词典编译、引擎会话及部署任务。
- 原版 `__build_info` 时间戳、版本和原版缓存落盘策略。
- yaml-cpp 精确字节级 emitter 行为（尤其可能产生无效 YAML 的裸 CR）。
  `FileSource` 目前读取 UTF-8 文本；非法路径、递归 alias 和异常大输入拒绝处理。
- 原版错误后留下部分修改的状态不属于稳定接口；Rust 公开编辑 API
  在错误时保留原值，完整编译失败则返回错误。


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

## 原始解析性能 A/B

相同 Windows x64 / Release 环境，普通 YAML librime 1.19.2 C API
config_load_string + config_close 对 Rust parse_yaml + drop。
输入均提前读取，排除读盘和进程启动时间，预热 10 次，
三轮各 500 次交替测量。单位微秒。

| 文件 | Native P50 / P95 | Rust P50 / P95 | P50 倍速 |
| --- | ---: | ---: | ---: |
| weasel.yaml (18,051 B) | 3113.80 / 5021.00 | 514.05 / 811.30 | 6.06x |
| rabbit.yaml (5,686 B) | 472.80 / 892.90 | 63.30 / 94.40 | 7.47x |
| rime_ice.schema.yaml (19,981 B) | 2186.10 / 3529.60 | 342.50 / 525.30 | 6.38x |

注意：仅测 YAML → 原始配置数据树与销毁，不包含 Rime 编译器的
引用解析、部署、缓存写盘或输入法首键响应。Native 包含很小的 C API /
ctypes 调用开销。应在接入后独立测端到端性能。

复测：cargo build --locked --release --example parse_bench；
使用 tests/parse_bench.py --help 获取参数。
## 2027-01-01 跨平台真实预设扩展验证

固定三套项目的真实公开配置源。tests/corpus_manifest.json 记录六个官方
Rime 仓库、雾凇及万象各自的完整 Git commit 和 83 个非词典 YAML
文件的 SHA-256；不在本仓库复制第三方用户方案。两个环境使用相同字节。

- 官方：rime-prelude / luna-pinyin / cangjie / bopomofo / terra-pinyin / stroke。
- 雾凇：iDvel/rime-ice @ 1b6b7d8f02889df9a7fb17e6597bcb4b3835c8f9。
- 万象：amzxyz/rime_wanxiang @ 5d9b3a973c8ed64465bafb2154d6dc4f919315cf。

| 真实配置组 | Windows x64 | Linux x64 |
| --- | ---: | ---: |
| 官方根预设与 schema | 20/20 | 20/20 |
| 雾凇根配置 | 17/17 | 17/17 |
| 雾凇公开补丁 | 4/4 | 4/4 |
| 雾凇无 Lua 变体 | 8/8 | 8/8 |
| 万象根配置 | 14/14 | 14/14 |
| 万象全部公开 custom（含 Lite / Pro / Pure） | 15/15 | 15/15 |
| 合计 | **78/78** | **78/78** |

Rust 版本为 62d5901，两个平台均用 Rust 1.100.1、Release 快照程序。
Windows：既有 Rabbit 1.19.2 x64 native DLL，SHA-256
FDD1D7761439FA3122C6C448BFA4BDFB212FF754B67378C49DA044E17B96B04C。
Linux：Debian 13 x64，GCC 14.2、Xmake 3.1.3，直接从
Rabbit 32ef5a0a861232fe64f05da650b682d5de9f1ce1 构建原生 librime.so，
SHA-256 e42cd51b1bf1c3e2c0e721c4153c42c33a4fecafa5a44b45e872845c77a9416c。
Linux 使用系统 yaml-cpp 0.8、Boost 1.83 等依赖，无需加载额外插件；
Windows 发行构建的依赖版本与其不同。Rabbit 发布时间的 4b04c6e7
到 32ef5a0a 仅涉及 Xmake 构建诊断调整，不涉及编译器实现。
Linux 额外通过全部 29 个 Rust 回归与 7 个 doctest。

逐棵树比对通过后，对两平台 native 输出规范化 JSON 再计算 SHA-256：
六组摘要全部完全相同，保存于 tests/corpus_expected.json。
排除 __build_info、原版 emitter 不持久化的 null 子节点及文本排版，
保留所有实际配置键、标量内容、集合类型和列表顺序。

复验入口：tests/corpus_verify.py --help。准备 corpus 目录下的
official、ice、wanxiang 三个子目录，按照 manifest 获取固定版本文件；
传入 --manifest tests/corpus_manifest.json，并可通过
--expected tests/corpus_expected.json 检查固定树摘要。
工具每次在独立 profile 与新的报告目录执行。源码、补丁和方案的原始
文件均不被修改。这个结果是实测语料的等价性证据，不是对任意未知 YAML、
插件运行、词典解析或真实输入行为的跨平台保证。
## 0.1.1 兼容性复核

类型化编译计划为增量 API：Compiler::compile、CompileOptions、ResourceSource、Node、Error 保持原有公开契约。新增计划和声明式 YAML 入口的差分测试，检查四层补丁顺序、非幂等追加、显式命名/相对引用和可选资源语义。

Windows x64 实测全部 32 项回归及 8 项文档测试通过。上述 83 份固定真实配置源及 78 棵编译树重新对照，六组已固定的规范化原生摘要全部一致。
