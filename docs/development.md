# 开发与测试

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
见 [兼容性记录](compatibility.md)。

## 目录组织

- src/compiler.rs：链接器、有序编译计划、资源图与兼容构建器。
- src/yaml/：保留指令顺序的 YAML 事件解析。
- src/node.rs、src/patch.rs、src/path.rs：共享值模型、补丁语义与路径操作。
- tests/：原生差分夹具、独立回归、真实配置源摘要及验证工具。

现有公开接口不得因新增编译方式而发生破坏性变化。计划相关测试涵盖显式/相对引用、自动补丁隔离、缺失资源、错误与循环依赖。
