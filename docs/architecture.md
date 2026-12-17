# 架构 14 · Heph Forge：Rust 版 AI 原生建模与资产锻造系统

> 状态：设计 v0.1 · 2026-12-17 · 仅设计，未实现 · 决策依据 [ADR-0009](../adr/0009-heph-forge-and-aaa-tier.md)（已接受）
> 所属：新子系统 `heph-forge`（纯 Rust 内核，可独立于引擎使用，Apache-2.0 OR MIT 开源）、`heph-forge-mcp`（`forge.*` 工具集）、`forge` CLI、Forge Studio（桌面）与 Forge Web（浏览器预览）。
> 关联：[architecture/04 渲染](04-rendering.md)（Tier 0/1/2 与 Meshlet 格式）· [architecture/05 世界生成](05-world-generation.md) · [architecture/09 资产管线](09-asset-pipeline.md) · [architecture/12 数据与项目格式](12-data-and-project-format.md) · [ADR-0002 确定性契约](../adr/0002-determinism-contract.md) · [ADR-0003 文本优先格式](../adr/0003-text-first-project-format.md) · [ADR-0004 修订](../adr/0004-agent-gateway-and-revisions.md) · [ADR-0007 证据门禁](../adr/0007-evidence-gated-changes.md) · [product/01 PRD](../product/01-vision-prd.md) §5.15
>
> **标注约定**：【事实】= 公开资料可核实的现状；【推断】= 基于结构分析的判断，需实测；【设计】= 本文提出的方案；【目标】= 待 ForgeBench（§21.3）验证的指标。本文所有对比数字均为量级估算，**发布前必须由可复现基准替换**，不得作为对外宣传口径。

---

## 0. 结论先行（给决策者的 10 条）

1. **可行，而且值得做。** Rust 生态已具备建模内核所需的关键积木（`meshopt` 簇切分与简化、`parry3d` 凸包/凸分解、`gltf` 读写、等值面提取、鲁棒几何谓词、`rayon` 并行、`wgpu`/`naga` 计算着色器），缺的是**一个以“配方 IR + 确定性 + Agent 接口”为中心把它们组织起来的产品**。这正是 Heph Forge 的定位。
2. **Heph Forge 不是“Rust 重写 Blender”。** 它是“**面向 Agent 与管线的无头资产锻造厂**”：输入是文本配方，输出是可直接进引擎的游戏就绪资产（网格 + UV + LOD + Meshlet + 碰撞体 + PBR 贴图 + 来源基因）。它与 Blender 是**分工**而非替代关系。
3. **完胜区（结构性优势，不是调优能追平的）**：冷启动与常驻内存（库级内核 vs 完整 DCC 进程）、单进程内多 Agent 并发求值、**跨平台字节级可复现**、配方即源码的 Git diff/合并、无任意代码执行的安全模型、可嵌入引擎/WASM/浏览器、宽松许可（非 GPL）、生成即带游戏约束校验（可走性、碰撞预算、纹素密度）。
4. **持平区**：单个重型几何操作的原始速度。Blender 核心是 C/C++，4.5 起布尔已有 Manifold 求解器【事实】；Forge 在单次 1M 三角形布尔上**不应宣称**大幅领先，优势来自“去掉 Python/上下文/撤销栈/依赖图/进程启动”的**调度开销**和**并发密度**。
5. **落后区（应桥接 Blender，而不是追赶）**：数字雕刻（多分辨率/动态拓扑/百万面笔刷）、手工重拓扑、角色绑定与权重绘制、关键帧动画、Grease Pencil、Cycles 级路径追踪、影视级布料/流体解算、成熟插件生态与美术手感。
6. **边界**：**glTF 2.0 是“交付格式”**（进入引擎的唯一运行时网格格式，Forge 原生读写）；**OpenUSD 是“交换与合成格式”**（与 Blender/Houdini/Omniverse 互通，Forge 原生写 USDA、USDC 与组合引擎走可选旁路）；**Blender 是“手工精修工位”**，其产出以“密封源资产（sealed source）”身份进入 Forge 配方，再由 Forge 完成 LOD/Meshlet/碰撞/烘焙。
7. **确定性是可达成的，代价可控**：Rust 不会自动合成 FMA、基础 `f32` 四则与 `sqrt` 在 x86-64/AArch64/WASM 上 IEEE-754 正确舍入【事实】。只要禁止超越函数走平台 libm、禁止近似倒数平方根、禁止依赖 HashMap 迭代序和非确定并行归约、输出前规范量化，Forge 用硬件 `f32` 即可达到跨平台**字节一致**（D-byte），无需全程软浮点 `DF32`。GPU 只用于预览与加速，规范产物以 CPU 参考路径为准。
8. **Forge 是 Tier 2（3A 档）的前置条件**：Meshlet 簇 DAG、HLOD、虚拟纹理页、破坏预切碎块、凸分解碰撞，本质上都是**资产侧的离线计算**。没有一体化锻造管线，3A 档的运行时特性会被资产供给卡死。
9. **对 Agent 的关键差异是“测量而非截图”**：每次 `forge.eval` 返回结构化测量（面数、流形性、包围盒、纹素密度、LOD 误差、Meshlet 数、碰撞体数、可走面占比、违规规则码），截图只是可选附件——与 PRD 原则 4“测量先于图像”一致。
10. **范围控制**：F1（P1）只交付内核 + 原语/CSG/SDF + 半边编辑 + glb + LOD + 凸包 + MCP 核心；生成器、材质图、USD、Studio 在 F2（P2）；Meshlet DAG、破坏、大规模高模烘焙在 F3（P3）。

---

# 第 1 部分 · 可行性与架构对比研究

## 1. 问题定义：Agent 需要什么样的建模工具

Agent 做 3D 资产时的真实工作循环是：**写意图 → 生成 → 测量 → 判断 → 局部修改 → 再生成 → 证明完成**。这对工具提出了七条硬需求：

| # | 需求 | 含义 | 传统 DCC 的典型摩擦【推断】 |
|---|---|---|---|
| N1 | 可调用 | 每个能力都是带 Schema 的命令，参数可校验、错误可行动 | 操作依赖 UI 上下文（活动对象/选中/视图区），脚本需伪造上下文 |
| N2 | 可复现 | 同配方 + 同版本 → 同字节；才能内容寻址缓存与证据比对 | 工程文件含指针/时间戳/缓存，导出受隐式状态影响 |
| N3 | 可并发 | 多个 Agent / 大批变体同时生成，互不污染 | 全局单例数据 + 解释器锁 → 只能多进程 |
| N4 | 可 diff | 修改能在代码审查里读懂、能三方合并 | 工程文件为二进制 |
| N5 | 可度量 | 结果以数字回答“对不对、好不好、贵不贵” | 以视口截图和人工判断为主 |
| N6 | 安全 | Agent 产出的“配方”不应等于任意代码执行 | 脚本即 Python 全权限 |
| N7 | 游戏就绪 | 输出直接满足引擎预算与玩法约束 | 需串联多个插件/手工步骤 |

## 2. Blender 作为 Agent 后端：优势与摩擦

**优势（必须尊重）【事实】**：GPL 开源、跨平台、建模/雕刻/UV/绑定/动画/渲染全栈；Geometry Nodes 提供强大的程序化建模（场/属性体系）；`bpy` 自 3.4 起提供 PyPI 模块形态，可无头运行；4.5 起布尔有 Manifold 求解器；glTF 与 USD 导入导出内建；社区与教程极为庞大；已有多个社区 MCP 桥让 Agent 驱动 Blender。

**作为 Agent 批处理后端时的结构性摩擦**：

