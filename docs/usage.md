# 使用指南

## 快速开始

```rust
use rime_config::{Compiler, FileSource};

fn main() -> rime_config::Result<()> {
    let compiler = Compiler::new(FileSource::new("user", "shared"));
    let config = compiler.compile("rabbit.yaml")?;
    if let Some(font) = config.root.get("style/font_face").and_then(|node| node.as_str()) {
        println!("{font}");
    }
    Ok(())
}
```

应用可显式控制多层前端配置，不必在源文件中拼装编译入口：

```rust
use rime_config::{CompilePlan, Compiler, FileSource};

let compiler = Compiler::new(FileSource::new("user", "shared"));
let plan = CompilePlan::new("frontend")
    .include("base")
    .merge("overlay")
    .patch_optional("base.custom", "patch")
    .patch_optional("overlay.custom", "patch");
let config = compiler.compile_plan(&plan)?;
```

显式层不执行隐式 custom 补丁，仍解析其内部 YAML 指令和引用。普通命名
引用使用原有编译规则；计划依次执行所有操作，仅返回实际资源依赖。
原有单资源编译入口不变。

核心公开接口：

- `parse_yaml`：仅解析数据，不执行编译指令，保留标量的字符串表示。
- `Compiler`：通过逻辑资源 ID 解析跨文件引用、包含、补丁及依赖。
- `CompilePlan`：有序、类型化的显式多层编译计划，复用同一个链接器。
- `FileSource` / `MemorySource`：独立的资源提供器，可实现自定义 `ResourceSource`。
- `Node`：不可变共享子树、按需 copy-on-write、类型化访问及 Rime 路径编辑。
- `apply_patch`：对树应用显式补丁；失败不会破坏原树。
- `emit_yaml`：输出可再次读取的 YAML，去除空值子节点；不承诺与 yaml-cpp 字节相同。
- `legacy_persisted_tree`：显式复现旧版 LF 多行块标量的持久化裁剪行为，不污染原树。

## 编译计划的引用语义

显式 include 与 merge 层只关闭自身自动 custom 补丁，原始 YAML 中已有的编译指令仍然执行。相对引用解析到当前层；显式命名引用通过普通资源规则解析，计划的输出 ID 则引用正在组装的配置。patch 为必需引用，patch_optional 为可选引用，后者不会吞掉解析错误或非法补丁。

编译结果的 dependencies 记录实际加载及尝试读取的资源 ID，包括缺失的可选补丁。计划输出 ID 若只是虚拟的逻辑名称，不会被误认为源文件。读写缓存及更新策略由应用负责。
