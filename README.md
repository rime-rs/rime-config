# rime-config

独立的 Rime 配置编译器，使用 Rust 2024 实现，不链接或初始化 librime。
可用于输入法前端、方案工具，也可作为未来引擎配置子系统的基础。

## 使用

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

核心公开接口：

- `parse_yaml`：仅解析数据，不执行编译指令，保留标量的字符串表示。
- `Compiler`：通过逻辑资源 ID 解析跨文件引用、包含、补丁及依赖。
- `FileSource` / `MemorySource`：独立的资源提供器，可实现自定义 `ResourceSource`。
- `Node`：不可变共享子树、按需 copy-on-write、类型化访问及 Rime 路径编辑。
- `apply_patch`：对树应用显式补丁；失败不会破坏原树。
- `emit_yaml`：输出可再次读取的 YAML，去除空值子节点；不承诺与 yaml-cpp 字节相同。
- `legacy_persisted_tree`：显式复现旧版 LF 多行块标量的持久化裁剪行为，不污染原树。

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

## 测试

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
cargo doc --locked --no-deps --all-features --open
cargo build --locked --release --example snapshot
```

差分工具使用指定的 librime 动态库及其匹配头文件，通过公开配置部署 API
生成独立 profile 的编译后 YAML，再比较规范化配置树。
见 [兼容性记录](docs/compatibility.md)。

## 许可证

本库的独立 Rust 实现采用 `Apache-2.0 OR MIT` 双许可证：
使用者可以任选 [Apache License 2.0](LICENSE-APACHE) 或 [MIT License](LICENSE-MIT)。

来自 librime 的原始测试夹具和改编的回归断言仍保留
[BSD-3-Clause](tests/LICENSE-BSD-3-CLAUSE) 许可证及原作者版权声明，详见 [NOTICE](NOTICE)。
这些兼容性测试保留在源代码仓库中，不随 crates.io 发布包分发。