| 摩擦 | 根因 | 后果 |
|---|---|---|
| 启动重 | 完整 DCC 进程：初始化 Python、注册全部 RNA/算子/插件、加载默认场景 | 每任务冷启动开销显著；为摊销只能维护常驻 worker 池 |
| 常驻内存高 | 每个进程独占一份完整运行时与 `bpy.data` | N 个 Agent ≈ N 份进程内存 |
| 并发受限 | `bpy.data` 是进程级全局状态；`bpy` 非线程安全；Python GIL | 并发 = 多进程，进程间无法共享几何缓存 |
| 上下文依赖 | 大量 `bpy.ops` 算子依赖窗口/区域/活动对象上下文 | 无头脚本脆弱，错误多为“poll() failed”类，Agent 难以自修 |
| 非字节可复现 | `.blend` 按内存块序列化并记录旧指针地址；导出器输出受场景隐式状态、版本、插件影响 | 无法用哈希判断“是否真的变了”，缓存与证据比对失效 |
| 不可 diff | `.blend` 是二进制；Geometry Nodes 树存在 `.blend` 内 | 审查只能看截图；合并冲突无法解决 |
| 安全面大 | 生成物是 Python 脚本，全权限执行 | 提示注入 → 任意代码执行（与 [agent/05](../agent/05-safety-security-governance.md) 的威胁模型冲突） |
| 许可 | GPL-2.0-or-later；常见解读认为使用 `bpy` API 的插件属衍生作品（非法律意见） | 不能把 Blender 内核**链接进**引擎发行物；只能进程隔离调用 |
| 游戏就绪链路长 | LOD、Meshlet、凸分解、纹素密度、引擎材质映射需多个插件或自写脚本 | 管线脆弱，版本漂移 |

> 结论：Blender 是**最强的人类 DCC 之一**，但它被设计为“交互式、全功能、单用户会话”，而 Agent 管线需要“无状态函数、批量、可复现、可并发、受限权限”。这是**架构目标不同**，不是 Blender 做得不好。

## 3. 维度对比

### 3.1 总表

| 维度 | Blender（无头 `blender -b` / `bpy` 模块） | Heph Forge | 判定 |
|---|---|---|---|
| 冷启动 | 秒级量级（`--factory-startup` 下亚秒到数秒，视机器与插件）【推断】 | 库内调用 ≈ 0；`forge` CLI 进程 < 30 ms【目标】 | **Forge 完胜** |
| 常驻内存（空载） | 百 MB 量级/进程【推断】 | 内核 < 20 MB；每并发作业按需分配，几何量决定【目标】 | **Forge 完胜** |
| 多 Agent 并发 | 多进程池；无共享缓存 | 单进程多作业 + 共享只读内容寻址缓存；`rayon` 作业窃取 | **Forge 完胜** |
| 字节复现 | 不保证 | D-byte 契约 + CI 矩阵（x86-64 / AArch64 / WASM） | **Forge 完胜** |
| 源格式 | 二进制 `.blend` | 规范 JSON `*.forge.json`（ADR-0003），语义 diff | **Forge 完胜** |
| 一体化游戏就绪烘焙 | 插件拼装 | 内建 UV→LOD→Meshlet→碰撞→PBR→KTX2→glb 单次求值 | **Forge 完胜** |
| 安全 | 脚本全权限 | 声明式、有界 IR；无任意代码；资源预算 | **Forge 完胜** |
| 嵌入性 | 独立进程；不可进浏览器 | 库 / CLI / MCP / WASM（浏览器内求值） | **Forge 完胜** |
| 许可 | GPL | Apache-2.0 OR MIT | **Forge 完胜**（对引擎嵌入而言） |
| 单个重型操作原始速度 | C/C++ 内核，已高度优化 | Rust，同量级 | **持平**（不宣称领先） |
| 程序化建模表达力 | Geometry Nodes 极强 | 配方 IR 首版弱于 GN，聚焦游戏资产常用子集 | **Blender 领先**（F1–F2） |
| 雕刻 / 重拓扑 / 绑定 / 动画 / 路径追踪 | 业界一流 | 不做或仅做自动化子集 | **Blender 完胜 → 桥接** |
| 生态与学习资料 | 极大 | 从零起步 | **Blender 完胜** |

### 3.2 启动速度与常驻内存

- **差异来源【推断】**：Blender 启动要初始化 Python 解释器、注册数千个 RNA 属性与算子、加载插件、构建默认场景与依赖图；`bpy` 模块形态同样加载完整运行时。Forge 是一组无全局状态的 Rust 库：`forge` CLI 启动只做参数解析与内核初始化（无解释器、无插件扫描、无 UI 注册）。
- **意义**：对“每个作业一个进程”的 CI/Serverless/Agent 沙箱模式，启动开销直接决定吞吐；对“常驻 worker 池”模式，空载内存决定一台机器能放多少并发。
- **测量方法（ForgeBench `B-start`/`B-mem`）**：同机、冷/热缓存各 30 次，记录 p50/p95 墙钟与峰值 RSS；Blender 使用 `--factory-startup --background --python-expr "pass"` 作为最小基线，Forge 使用 `forge eval --recipe empty.forge.json`。结果写入证据包，不在文档中硬编码。

### 3.3 多 Agent 并发无头生成

```
Blender 模式（N 个 Agent）                    Forge 模式（N 个 Agent）
┌─Agent1─┐ ┌─Agent2─┐ … ┌─AgentN─┐            ┌─Agent1─┐ ┌─Agent2─┐ … ┌─AgentN─┐
   │          │             │                      └─────┬────┴───────────┘
 blender#1  blender#2 … blender#N               heph-forge-mcp（单进程，多会话）
 (各自 bpy.data，各自内存，无共享)                 │
                                                 求值器：rayon 作业窃取池（核数）
                                                 共享只读缓存：节点输出按 (op,参数,输入哈希) 内容寻址
                                                 每作业：预算（时间/内存/面数）+ 可取消
```

- **吞吐模型【推断】**：设批量生成 `M` 个道具变体，单变体纯几何计算时间为 `t`，核数 `C`。
  - Blender 进程池：总时间 ≈ `M × (t + t_overhead) / min(C, P)`，`P` 受内存限制（`P ≤ RAM / RSS_blender`），`t_overhead` 含场景重置、上下文与算子调度、导出器开销（常驻池）或进程启动（一次性进程）。
  - Forge：总时间 ≈ `M × t × (1 − h) / C`，`h` 为缓存命中率——变体通常只改少数参数，共享子图（如同一套门窗构件、同一材质图）命中率高，这是多进程模式**结构上拿不到**的收益。
- **并发语义与协作**：配方是项目内文本文件，多 Agent 并发修改走引擎既有的修订/租约/三方合并（ADR-0004）；Forge 求值本身是纯函数，**不存在“两个 Agent 抢同一个场景”**的问题。
- **隔离**：每作业独立 arena 分配与预算；作业崩溃（内核缺陷）只影响该作业——内核以 `catch_unwind` 包裹，返回 `HEPH-INTERNAL-FORGE-PANIC` 与最小复现配方。

### 3.4 确定性字节复现

**为什么 Blender 做不到（不是 bug，是设计）**：`.blend` 按内存块转储并记录旧地址；导出结果依赖场景隐式状态（单位、变换应用与否、修改器求值顺序、插件版本）；多线程求值的浮点归约顺序不固定；没有“同输入必同字节”的契约与测试。

**Forge 的 D-byte 契约【设计】**（规范产物 = 同配方 + 同输入资产哈希 + 同 Forge 版本 → 同字节，跨 x86-64 / AArch64 / WASM）：

| 规则 | 做法 |
|---|---|
| 浮点 | 硬件 `f32`/`f64` 四则与 `sqrt`（IEEE 正确舍入）；**禁止** `mul_add`、近似 `rsqrt`/`rcp` 指令、`fast-math` 类优化；超越函数（sin/cos/exp/log/pow/atan2）使用 `heph-math` 的确定性实现，不走平台 libm |
| SIMD | 允许逐通道 IEEE 运算（SSE2/NEON/WASM SIMD128）；禁止水平归约的不定顺序；归约固定为成对树形顺序 |
| 并行 | 数据并行按**固定分块**执行，块结果按块序号归并；任何依赖调度顺序的结果视为缺陷（CI 用 1/2/8/64 线程对比哈希） |
| 容器 | 禁止 `HashMap` 迭代序进入输出；使用 `IndexMap`/`BTreeMap` 或排序后输出 |
| 随机 | 只有命名流 `Rng::stream("forge/<node>/<purpose>", seed)`（与 [architecture/05](05-world-generation.md) 一致）；无系统熵 |
| 输出规范化 | 顶点位置按配方声明的量化网格（默认 2⁻¹⁶ m，可选 `KHR_mesh_quantization`）量化；索引按确定顺序；glb 无时间戳、生成器字段固定、JSON 键排序、缓冲 4 字节对齐 |
| GPU | 只用于预览与加速候选；规范产物的贴图烘焙走 CPU 参考路径（同 refraster 思路，见 [architecture/04](04-rendering.md) §6）；GPU 路径输出标记 `determinism: "perceptual"` |
| 版本 | `forgeContract` 版本号写入产物；内核算法变更若改变字节，必须升版本并提供迁移报告（首个差异节点） |

