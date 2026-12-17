# Heph Forge

> **AI-Agent-Native、纯 Rust 编写的开源程序化 3D 建模软件与资产锻造引擎。**
> 毫秒级无头并发生成、逐字节确定性复现、自动法线/UV/LOD/3D 凸包碰撞体烘焙，一键输出标准 `.glb` (glTF 2.0) / `.obj` / `.usda`，原生对接 [Hephaestus Engine](https://github.com/harveyxiacn/hephaestus-engine) 与 Three.js / Blender 生态。

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

---

## 核心特性

- **毫秒级无头并发**：纯 Rust（`#![forbid(unsafe_code)]`），单模型（含 SDF Marching Cubes + LOD0/1/2 + 3D 凸包 + `.glb`）仅需 **10–35 ms**，常驻内存数十 MB，轻松支撑几十个 AI Agent 并发建模。
- **声明式文本配方（`*.forge.json`）**：天然适配 Git Diff、AI Agent 直接生成与参数迭代，同配方多次导出 `.glb` 逐字节一致（BLAKE3 内容寻址）。
- **引擎就绪一体化管线**：一次构建同时输出多级 LOD、平滑/硬边法线、盒式投影 UV、精确 AABB 与 3D 凸包碰撞体、PBR 材质与标准二进制 `.glb`。
- **独立运行 + 引擎原生集成**：既可作为独立建模软件（`heph-forge` CLI / MCP 服务器 / Web 3D 交互建模工坊）使用，也可直接作为库与服务嵌入 **Hephaestus Engine**。

## 快速开始

```bash
# 运行全部测试
cargo test --workspace

# 启动交互式 Web 3D 建模工坊或 CLI 导出
cargo run -p heph-forge-cli -- presets
cargo run -p heph-forge-cli -- build --preset kart_chassis --out kart_chassis.glb
cargo run -p heph-forge-cli -- serve --port 47710
```

## 架构文档与贡献者

- 深度可行性研究与架构设计：[docs/architecture.md](docs/architecture.md)
- 贡献者（Human + Multi-Agent Vibe Coding 团队）：[CONTRIBUTORS.md](CONTRIBUTORS.md)
- 开源许可：**MIT** 或 **Apache-2.0**
