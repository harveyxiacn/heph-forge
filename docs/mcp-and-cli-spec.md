# Heph Forge MCP 与 CLI 规范

> 适用版本：`heph-forge-mcp` / `heph-forge-cli` 0.1.x（工作区 `crates/heph-forge-mcp`、`crates/heph-forge-cli`）。
> 三个前端（MCP、CLI `--json`、HTTP API）共用 `heph_forge_mcp::ops` 中的同一套实现，因此返回的 JSON 字段完全一致。

## 1. 组件

| 组件 | 产物 | 说明 |
|---|---|---|
| `crates/heph-forge-mcp` | 库 `heph_forge_mcp` + 二进制 `heph-forge-mcp` | MCP over stdio 服务器；`ops` 模块提供与传输无关的工具实现 |
| `crates/heph-forge-cli` | 库 `heph_forge_cli` + 二进制 `heph-forge` | clap 子命令；`serve` 内嵌 Axum HTTP 服务与 Three.js 预览页 |

两者只依赖 `heph-forge-core`（库名 `heph_forge`）公开 API，不修改内核。

## 2. MCP 服务器（`heph-forge-mcp` 或 `heph-forge mcp`）

### 2.1 传输

- JSON-RPC 2.0，**每行一条消息**（UTF-8，`\n` 分隔），每条响应写一行紧凑 JSON 并立即 flush。
- **stdout 只输出协议消息**；启动、退出、工具失败等日志一律写 stderr（前缀 `[heph-forge-mcp]`）。
- stdin 关闭（EOF）后正常退出，退出码 0。
- 不支持 JSON-RPC 批量数组（MCP 2025-06-18 已移除批量）；收到数组返回 `-32600`。
- 单行消息上限 16 MiB（`MAX_LINE_BYTES`），超长行被丢弃并返回 `-32600`，会话继续。
- **路径约束**：`forge.build.out` 与 `forge.inspect.path` 必须是相对于**服务器进程工作目录**（根目录）的路径；绝对路径、盘符前缀与 `..` 一律拒绝，且解析符号链接/联接点后仍须位于根目录内。客户端应通过 MCP 配置的 `cwd` 指定工作目录。
- `tools/list`、`resources/list` 不分页（忽略 `cursor`，列表很小）；未声明 `logging` 能力。

### 2.2 生命周期与方法

| 方法 | 说明 |
|---|---|
| `initialize` | 协商协议版本：客户端请求 `2025-06-18` / `2025-03-26` / `2024-11-05` 之一则原样回显，否则返回 `2025-06-18`。返回 `capabilities.tools`、`capabilities.resources`、`serverInfo{name:"heph-forge-mcp",title,version}`、`instructions` |
| `notifications/initialized` | 通知，无响应 |
| `ping` | 返回 `{}` |
| `tools/list` | 返回 4 个工具及其 `inputSchema`、`annotations` |
| `tools/call` | `params.name` + `params.arguments`（对象，可省略） |
| `resources/list` | 列出预设与架构文档资源 |
| `resources/templates/list` | `forge://presets/{name}` |
| `resources/read` | `params.uri` → `contents[0]{uri,mimeType,text}` |

服务器不会主动发请求；客户端发来的 response（含 `result`/`error` 且无 `method`）被静默忽略。

### 2.3 错误约定

| 情况 | 结果 |
|---|---|
| 非法 JSON / 非 UTF-8 | `error.code = -32700`，`id = null` |
| 非对象、缺少 `jsonrpc:"2.0"`、缺少 `method`、`id` 非字符串/整数 | `-32600` |
| 未知方法 | `-32601` |
| `tools/call` 缺 `name`、`arguments` 非对象、未知工具；`resources/read` 缺 `uri` | `-32602` |
| 未知资源 URI | `-32002` |
| **工具执行失败**（参数取值非法、配方无效、I/O 失败等） | 正常 `result`：`{content:[{type:"text",text:<错误信息>}], isError:true}` |

工具成功时：`{content:[{type:"text",text:<格式化 JSON>}], structuredContent:<同一 JSON 对象>, isError:false}`。

### 2.4 工具契约

> 兼容性提示：工具名按产品约定使用点号（`forge.build` 等）。MCP 2025-06-18 未禁止点号，但部分 LLM 工具接口要求名称匹配 `^[a-zA-Z0-9_-]{1,64}$`，个别客户端可能改名或丢弃此类工具；`recipe` 的 `"type": ["object","string"]` 也可能被严格模式客户端拒绝。如遇此类客户端，请以字符串形式传入配方或在客户端侧做名称映射。