三级确定性：**D-byte**（字节一致，规范产物）、**D-geom**（几何容差一致：Hausdorff ≤ ε，用于外部导入资产重处理）、**D-perceptual**（像素/感知容差，用于 GPU 预览）。每个产物在来源基因中声明自身等级。

### 3.5 非破坏性文本配方与 Git Diff

配方是 DAG：节点 = 算子 + 参数；边 = 类型化端口。修改一个参数就是一行 diff：

```diff
   "window_row": {
     "op": "arch.window_array",
     "in": { "wall": "facade_south.out" },
-    "params": { "count": 4, "spacing": 1.8, "style": "arched" }
+    "params": { "count": 5, "spacing": 1.5, "style": "arched" }
   },
```

- `forge.diff` 在文本 diff 之上给出**语义 diff**：哪些节点变了 → 哪些下游节点失效 → 产物几何差异（面数变化、Hausdorff 距离、包围盒变化、材质槽变化、碰撞体变化），并可选附前后缩略图。
- **非破坏性**：手工/Agent 的局部修改不是“改网格”，而是追加 `override` 节点（按语义选择器定位，见 §10.4），上游参数变化后覆盖仍能重放——这是解决 Blender“应用修改器后不可回退”和 CAD“拓扑命名问题”的关键。
- 合并：两个 Agent 改不同节点 → 文本级自动合并；改同一节点同一参数 → 走 ADR-0004 冲突流程，`forge.diff` 提供两种结果的测量对比供裁决。

### 3.6 自动 UV / LOD / Meshlet / 碰撞体 / PBR 一体化烘焙

| 步骤 | Blender 常见做法【推断】 | Forge（单次 `forge.eval` 内，带测量） |
|---|---|---|
| UV | Smart UV Project / 手工缝合；打包靠插件 | 基于接缝启发（曲率/硬边/材质边界）的图表分割 + LSCM/ABF 参数化 + 确定性打包；输出纹素密度报告 |
| LOD | Decimate 修改器逐级手工 | 二次误差度量简化链（保 UV 缝/法线/材质边界），按屏幕误差自动选级，输出每级误差 |
| Meshlet | 无原生概念 | 簇切分（≤ 128 顶点 / 128 三角）+ 分组简化构建簇 DAG（Tier 2 虚拟几何格式） |
| 碰撞体 | 手工摆放凸体或插件凸分解 | 原语拟合（盒/球/胶囊）→ 凸包 → 近似凸分解；按预算选最少凸体；量化到引擎 sim 域 |
| PBR | 节点材质 + 烘焙设置（Cycles 烘焙，慢且需 GPU 配置） | 程序化材质图在 CPU 参考路径求值到贴图；高→低模烘焙法线/AO/曲率/ID；输出 KTX2 + `*.material.json` |
| 导出 | glTF 导出器（参数众多） | 规范 glb（固定扩展集）+ 来源基因 + 测量报告 |

**一体化的真正价值不是“少点几下”，而是“预算是全局的”**：Forge 能在同一求值中权衡“LOD0 面数 vs 法线贴图分辨率 vs 碰撞体数 vs Meshlet 数”，并在超预算时给出可行动建议（规则码 + 建议参数），这是分散插件链拿不到的。

### 3.7 安全与治理

- 配方 IR **不是图灵完备语言**：无任意循环/递归（`repeat` 节点有静态上限）、无 I/O（输入资产以内容哈希声明，由宿主注入）、无网络、无系统调用。
- 资源预算：每次求值声明 `budget {timeMs, memMb, maxTris, maxNodes}`，超限返回 `HEPH-POLICY-FORGE-BUDGET` 与超限节点。
- 外部内容（导入的 glb/usd 的名称、注释、extras）全部标记 `untrusted`，不被解释为指令（对齐 FR-M4）。
- 对比：让 Agent 写 `bpy` 脚本 = 让 Agent 获得宿主 Python 全权限；在 [agent/05](../agent/05-safety-security-governance.md) 的威胁模型下只能放在一次性容器内执行，成本更高。

## 4. Blender 做不到（或极难做到）而 Forge 可以做到的事

| # | 能力 | 为什么 Blender 难 | Forge 如何做到 |
|---|---|---|---|
| X1 | **同配方跨平台字节一致**，可用哈希做缓存键与证据 | 无契约；`.blend` 含地址；导出依赖隐式状态 | D-byte 契约 + CI 矩阵 |
| X2 | **配方即源码**：PR 中审查参数级 diff、三方合并 | `.blend` 二进制 | 规范 JSON + `forge.diff` 语义 diff |
| X3 | **单进程内数十个 Agent 会话并发**，共享子图缓存 | 全局状态 + GIL | 纯函数求值 + 内容寻址缓存 |
| X4 | **在浏览器/WASM 内求值**（Web Studio 实时调参、用户端生成变体） | 无法运行于浏览器 | 内核无 I/O、无线程强依赖，`wasm32` 一等目标 |
| X5 | **嵌入引擎运行时**做受控的运行时生成（如程序化关卡道具），并保证与离线产物一致 | GPL + 体积 + 进程模型 | 库形态 + 宽松许可 + D-byte |
| X6 | **玩法感知建模**：生成时校验门洞 ≥ 角色胶囊、楼梯坡度 ≤ 可走角、平台可达、碰撞预算 | DCC 不知道游戏规则 | 读取项目的角色控制器/导航参数作为约束，违规返回规则码 |
| X7 | **测量优先的结构化反馈**：每次求值返回 JSON 测量与规则诊断 | 反馈以视口为主 | 测量是求值的一等输出 |
| X8 | **稳定语义选择器 + 血统 ID**：上游改参数后，局部覆盖仍命中“同一个”面/边 | 网格索引随拓扑变化 | 每个元素携带 `(节点, 局部序号, 生成规则)` 血统标签（§10.4） |
| X9 | **全局预算求解**：在面数/贴图/碰撞/Meshlet 之间自动权衡 | 插件分散 | 一体化管线 + 预算节点 |
| X10 | **证据门禁集成**：资产变更自动产生证据（测量、差异、规则），解除 Claim | 无此概念 | 直接接入 ADR-0007 证据包 |
| X11 | **无任意代码执行的生成**，可安全地接受不可信来源的配方 | Python 全权限 | 有界声明式 IR + 预算 |
| X12 | **变体扫描**：一次请求生成参数空间的 N 个变体并按测量排序/筛选 | 需自写循环 + 多进程 | `forge.batch`（笛卡尔/拉丁超立方/种子扫描）+ 测量排序 |

## 5. 客观边界：哪里完胜、哪里持平、哪里应桥接

| 场景 | 推荐工具 | 理由 |
|---|---|---|
| 程序化建筑、模块化套件、城镇填充 | **Forge 完胜** | 参数化 + 变体 + 可走性约束 + LOD/碰撞一体 |
| 硬表面道具（箱子、桶、栏杆、管线、灯具、家具、武器外形） | **Forge 完胜** | CSG/倒角/阵列/扫掠 + 自动 UV/烘焙 |
| 岩石、悬崖、洞穴、地形贴花网格 | **Forge 完胜** | SDF + 噪声 + 等值面 + 高→低烘焙 |
| 载具外壳与可拼装部件（与物理参数联动） | **Forge 胜** | 部件化生成 + 碰撞/质量属性与 [architecture/03](03-simulation-physics-vehicles.md) 对齐；造型精修仍可交给 Blender |
| 破坏预切碎（Voronoi 碎块 + 内表面材质 + 碎块碰撞） | **Forge 完胜** | 与 Tier 2 破坏系统同一格式 |
| 外部资产的批量“游戏化”（LOD、Meshlet、碰撞、压缩、纹素密度统一） | **Forge 完胜** | 无头、批量、可复现 |
| 单个重型布尔/重网格化 | 持平 | 两者均为原生代码；选离数据最近者 |
| 风格化角色、生物、英雄资产造型 | **Blender**（或 ZBrush 等）→ 桥接 | 雕刻与艺术判断 |
| 角色绑定、权重、动画、表情 | **Blender** → glTF/USD 桥接 | Forge 仅做自动化子集（自动 LOD 保权重、骨骼重定向在引擎动画系统） |
| 影视级布料/流体/烟雾解算与烘焙 | **Blender/Houdini** → 缓存导入 | 非游戏实时需求 |
| 宣传图/离线路径追踪 | **Blender Cycles** | Forge 只有预览渲染 |

