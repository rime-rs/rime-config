# rime-config

独立的 Rime 配置编译器，使用 Rust 2024 实现，不链接或初始化 librime。
可用于输入法前端、方案工具，也可作为未来引擎配置子系统的基础。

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

## 文档

- [使用指南](docs/usage.md)：配置树、单资源编译、类型化多层编译计划。
- [API 文档](https://docs.rs/rime-config)：完整 Rustdoc。
- [兼容性记录](docs/compatibility.md)：支持范围、测试语料和性能基准。
- [开发与测试](docs/development.md)：构建、质量门禁及差分测试。

## 许可证

本库的独立 Rust 实现采用 `Apache-2.0 OR MIT` 双许可证：
使用者可以任选 [Apache License 2.0](LICENSE-APACHE) 或 [MIT License](LICENSE-MIT)。

来自 librime 的原始测试夹具和改编的回归断言仍保留
[BSD-3-Clause](tests/LICENSE-BSD-3-CLAUSE) 许可证及原作者版权声明，详见 [NOTICE](NOTICE)。
这些兼容性测试保留在源代码仓库中，不随 crates.io 发布包分发。