#### `forge.presets`
- 入参：`name?: "gate_arch"|"kart_chassis"|"spatial_pedestal"`，`includeRecipes?: boolean = true`
- 出参：`{ presets: [{ name, description, uri: "forge://presets/<name>", recipe? }] }`
- 未知 `name` → `isError:true`。

#### `forge.recipe.validate`
- 入参：`recipe`（**必填**；JSON 对象，或包含配方 JSON 的字符串）
- 出参（配方有效）：`{ valid:true, name, version, materials:[名称…], rootKind, nodeCount }`
- 出参（配方无效）：`{ valid:false, error }` —— 注意这是**成功**的工具调用（`isError:false`），便于 Agent 迭代修改。
- 缺少 `recipe` → `isError:true`。

#### `forge.build`
- 入参：
  - `recipe` 或 `preset`，二者**恰好一个**
  - `lod?: 0|1|2 = 0`
  - `out?: string` —— 根目录内的相对路径，以 `.glb`（大小写不敏感）结尾，父目录必须已存在，存在同名文件时**覆盖**（因此 `annotations.destructiveHint = true`）
  - `includeGlbBase64?: boolean = false` —— 在结果中内联 `glbBase64`（标准带填充 base64）
- 出参：

```json
{
  "name": "kart_chassis",
  "lod": 1,
  "contentHash": "<64 hex，BLAKE3，与 LOD 无关>",
  "glbHash": "<64 hex，本次导出 .glb 字节的 BLAKE3>",
  "glbBytes": 123456,
  "materials": ["…"],
  "stats": {
    "lodTriangles": [l0, l1, l2], "lodVertices": [..], "lodSubmeshes": [..],
    "materials": 4, "hullVertices": 0, "hullTriangles": 0, "simplifiedVertices": 0
  },
  "aabb": { "min": [x, y, z], "max": [x, y, z] },
  "timingsMs": { "total": 0.0, "evaluate": 0.0, "simplify": 0.0, "surface": 0.0, "collider": 0.0, "export": 0.0 },
  "written": "<绝对路径，仅当提供 out>",
  "glbBase64": "<仅当 includeGlbBase64>"
}
```

- 除 `timingsMs` 外所有字段对同一配方 + LOD 逐字节确定。

#### `forge.inspect`
- 入参：`path`（必填，根目录内的相对路径，`.glb` 文件，≤ 256 MiB）
- 出参：`{ valid:true, path, totalLength, jsonLength, binLength, generator, triangles, vertices, meshCount, materialCount, blake3, assetExtras? }`
  - `assetExtras` 为 glTF `asset.extras`（Forge 产出的文件含 `contentHash`、`lod` 等）。
- 结构校验失败 → `isError:true`，信息以 `invalid GLB:` 开头。

### 2.5 资源

| URI | mimeType | 内容 |
|---|---|---|
| `forge://presets/gate_arch` 等 | `application/json` | 内置配方原文 |
| `forge://docs/architecture` | `text/markdown` | `docs/architecture.md`（编译期内嵌） |

### 2.6 客户端配置示例

```json
{
  "mcpServers": {
    "heph-forge": { "command": "heph-forge-mcp", "args": [] }
  }
}
```

或使用 CLI：`"command": "heph-forge", "args": ["mcp"]`。

### 2.7 会话示例

```text
→ {"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"agent","version":"1"}}}
← {"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","capabilities":{...},"serverInfo":{"name":"heph-forge-mcp",...}}}
→ {"jsonrpc":"2.0","method":"notifications/initialized"}
→ {"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"forge.build","arguments":{"preset":"gate_arch","lod":1,"out":"gate.glb"}}}
← {"jsonrpc":"2.0","id":2,"result":{"content":[...],"structuredContent":{"name":"gate_arch","lod":1,...,"written":"/abs/gate.glb"},"isError":false}}
```

## 3. CLI：`heph-forge`

所有命令失败时向 stderr 打印 `error: …` 并以退出码 1 结束；clap 参数错误退出码 2。

| 命令 | 说明 |
|---|---|
| `heph-forge presets [--json]` | 列出预设；`--json` 输出与 `forge.presets` 相同（含配方） |
| `heph-forge new <file.forge.json> [--preset <name>] [--force]` | 新建配方：默认写入一个立方体起步配方（名称取自文件名），`--preset` 复制内置配方；已存在时需 `--force` |
| `heph-forge build <recipe.json> --out <out.glb> [--lod 0\|1\|2] [--json]` | 构建配方文件 |
| `heph-forge build --preset <name> --out <out.glb> [--lod N] [--json]` | 构建内置预设（与 `<recipe>` 互斥） |
| `heph-forge inspect <file.glb> [--json]` | 校验任意 `.glb` 并输出统计；`--json` 与 `forge.inspect` 相同 |
| `heph-forge bench [-n/--iterations 10] [--preset <name>] [--json]` | 多次构建预设，输出 min/median/max 毫秒，并校验内容哈希与 `.glb` 字节一致；不一致时退出码 1 |
| `heph-forge mcp` | 在 stdio 上运行 MCP 服务器（与 `heph-forge-mcp` 相同） |
| `heph-forge serve [--port 47710] [--host 127.0.0.1]` | 启动 HTTP 服务与预览页，Ctrl+C 退出 |