## 6. 与 Blender / OpenUSD / glTF 2.0 的边界

### 6.1 格式角色

| 格式 | 在体系中的角色 | Forge 支持 |
|---|---|---|
| `*.forge.json` | **源（Source of Truth）**：可 diff 的生成配方 | 原生 |
| glTF 2.0（`.glb`） | **交付（Delivery）**：唯一进入引擎运行时的网格容器 | 原生读写；固定扩展集：`KHR_materials_*`（clearcoat/sheen/emissive_strength 等）、`KHR_texture_basisu`、`KHR_mesh_quantization`、`EXT_meshopt_compression`；私有扩展 `HEPH_forge_provenance`、`HEPH_meshlets`、`HEPH_collision`（引擎外的查看器可安全忽略） |
| OpenUSD（`.usda`/`.usdc`） | **交换与合成（Interchange）**：与 Blender/Houdini/Omniverse 等互通；层与变体表达覆盖 | 原生写 USDA（文本，可 diff）；USDC 读写与完整组合（composition）引擎**不自研**，经可选旁路 `forge-usd-bridge`（调用官方 OpenUSD 库的独立进程） |
| OBJ / PLY / STL | 简单几何输入（扫描、CAD 导出） | 只读导入 |
| `.blend` | **不读不写** | 通过 Blender 自身导出 glTF/USD 交互 |
| FBX | 不内置 | 沿用 [architecture/09](09-asset-pipeline.md) 的 `heph-blender-bridge` 插件转换为 glTF |

### 6.2 往返工作流

```mermaid
flowchart LR
  R["*.forge.json 配方（源）"] -->|forge.eval| G["游戏就绪 .glb + 测量 + 基因"]
  G -->|heph asset import| E["引擎内容寻址存储"]
  R -->|forge.export usd| U["base.usda"]
  U -->|人工精修| B["Blender"]
  B -->|导出 glTF/USD| S["sealed 源资产（哈希锁定）"]
  S -->|import 节点 + override| R
```

- **密封源资产（sealed source）**：外部工具产出的网格以内容哈希进入配方的 `import` 节点，Forge **不尝试反推其参数**，只在其下游继续做 LOD/Meshlet/碰撞/烘焙/材质映射。上游 Blender 文件更新 → 新哈希 → 下游自动重算，变化由 `forge.diff` 报告。
- **覆盖层**：若精修只针对生成物的局部（如手工调整屋檐），推荐做法是在 Blender 中只编辑并导出该部件，Forge 用 `replace_part` 覆盖节点按语义选择器替换；全量导回仅作为退路（此时该资产降为 sealed，参数化链在此截断，`forge.critic` 给出提示）。
- **诚实声明**：依赖 USD 稀疏覆盖层（sparse override）实现“Blender 改动自动回写配方参数”**不在承诺范围**——Blender 的 USD 导出以完整层为主【推断】，且几何覆盖与参数化重算之间没有通用语义映射。
- **Blender 插件（可选，F3）**：`heph-forge-blender`（GPL，独立仓库、进程隔离）只做三件事：在 Blender 中预览/求值配方（调用 `forge` CLI）、把选中对象导出为 sealed 源并写回配方 `import` 节点、显示 Forge 测量面板。Forge 内核**不链接** Blender 任何代码。

## 7. 可行性：Rust 生态盘点与风险

| 能力 | 可用积木（2026 年末状态，【推断】需选型复核） | 策略 |
|---|---|---|
| 簇切分 / 简化 / 顶点缓存优化 / 压缩 | `meshopt`（meshoptimizer 绑定，含 meshlet 构建与简化） | 直接采用；固定版本，纳入 D-byte 矩阵 |
| 凸包 / 凸分解 / 碰撞几何 | `parry3d`（含凸包与 V-HACD 风格分解） | 采用 + 自研预算化选择层；必要时引入 CoACD 类算法（自研） |
| 鲁棒布尔 | Manifold（C++，有 Rust 绑定）；纯 Rust 实现成熟度不足 | F1 以 FFI 绑定 Manifold 为参考实现，同时自研纯 Rust 网格排列布尔（为 WASM 体积与确定性）；两者交叉验证 |
| 精确谓词 | `robust`（Shewchuk 自适应谓词） | 采用 |
| 等值面 | `fast-surface-nets`、Marching Cubes / Dual Contouring 实现 | 自研统一 SDF 采样层，提取器可插拔 |
| UV 参数化 / 打包 | xatlas（C++，有绑定）；纯 Rust LSCM 实现较少 | F1 自研 LSCM + 打包（确定性、可 WASM），xatlas 作为质量参照 |
| glTF | `gltf` / `gltf-json` | 读用社区库；写用自研规范写出器（字节稳定） |
| USD | 无成熟纯 Rust 完整实现 | 自研 USDA 写出器；USDC 与组合走旁路进程 |
| GPU 计算 | `wgpu` + `naga`（WGSL） | 预览与加速；不进入规范产物 |
| 并行 | `rayon` | 固定分块 + 有序归并封装 |
| B-rep/CAD 参考 | `truck`、Fornjot（Rust CAD 内核） | 仅作设计参考；Forge 首版不做 NURBS/B-rep |
| 网格处理参考 | Blender BMesh、OpenMesh、CGAL、libigl | 学习其数据结构与算法，不链接 GPL/LGPL 代码 |

**主要风险**：

| # | 风险 | 等级 | 缓解 |
|---|---|---|---|
| K1 | 鲁棒布尔是“深坑”（退化、共面、自交） | 高 | Manifold 绑定兜底；SDF 布尔作为降级路径；输入流形性门禁；模糊测试语料 |
| K2 | 配方 IR 表达力不足，Agent 被迫绕路 | 中 | 以 20 个真实资产类目做覆盖测试；`mesh.ops` 低层算子兜底；每季度按缺口扩展 |
| K3 | 确定性被第三方 C/C++ 依赖破坏 | 中 | 依赖纳入 D-byte 矩阵；不满足者只能用于预览路径 |
| K4 | 美术质量“程序化味”重 | 中 | 风格预设库 + 高质量材质图 + 修边/磨损/倒角默认开启；人类精修通道（§6.2） |
| K5 | 范围蔓延成“又一个 DCC” | 高 | 非目标清单（§24）+ ADR-0009 约束；雕刻/绑定/动画明确桥接 |
| K6 | 团队投入挤占引擎主线 | 中 | F1 只做内核最小集；生成器逐类目增量；与 `heph-procgen` 合并避免重复建设 |

---

# 第 2 部分 · Heph Forge 核心架构设计

## 8. 设计原则

1. **配方是源，网格是缓存**：产物永远可由配方重算；产物入内容寻址存储，配方入 Git。
2. **纯函数求值**：`eval(recipe, inputs{hash→bytes}, forgeContract) → (artifacts, measurements, diagnostics)`；无全局状态、无 I/O、无时钟。
3. **测量是一等输出**：每个节点都产生测量；规则（Critic）在测量上运行。
4. **游戏就绪优先**：默认管线终点是“引擎可直接导入且满足预算”，而不是“好看的网格”。
5. **与引擎同一套契约**：规范 JSON、错误码七类别、规则码、修订、证据、来源基因全部沿用引擎规范。
6. **可独立使用**：不依赖引擎即可通过 CLI/MCP 使用，服务任何引擎（Godot/Unity/Unreal/Three.js）——这是开源社区采用的前提。

## 9. 总体架构

```
┌──────────────────────────── 客户端 ─────────────────────────────┐
│ Agent（MCP）  │  forge CLI  │  Forge Studio（Tauri）│ Forge Web（WASM+Three.js）│ Heph Studio / heph-asset │
└───────┬───────┴──────┬──────┴──────────┬──────────┴──────────┬─────────┴──────────┬──────────┘
        │              │                 │                     │                    │
  heph-forge-mcp   heph-forge-cli    （同协议：forge.* 命令）    heph-forge-wasm      库直接调用
        └──────────────┴─────────┬───────┴─────────────────────┴────────────────────┘
                                 ▼
┌──────────────────────── heph-forge（纯 Rust 内核）────────────────────────┐
│ forge-ir      配方 Schema、规范化、哈希、参数/变体、选择器、覆盖             │
│ forge-eval    DAG 调度、内容寻址缓存、增量、预算/取消、确定性并行             │
│ forge-mesh    半边网格、属性层、编辑算子、细分、重网格、焊接                   │
│ forge-csg     鲁棒布尔（网格排列 + 精确谓词）、Manifold 参考绑定（可选特性）   │
│ forge-sdf     SDF 原语/组合/变形/噪声、等值面提取（MC / DC / Surface Nets）    │
│ forge-gen     生成器：arch / prop / rock / vehicle / fracture / scatter-kit   │
│ forge-uv      图表分割、LSCM、打包、纹素密度                                   │
│ forge-mat     程序化 PBR 材质图（CPU 参考 + WGSL 加速）、高→低模烘焙          │
│ forge-lod     简化链、HLOD 合并、Impostor（八面体）                           │
│ forge-meshlet 簇切分、分组简化、簇 DAG（Tier 2）                               │
│ forge-collide 原语拟合、凸包、近似凸分解、预算选择                              │
│ forge-io      glb 规范写出/读取、USDA 写出、OBJ/PLY/STL 读取、KTX2 编码        │
│ forge-measure 测量与规则（Critic）、语义 diff                                   │
└───────────────────────────────────────────────────────────────────────────┘
        依赖：heph-math（确定性超越函数、向量）、heph-schema（注册表生成 Schema/文档）
        禁止依赖：tokio、std::fs、std::time、rand、wgpu（wgpu 只在 forge-mat 的可选 gpu 特性中）
```

- **与引擎的关系**：`heph-forge` 是引擎仓库内的一组 crate（实现期落在 `crates/heph-forge*`），同时以独立开源发行物形式发布；引擎侧 `heph-asset` 把 Forge 作为**内建导入器 + 内建 Provider**；原 `heph-procgen` 的网格/纹理生成器改为 Forge 预设配方库（音效与天空预设保留在 `heph-procgen`），见 §22。
- **确定性域**：Forge 属于新的 **asset 域**（离线，D-byte），既不是 sim-core 也不是 cosmetic。产物中进入模拟的部分（碰撞体、导航相关几何）在引擎导入时量化为 `Fix32`/`DF32` 表示并进入资产哈希。

## 10. 配方 IR（`*.forge.json`）

### 10.1 结构

```json
{
  "$schema": "heph://schemas/forge.recipe/1",
  "forgeContract": "2027.1",
  "name": "props.crate_military",
  "units": "m",
  "seed": "0x51ed",
  "params": {
    "size":   { "type": "vec3", "default": [1.0, 0.8, 0.8], "min": [0.3,0.3,0.3], "max": [3,3,3] },
    "wear":   { "type": "f32",  "default": 0.35, "min": 0, "max": 1 },
    "stencil":{ "type": "enum", "values": ["none","arrow","number"], "default": "number" }
  },
  "nodes": {
    "body":    { "op": "prim.box", "params": { "size": {"$param":"size"}, "bevel": 0.02, "segments": 2 } },
    "slats":   { "op": "mesh.array", "in": { "mesh": "plank.out" }, "params": { "count": 5, "axis": "x", "fit": {"$ref":"body.bounds.x"} } },
    "plank":   { "op": "prim.box", "params": { "size": [0.08, 0.84, 0.82], "bevel": 0.008 } },
    "shell":   { "op": "csg.union", "in": { "a": "body.out", "b": "slats.out" } },
    "handles": { "op": "csg.subtract", "in": { "a": "shell.out", "b": "handle_cut.out" } },
    "handle_cut": { "op": "prim.capsule", "params": { "radius": 0.03, "length": 0.18 }, "xform": { "t": [0, 0.25, 0.41], "rEuler": [0, 0, 90] }, "mirror": "z" },
    "uv":      { "op": "uv.auto", "in": { "mesh": "handles.out" }, "params": { "texelDensity": 512, "padding": 4 } },
    "mat":     { "op": "mat.graph", "ref": "materials/painted_wood_military.forgemat.json", "params": { "wear": {"$param":"wear"} } },
    "lods":    { "op": "lod.chain", "in": { "mesh": "uv.out" }, "params": { "screenErrorPx": [1, 4, 12], "minRatio": 0.1 } },
    "collider":{ "op": "collide.auto", "in": { "mesh": "handles.out" }, "params": { "maxHulls": 1, "prefer": "box" } },
    "out":     { "op": "out.glb", "in": { "lods": "lods.out", "material": "mat.out", "collider": "collider.out" },
                 "params": { "quantize": "2^-16", "meshopt": true, "ktx2": "uastc" } }
  },
  "budget": { "timeMs": 2000, "memMb": 256, "maxTris": { "lod0": 3000 } },
  "constraints": [ { "rule": "forge-texel-density-range", "min": 384, "max": 768 } ],
  "overrides": []
}
```

- **规范化**：沿用 ADR-0003 规范 JSON（键排序、数字最短往返表示、LF）；`forge.recipe.validate` 回写规范形式。
- **类型化端口**：`mesh`、`sdf`、`curve`、`points`、`material`、`texture`、`lods`、`meshlets`、`collider`、`scalar/vec`、`selection`；连线类型不符报 `HEPH-CONTRACT-TYPE-MISMATCH`（带 pointer）。
- **引用**：`"$param"` 引用配方参数；`"$ref"` 引用其它节点的**测量值**（如 `body.bounds.x`），形成数据依赖；`ref` 引用其它配方文件（子配方/材质图），按内容哈希锁定。
- **有界性**：`repeat`/`array` 有静态上限（默认 ≤ 4,096 实例）；子配方嵌套深度 ≤ 16；无递归引用（`HEPH-CONTRACT-CYCLE`）。

### 10.2 算子目录（首版分组）

| 组 | 代表算子 |
|---|---|
| `prim.*` | box / sphere / cylinder / capsule / cone / torus / plane / grid / polygon-extrude / text（字体轮廓） |
| `curve.*` | polyline / bezier / catmull-rom / arc / offset / resample / profile（截面库） |
| `mesh.*` | extrude / inset / bevel（边/顶点，宽度+段数+轮廓）/ loop-cut / bridge / subdivide（Catmull-Clark/Loop）/ weld / mirror / array / sweep（曲线扫掠）/ lathe / solidify / smooth / decimate / remesh（体素/各向同性）/ triangulate / normals（硬边阈值/加权法线）/ deform（lattice/bend/twist/taper/noise） |
| `csg.*` | union / subtract / intersect / slice（平面切割）/ split-by-plane |
| `sdf.*` | 原语、平滑并/差/交、域重复、扭曲、位移噪声、`sdf.mesh`（提取器 mc/dc/surface-nets + 尖锐特征保持） |
| `sel.*` | 语义选择器（§10.4） |
| `uv.*` | auto / project（盒/平面/柱/球/三平面）/ pack / trim-sheet 映射 |
| `mat.*` | graph（材质图）/ bake（高→低）/ atlas |
| `lod.*` / `meshlet.*` / `collide.*` | 见 §15–§17 |
| `gen.*` | 生成器（§13） |
| `import` | 密封源资产（glb/usd/obj/ply/stl，按哈希） |
| `out.*` | glb / usda / material-json / report |

### 10.3 参数、变体与种子

- `params` 声明类型、默认值、范围与语义标签（`"semantic": "height.m"`），供 Agent 理解与 `forge.batch` 扫描。
- `variants`：命名参数集（如 `"damaged"`、`"winter"`），导出为 glTF 多资产或 USD `variantSet`。
- 种子只经命名流派生；改变配方结构不影响无关节点的随机序列（流名包含节点 ID），保证局部修改的局部影响。

### 10.4 语义选择器与血统 ID（解决“拓扑命名问题”）