示例：

```bash
cargo run -p heph-forge-cli -- presets
cargo run -p heph-forge-cli -- new my_prop.forge.json --preset kart_chassis
cargo run -p heph-forge-cli -- build my_prop.forge.json --out my_prop.glb --lod 1
cargo run -p heph-forge-cli -- inspect my_prop.glb --json
cargo run -p heph-forge-cli -- bench -n 20
cargo run -p heph-forge-cli -- serve --port 47710   # 打开 http://127.0.0.1:47710/
```

## 4. HTTP API（`heph-forge serve`）

默认只绑定 `127.0.0.1`；需要局域网访问时显式 `--host 0.0.0.0`。HTTP 接口**从不写盘**，且**无身份认证**。请求体上限 8 MiB。构建在 Tokio 阻塞线程池执行，并发构建数受信号量限制（默认 = CPU 逻辑核数），单个构建无超时（内核自身限制节点数、深度与原始三角形数）。

安全约束：
- POST 请求必须带 `Content-Type: application/json`，否则 415（阻止无预检的跨站表单/`text/plain` 请求）。
- 绑定回环地址时，`Host` 头必须是 `localhost` / `127.0.0.1` / `[::1]`（可带端口），否则 403（防 DNS rebinding）；绑定非回环地址时不做 Host 校验。
- Ctrl+C 后最多等待 3 秒关闭仍打开的 keep-alive 连接，然后强制退出。

| 路由 | 方法 | 请求 | 响应 |
|---|---|---|---|
| `/` | GET | — | 预览页（HTML） |
| `/api/health` | GET | — | `{ok:true,name,version}` |
| `/api/presets` | GET | — | 同 `forge.presets`（含配方） |
| `/api/build` | POST | JSON：`recipe`\|`preset`、`lod?`、`includeGlbBase64?` | 同 `forge.build` 出参（无 `written`） |
| `/api/glb` | GET | `?preset=<name>&lod=<0-2>` | `model/gltf-binary` 字节 |
| `/api/glb` | POST | 与 `/api/build` 相同的 JSON | `model/gltf-binary` 字节 |

- `/api/glb` 附带响应头 `x-forge-content-hash`、`x-forge-glb-hash`、`Content-Disposition: attachment; filename="<name>_lod<N>.glb"`。
- 所有错误返回 `{ "error": "…" }`：请求/配方问题为 400（包括请求体中出现 `out`），内部错误为 500。

### 预览页

零构建单页：通过 import map 从 jsDelivr 加载固定版本 `three@0.170.0`（`GLTFLoader`、`OrbitControls`、`RoomEnvironment`），因此浏览器需要能访问该 CDN，并信任其内容（import map 未使用 SRI；离线/内网场景需后续提供本地打包版本）。重复构建时以最新请求为准（较早的在途结果被丢弃），替换模型时释放旧几何体/材质/纹理。功能：预设选择、配方 JSON 编辑（Ctrl/⌘+Enter 构建）、LOD0/1/2 切换、线框切换、统计表、下载 `.glb`。

## 5. 测试矩阵

| 范围 | 位置 |
|---|---|
| ops 单元测试（预设、校验、构建写盘、检查、路径规则、确定性、base64） | `crates/heph-forge-mcp/src/{ops,base64}.rs` |
| 协议单元测试（初始化协商、通知、错误码、tools/resources、分行帧） | `crates/heph-forge-mcp/src/server.rs` |
| 真实二进制 stdio 往返 | `crates/heph-forge-mcp/tests/stdio_roundtrip.rs` |
| CLI presets/new/build/inspect/bench/mcp/错误路径 | `crates/heph-forge-cli/tests/cli.rs` |
| HTTP `/api/presets`、`/api/build`、`/api/glb`、`/`、真实 socket | `crates/heph-forge-cli/tests/http.rs` |

## 6. 已知限制

- `heph-forge-mcp` 通过 `include_str!` 内嵌仓库根目录的 `docs/architecture.md`，因此当前只能在工作区内构建；发布到 crates.io 前需将文档复制进 crate 目录。

质量门禁：`cargo test --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --all -- --check`。