- **血统标签**：每个面/边/顶点携带 `lineage = (originNodeId, ruleTag, localKey)`。例：`gen.arch` 产生的窗框面带 `ruleTag:"window.frame"`、`localKey:"floor2/bay3/left"`。布尔、细分、倒角等算子按确定规则**传播**血统（新生面继承“来源面 + 派生规则”）。
- **选择器**（`sel.*`）按语义而非索引定位：`byTag("roof")`、`byLineage("facade_south/window.*")`、`byNormal({dir:[0,1,0], maxAngle:15})`、`byMaterial`、`byBounds`、`byCurvature`、组合 `and/or/not`、`grow/shrink`。
- **覆盖（overrides）**：`{"target": {"sel": ...}, "op": "mesh.bevel", "params": {...}}`；上游变化后若选择器结果为空或数量突变，返回诊断 `forge-override-orphaned` / `forge-override-drift`（带前后数量），而不是静默错改。
- **唯一性**：同一血统键在同一产物内唯一，供 `forge.diff` 做元素级对应与覆盖稳定性测试。

### 10.5 约束与玩法感知

`constraints` 引用规则码，部分规则读取**项目上下文**（经宿主注入，非 I/O）：角色胶囊（半径/高度/可跨步高/最大坡度，来自 [architecture/03](03-simulation-physics-vehicles.md) 角色控制器设置）、导航代理参数、项目纹素密度标准、性能预算（来自 `budget.set`）。例：`forge-door-clearance`（门洞 ≥ 胶囊 + 余量）、`forge-stair-walkable`（踏步高度 ≤ stepHeight、坡度 ≤ maxSlope）、`forge-collider-budget`、`forge-texel-density-range`、`forge-nonmanifold`、`forge-degenerate-tris`、`forge-uv-overlap`、`forge-lod-error-exceeded`。

## 11. 求值器（`forge-eval`）

- **调度**：拓扑排序 → 就绪节点入 `rayon` 池；节点内部数据并行使用固定分块封装（§3.4）。
- **内容寻址缓存**：键 = `blake3(op, 规范化参数, 输入产物哈希…, forgeContract)`；值 = 节点产物（序列化后可落盘到 `.heph/forge-cache/`，引擎下复用 `.heph/assets/objects/` 的存储层）。进程内为共享只读 `Arc`，多会话共享。
- **增量**：参数修改只失效下游；`forge.eval {dryRun:true}` 返回将重算的节点列表与估计成本。
- **预算与取消**：每节点检查协作式取消点；超时/超内存在节点边界中止并返回已完成部分的测量。
- **可观测性**：每节点耗时、内存峰值、缓存命中，输出为 `forge.profile`（与引擎 `profile.*` 风格一致）。
- **WASM**：单线程降级（或 `wasm-bindgen-rayon` + `SharedArrayBuffer` 可用时多线程）；结果字节与原生一致（D-byte 矩阵包含 `wasm32`）。

## 12. 几何内核

### 12.1 半边网格（`forge-mesh`）

- 结构：顶点/半边/面/边的索引数组（SoA），`u32` 句柄 + 代际计数防悬垂；支持多边形面（n-gon）编辑，导出前三角化；边界与非流形用显式标记处理（导入数据允许非流形，编辑算子要求局部流形并报 `forge-nonmanifold`）。
- 属性层：位置（`f32`，规范输出前量化）、法线（分裂法线/硬边）、多套 UV、顶点色、切线（MikkTSpace 兼容算法）、材质 ID、血统标签、权重（蒙皮权重透传，不做绑定编辑）、自定义标量（供生成器写入如“磨损遮罩”）。
- 不变量检查：每个算子后（调试/CI 档）运行拓扑一致性校验；发布档仅在 `out.*` 前运行。

### 12.2 CSG 布尔（`forge-csg`）

- 主路径：基于**精确谓词 + 网格排列（mesh arrangement）**的鲁棒布尔：三角形对求交（自适应精度）→ 交线插入与重三角化 → 内外分类（广义缠绕数 / 射线奇偶）→ 选择与缝合 → 血统传播。
- 参考实现：可选特性 `manifold` 通过 FFI 调用 Manifold，用于交叉验证与在纯 Rust 路径失败时兜底（兜底结果标记 `backend:"manifold"` 并纳入确定性矩阵）。
- 降级路径：对严重退化输入，`csg.* {fallback:"sdf"}` 转 SDF 求值后重提取（损失尖锐边，诊断中声明）。
- 输入门禁：非水密输入先 `mesh.repair`（补洞/焊接/去重叠）；失败报 `HEPH-BUILD-FORGE-NONMANIFOLD`。

### 12.3 SDF 与等值面（`forge-sdf`）

- SDF 表达式树（原语、平滑布尔、域操作、噪声位移）在 CPU 上以区间算术 + 八叉树自适应采样；GPU 加速仅用于预览。
- 提取器：Marching Cubes（简单稳健）、Dual Contouring（尖锐特征，QEF 求解）、Surface Nets（平滑、低面数）；提取后自动 `mesh.remesh`/`decimate` 到目标面数。
- 用途：岩石/悬崖/洞穴/有机道具、布尔降级、高模生成（随后烘焙到低模）。

### 12.4 编辑算子

见 §10.2 `mesh.*`。所有算子均：纯函数、参数带范围、传播血统、产出测量（面数变化、最小边长、最小角、是否流形）。

## 13. 参数化生成器（`forge-gen`）

| 生成器 | 输入（摘要） | 输出 | 内建约束 |
|---|---|---|---|
| `gen.arch.building` | 占地多边形、层数/层高、立面语法（开间/窗/门/阳台/檐口）、屋顶类型、风格预设、内部可选（楼层板/楼梯/门洞） | 外壳 + 可选内部 + 模块化部件实例表 + 碰撞 + 导航提示 | 门洞/楼梯可走性、窗台高度、楼层闭合 |
| `gen.arch.kit` | 网格尺寸（如 2 m 网格）、风格 | 墙/角/门/窗/楼梯/地板模块套件（对齐 snapping 规范） | 模块边界对齐误差 = 0（量化网格上） |
| `gen.prop.*` | 类目参数（crate/barrel/fence/railing/pipe/lamp/bench/shelf/door/sign…） | 道具 + 变体 | 类目尺寸合理区间（规则表） |
| `gen.rock` / `gen.cliff` / `gen.cave` | 尺寸、地质风格（层理/风化/碎裂）、噪声参数 | 高模 SDF → 低模 + 烘焙贴图 | 底面贴地、碰撞简化 |
| `gen.vehicle.body` | 底盘尺寸、轮距/轴距、车身风格曲线、部件开关 | 车身/轮/内饰占位部件 + 部件碰撞 + 质量属性建议 | 与 [architecture/03](03-simulation-physics-vehicles.md) 车辆参数一致（轮位、离地间隙） |
| `gen.fracture` | 输入网格、碎块数/种子/冲击点分布、内表面材质 | 碎块网格 + 内表面 UV + 每块凸体 + 碎块连接图 | 碎块体积和 = 原体积（容差）、最小碎块尺寸 |
| `gen.scatter.kit` | 生态/风格 | 小型散布物（石子、碎屑、草丛卡片）供世界生成散点使用 | 面数与实例预算 |

- 城镇/聚落级布局仍属 [architecture/05](05-world-generation.md)（`*.settlement.json` 调用 `gen.arch.*` 作为子配方）；地形高度场与水文仍属 `heph-worldgen`。Forge 负责“物件级几何”，worldgen 负责“世界级布局”。

## 14. 程序化 PBR 材质图（`forge-mat`）

- 文件：`*.forgemat.json`（规范 JSON DAG）。节点类：噪声（Perlin/Simplex/Worley/FBM/域扭曲，确定性实现）、图案（砖/瓦/木纹/板材/编织/六边形）、形状、梯度与曲线、混合与遮罩、法线/高度转换、网格感知输入（曲率、AO、位置梯度、厚度、血统/材质 ID、边缘磨损遮罩）、PBR 输出（baseColor/metallic/roughness/normal/AO/emissive/height + clearcoat/sheen 扩展通道）。
- 求值：CPU 参考路径产出规范贴图（D-byte）；`gpu` 特性下 WGSL 计算着色器实时预览（D-perceptual）。CI 比较两路径的感知差异以发现分歧。
- **高→低模烘焙**：射线投射（笼体/距离自动估算）烘焙切线空间法线、AO、曲率、厚度、ID、位置；CPU BVH 参考实现，GPU 加速可选。
- 输出：KTX2（UASTC/ETC1S，可配）+ 引擎 `*.material.json`（映射到 `heph::pbr`/`pbr_clearcoat`/`pbr_cloth` 等，见 [architecture/04](04-rendering.md) §3.2）+ glTF `KHR_materials_*`。
- 风格预设：写实磨损、手绘风格化、低多边形平涂、像素风贴图——直接服务 Tier 0/1/2 的不同美术方向。

## 15. UV 与纹素密度（`forge-uv`）

- 图表分割：硬边/曲率/材质边界/血统边界作为接缝候选，最小化接缝长度与拉伸；生成器可直接提供“设计接缝”（如木板长边）。
- 参数化：LSCM（默认）/ 角度保持（可选）；拉伸度测量。
- 打包：确定性装箱（按面积降序 + 稳定排序键），支持旋转 90°、目标纹素密度、padding、UDIM（Tier 2 大资产）。
- 报告：纹素密度均值/方差/超限面占比、UV 利用率、重叠检测。

## 16. LOD / Meshlet / Impostor 与三层渲染的对应

| 渲染档（见 [architecture/04](04-rendering.md)） | Forge 默认产物 |
|---|---|
| **Tier 0**（2D / Web / Three.js / WebGL2） | 低面数 LOD + 贴图图集 + 可选八面体 Impostor；精灵烘焙（`out.sprite`：多角度渲染为 2D 精灵表，服务 2.5D/2D 项目） |
| **Tier 1**（原生 wgpu S 档） | 3–4 级 LOD 链（按屏幕误差）+ `lodGroup` 组件数据 + KTX2 |
| **Tier 2**（原生 3A HD 档） | **Meshlet 簇 DAG**（`HEPH_meshlets`）+ HLOD 代理 + 虚拟纹理页友好的 UDIM/图集 + 破坏碎块 |

- **LOD 链**：二次误差简化（保 UV 缝/法线/材质边界/血统边界），每级记录几何误差（世界单位）与推荐屏幕误差阈值。
- **Meshlet 簇 DAG（`forge-meshlet`）**：① 把网格切成簇（≤ 128 顶点、≤ 128 三角，空间紧凑）；② 相邻簇按图划分分组（每组约 4 簇），组内锁定外边界后简化到约一半三角形，再重新切成簇；③ 递归直到根；④ 每簇记录包围球、法线锥、父/子误差（单调保证），供运行时按屏幕误差选择“切割”。格式写入 glb 私有扩展 `HEPH_meshlets`（簇顶点/索引重映射 + DAG 层级表 + 误差），并给出 `meshopt` 压缩。
- **HLOD**：对生成器产出的建筑群/套件，`lod.hlod` 合并远距代理（合并网格 + 合并图集），供大世界流式使用。

## 17. 碰撞体（`forge-collide`）

- 流程：原语拟合（OBB/球/胶囊/圆柱，按体积误差选优）→ 若误差超阈值则凸包（Quickhull）→ 仍超阈值则近似凸分解（V-HACD 风格体素化 + 合并，或 CoACD 风格切割）→ **按预算选择**最少凸体使体积/表面误差最小。
- 输出：`HEPH_collision` 扩展（原语参数或凸体顶点，凸体顶点数 ≤ 64）+ 引擎 `collider` 组件数据；引擎导入时量化到 sim 域（`Fix32`/`DF32`），量化后的数据进入资产哈希，保证 sim 确定性不受 Forge 浮点细节影响。
- 测量：体积误差、表面 Hausdorff、凸体数、总顶点数；规则 `forge-collider-budget`、`forge-collider-thin`（薄片穿透风险）。
- 静态环境可选三角网格碰撞（`trimesh`），动态体禁止（规则 `forge-dynamic-trimesh`）。

## 18. 输出与引擎集成（`forge-io`）

- **glb 规范写出器**：固定字段序、无时间戳、`asset.generator = "heph-forge/<forgeContract>"`、缓冲视图对齐；扩展集见 §6.1；`HEPH_forge_provenance` 记录配方哈希、参数、种子、输入资产哈希、产物哈希、确定性等级。
- **USDA 写出**：`Xform`/`Mesh`/`GeomSubset`/`UsdPreviewSurface` 材质、`variantSet`（对应配方变体）、`customData` 中的来源基因；USDC 与读取经 `forge-usd-bridge`。
- **引擎导入**：`heph asset import *.forge.json` 直接把配方当作源资产（`*.import.json` 中 `importer: "forge"`），烹饪时求值；`provenance.jsonl` 记录 `source:"forge"`、配方哈希与 `forgeContract`（对齐 [architecture/09](09-asset-pipeline.md) §4 与 FR-F6 基因）。

## 19. Agent 接口：MCP 工具集 `forge.*`

> 作为引擎工具目录的第 16 个按需包 `forge`（同时可由独立 `heph-forge-mcp` 服务器单独暴露）。工具描述目标 ≤ 1.3k tokens（按需加载，不进入核心 30 工具常驻预算）。登记到 [agent/02](../agent/02-tool-catalog.md) 属后续同步项（见 ADR-0009）。

| 工具 | 作用 | 写入？ |
|---|---|---|
| `forge.recipe.create` | 从模板/生成器创建配方（返回规范 JSON 与首轮测量） | 是（修订） |
| `forge.recipe.patch` | 对配方做 JSON Patch / 参数修改；自动校验 + 增量求值 | 是（修订） |
| `forge.recipe.validate` | Schema、类型、环、有界性、选择器语法检查 | 否 |
| `forge.recipe.explain` | 用结构化摘要解释配方（节点职责、关键参数、依赖），供 Agent 上下文压缩 | 否 |
| `forge.eval` | 求值（`dryRun`、`budget`、`nodes` 子集、`variant`）；返回产物哈希 + 测量 + 诊断 | 否（产物进缓存） |
| `forge.measure` | 对节点/产物运行测量集（拓扑、尺寸、UV、LOD 误差、Meshlet、碰撞、材质、预算） | 否 |
| `forge.critic` | 运行 `forge-*` 规则（含玩法感知规则），返回规则码 + 修复建议参数 | 否 |
| `forge.preview` | 多视角缩略图/转台/线框/UV/碰撞叠加（GPU 或 refraster 后端，标注后端） | 否 |
| `forge.diff` | 两个修订/变体的语义 diff + 几何/测量差异 + 可选对比图 | 否 |
| `forge.select` | 试运行语义选择器，返回命中数量、包围盒、预览 | 否 |
| `forge.generator.list` / `forge.generator.schema` | 列出生成器与其参数 Schema（按需） | 否 |
| `forge.batch` | 参数扫描/种子扫描生成 N 个变体，按测量排序筛选 | 否（可选落盘为变体） |
| `forge.material.graph` | 创建/修改材质图（等价 recipe.patch 的材质特化） | 是 |
| `forge.bake` | 高→低模烘焙 | 否（产物进缓存） |
| `forge.import` | 把外部 glb/usd/obj 注册为 sealed 源并生成 import 配方 | 是 |
| `forge.export` | 导出 glb / usda / 精灵表 / 报告 到项目路径 | 是 |
| `forge.cache.stats` | 缓存命中、占用、清理建议 | 否 |

**返回示例（`forge.eval` 摘要）**：

```json
{
  "artifact": "blake3:7c1e…",
  "determinism": "byte",
  "timing": { "totalMs": 41, "cacheHit": 0.62 },
  "measure": {
    "lod0": { "tris": 2840, "manifold": true, "boundsM": [1.0, 0.8, 0.8] },
    "lods": [ { "tris": 2840, "errM": 0 }, { "tris": 910, "errM": 0.004 }, { "tris": 260, "errM": 0.019 } ],
    "uv": { "texelDensity": { "mean": 509, "p05": 470, "p95": 548 }, "overlap": 0 },
    "collider": { "kind": "box", "hulls": 1, "volumeErr": 0.03 },
    "material": { "textures": 3, "resolution": 1024, "format": "ktx2-uastc" }
  },
  "diagnostics": []
}
```

- **错误码**（遵守七类别，不新增类别）：`HEPH-CONTRACT-FORGE-UNKNOWN-OP`、`HEPH-CONTRACT-FORGE-SELECTOR-EMPTY`、`HEPH-BUILD-FORGE-EVAL-FAILED`、`HEPH-BUILD-FORGE-NONMANIFOLD`、`HEPH-BUILD-FORGE-CSG-DEGENERATE`、`HEPH-POLICY-FORGE-BUDGET`、`HEPH-IO-FORGE-USD-BRIDGE-UNAVAILABLE`、`HEPH-INTERNAL-FORGE-PANIC`（登记到 [specs/03](../specs/03-error-codes.md) 属后续同步项）。
- **规则码**：`forge-*` 前缀（见 §10.5、§17）。
- **策略**：`forge.*` 写工具受 `heph.policy.json` 的写权限与路径白名单约束；`forge.batch` 受并发与预算上限约束。

## 20. 产品形态

| 形态 | 说明 | 阶段 |
|---|---|---|
| 库（crates） | 引擎内建导入器/Provider；第三方可嵌入 | F1 |
| `forge` CLI | `forge eval / measure / diff / batch / export / bench`；CI 友好（退出码 + JSON 输出） | F1 |
| `heph-forge-mcp` | 独立 MCP 服务器（stdio），不需要引擎即可让任何 Agent 使用 | F1 |
| Forge Web | WASM 内核 + Three.js 预览（复用 `@heph/three-bridge` 的渲染适配）：配方编辑器 + 参数面板 + 实时预览 + 测量面板；可作为引擎 `apps/web-studio` 的一个面板 | F2 |
| Forge Studio | Tauri 桌面应用（与 Heph Studio 同栈，ADR-0006）：节点图视图 + 文本视图双向同步、视口（wgpu）、测量/规则面板、覆盖编辑（在视口中选面 → 生成语义选择器 + override 节点）、Blender 往返入口 | F2 |
| Blender 插件 | `heph-forge-blender`（GPL，独立仓库，进程隔离） | F3 |

> 人类在 Forge Studio 中的每次操作都编译为配方编辑（与 PRD 原则 7 一致：人类与 Agent 同一通道）。

## 21. 确定性、测试与基准

### 21.1 测试分层

- 单元：每个算子的拓扑不变量、血统传播、参数边界；精确谓词与布尔的退化语料（共面、共边、零面积、自交）。
- 属性测试/模糊：随机原语组合 + 随机布尔序列，断言水密性与体积关系（`|A∪B| = |A|+|B|−|A∩B|`，容差内）。
- 黄金产物：50 个参考配方（覆盖全部生成器与材质图），字节哈希锁定。
- 覆盖稳定性：对参考配方做上游参数扰动，断言 override 命中数量与位置稳定。

### 21.2 D-byte 矩阵

`{x86_64-windows, x86_64-linux, aarch64-macos, aarch64-linux, wasm32} × {threads: 1, 2, 8, 64}` 对黄金配方求值，产物哈希必须全部相等；任何差异阻断合并，并输出首个分歧节点。

### 21.3 ForgeBench（与 Blender 的公开对比基准）

| 编号 | 任务 | 指标 |
|---|---|---|
| B-start | 空作业冷/热启动 | p50/p95 墙钟 |
| B-mem | 空载与典型作业峰值 RSS | MB |
| B-prop-1k | 生成 1,000 个道具变体（含 UV/LOD/碰撞/glb） | 墙钟、峰值内存、每变体成本 |
| B-agents-16 | 16 个并发 Agent 会话各做 20 次“改参数→求值→测量” | p50/p95 往返、总内存 |
| B-repro | 同配方 5 平台 × 4 线程数 | 字节一致率（目标 100%） |
| B-bool | 标准布尔语料（含退化） | 成功率、耗时（与 Blender Manifold 求解器对照，**预期持平**） |
| B-gameready | 外部 200 个 glb 批量游戏化 | 墙钟、LOD 误差、碰撞误差、纹素密度合规率 |

- Blender 对照组使用其官方无头模式与等价脚本（脚本开源于基准仓库）；结果、硬件与版本写入证据包；**只公开可复现结果**。

## 22. 与引擎其它子系统的关系

| 子系统 | 关系 |
|---|---|
| `heph-asset`（[architecture/09](09-asset-pipeline.md)） | Forge 作为内建导入器（`importer:"forge"`）与内建 Provider；烹饪缓存共用内容寻址存储 |
| `heph-procgen` | 网格与纹理生成器迁移为 Forge 预设配方库（保持“本地、免费、确定”承诺）；天空与音效预设保留 |
| `heph-worldgen`（[architecture/05](05-world-generation.md)） | worldgen 负责高度场/水文/布局；聚落与散点调用 Forge 生成器作为子配方；配方基因（FR-F6）统一格式 |
| `heph-render`（[architecture/04](04-rendering.md)） | Tier 0 精灵/Impostor、Tier 1 LOD、Tier 2 Meshlet DAG/HLOD/虚拟纹理页均由 Forge 供给 |
| 物理与破坏（[architecture/03](03-simulation-physics-vehicles.md)） | 碰撞体与碎块由 Forge 生成，引擎导入时量化进入 sim 域 |
| 证据（ADR-0007） | `forge.eval/measure/critic/diff` 结果可作为资产类 Claim 的证据项 |
| Three.js 桥（ADR-0008） | Forge Web 复用渲染适配；`web-threejs` 导出使用 Tier 0 产物 |

## 23. 路线图

| 阶段 | 对应引擎阶段 | 交付 | 出口条件 |
|---|---|---|---|
| **F0** 设计冻结 | P0 末 | 配方 Schema v1、算子目录 v1、D-byte 契约、ForgeBench 脚本 | ADR-0009 落地项完成 |
| **F1** 内核 MVP | P1 | IR/求值器/缓存、半边网格 + 基础编辑、CSG（纯 Rust + Manifold 参考）、SDF + Surface Nets/MC、UV auto、LOD 链、凸包/原语碰撞、glb 写出、`forge` CLI、`heph-forge-mcp` 核心 8 工具 | B-repro 100%；B-prop-1k 完成；50 个黄金配方 |
| **F2** 生成器与形态 | P2 | `gen.arch.*`/`gen.prop.*`/`gen.rock`、材质图 + 高→低烘焙、凸分解、USDA 写出、`forge.*` 全部工具、Forge Web、Forge Studio、`heph-procgen` 迁移 | B-agents-16、B-gameready 公开；PlayAgent 可在生成的建筑内完成导航任务 |
| **F3** 3A 供给 | P3 | Meshlet 簇 DAG（`HEPH_meshlets`）、HLOD、`gen.fracture`、`gen.vehicle.body`、UDIM/虚拟纹理页、`forge-usd-bridge`、Blender 插件 | Tier 2 基准场景资产 100% 由 Forge 产出或经 Forge 游戏化 |
| **F4** 生态 | P4 | 第三方算子插件（WASM 沙箱）、共享配方库、风格预设市场 | — |

## 24. 非目标与开放问题

**非目标**：数字雕刻；手工重拓扑工具；骨骼绑定与权重绘制；关键帧动画编辑；NURBS/B-rep CAD 建模；离线路径追踪渲染；影视级布料/流体解算；读写 `.blend`；自研完整 OpenUSD 组合引擎。

**开放问题**：

1. 纯 Rust 鲁棒布尔达到 Manifold 级稳健性的时间成本——若 F1 末成功率差距 > 1%，是否接受 WASM 中也带 Manifold（体积 + 构建复杂度）？
2. 配方 IR 是否提供 TypeScript 语法糖（编译为 JSON IR，复用 ADR-0005 的 TS 工具链）？倾向：F2 评估，JSON 仍为唯一源。
3. 第三方生成式 3D（文本到网格）模型产出如何进入：作为 sealed 源 + Forge 游戏化（当前倾向），还是 Forge 内置“重拓扑到配方”？
4. Meshlet DAG 格式是否争取提交为 glTF 社区扩展（`EXT_meshlets` 类）以利于生态？
5. Forge 独立发行的品牌与治理（基金会/仓库归属）。

---

## 附录 A · 术语

| 术语 | 含义 |
|---|---|
| 配方（recipe） | `*.forge.json`，生成资产的声明式 DAG，源码 |
| 产物（artifact） | 配方求值结果，内容寻址，可重算 |
| 密封源（sealed source） | 外部工具产出、以哈希锁定、不可参数化的输入网格 |
| 血统（lineage） | 网格元素的稳定语义身份，用于选择器与覆盖 |
| D-byte / D-geom / D-perceptual | Forge 三级确定性 |
| Meshlet 簇 DAG | 分层簇与误差单调的简化层级，Tier 2 虚拟几何的资产格式 |
| `forgeContract` | Forge 算法契约版本，改变字节输出必须升版 |
