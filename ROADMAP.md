# zed-unity-debug 开发路线图

> 供 AI 工具或新会话快速恢复上下文使用。最后更新：2026-03-04

---

## 项目定位

Zed 编辑器的 Unity 调试扩展。通过 DAP 协议，使用 `UnityDebug.exe`（来自 vscode-unity-debug）连接 Unity Editor 内置的 Mono Soft Debugger，实现断点、变量查看等调试功能。

## 关键架构决策

| 决策 | 选型 | 原因 |
|------|------|------|
| DAP 适配器 | `UnityDebug.exe` (vscode-unity-debug v3.0.1) | Unity 5.6 使用 Mono 2.x Soft Debugger 协议，`monodbg.exe` (zed-mono-debugger) 不兼容 |
| 二进制分发 | 运行时从 GitHub Release 下载 vsix 并解压 | Zed 扩展不打包原生二进制，运行时下载是社区标准做法 |
| 扩展运行时 | WASM (wasm32-wasip2) | Zed 扩展 API 要求 |
| DAP 请求类型 | `Launch`（而非 `Attach`） | UnityDebug 的设计：用 launch 请求内部实现 attach 到 Unity Editor |

## 文件结构

```
zed-unity-debug/
├── src/lib.rs                      # 扩展主逻辑（WASM 入口）
├── extension.toml                  # 扩展元数据，adapter 名称 = "unity"
├── Cargo.toml                      # Rust 依赖：zed_extension_api = "0.7"
├── debug_adapter_schemas/unity.json # 调试配置 JSON Schema
├── _unity-debug-src/               # UnityDebug C# 源码（Phase D 备用）
│   ├── bin/                        # 编译产物（含 cs/de/es 等资源子目录）
│   └── debugger-libs/              # Mono 调试器库
└── target/                         # Rust 编译输出
```

## 构建命令

```powershell
# cargo 不在 PATH 中，需用完整路径
C:/Users/shifengzhou/.cargo/bin/cargo build --target wasm32-wasip2 --release
```

产物位于 `target/wasm32-wasip2/release/zed_unity_debug.wasm`。

---

## Phase A — 扩展框架搭建 ✅ 已完成

- 创建 `extension.toml`、`Cargo.toml`、`src/lib.rs` 基础结构
- 实现 `zed::Extension` trait：`new()`、`get_dap_binary()`、`dap_request_kind()`
- 定义 `debug_adapter_schemas/unity.json`

## Phase B — Attach Unity Editor ✅ 已完成

- 实现 `get_dap_binary()`：构造 `DebugAdapterBinary`，指定 `UnityDebug.exe` 路径
- 注入 UnityDebug 必需的 `name` 字段（默认 `"Unity Editor"`）
- `dap_request_kind()` 返回 `Launch`（UnityDebug 用 launch 实现 attach）
- 实际验证：attach Unity Editor 成功，断点命中

## Phase C — 二进制自动下载 ✅ 已完成

### 实现内容
- `ensure_binary()`：检查 `bin/UnityDebug.exe` 是否存在，不存在则从 GitHub Release 下载 vsix
- `copy_dir_recursive()`：递归复制 vsix 解压后的 `extension/bin/` 到 `bin/`（含 cs/de/es 等语言资源子目录）
- `to_host_path()`：WASM 沙箱路径 `/D:/...` → Windows 宿主路径 `D:/...`
- 下载 URL：`https://github.com/Unity-Technologies/vscode-unity-debug/releases/download/Version-3.0.1/unity-debug-3.0.1.vsix`

### 核心逻辑（src/lib.rs）
```
ensure_binary()
  ├─ bin/UnityDebug.exe 存在？→ 返回宿主绝对路径
  └─ 不存在 → download_file(vsix, Zip)
               → copy_dir_recursive("unity-debug-vsix/extension/bin", "bin")
               → 清理临时目录
               → 返回宿主绝对路径
```

### 手动验证清单
- [ ] 清空扩展工作目录 `bin/` → 启动调试 → 确认自动下载并解压
- [ ] 再次启动调试 → 确认缓存命中，不重复下载
- [ ] 设置断点 → 确认调试功能正常

---

## Phase D — 自托管修复版 UnityDebug 🔲 按需执行

**触发条件**：当 `UnityDebug.exe` 存在 bug 需要修复时。

### 操作步骤

1. **修改 C# 源码**
   - 源码位于 `_unity-debug-src/`
   - 主要入口是 `MonoDebug/` 目录下的项目

2. **编译**
   ```powershell
   cd _unity-debug-src
   dotnet restore
   # 或使用 MSBuild 编译
   ```

3. **打包上传**
   - 将编译产物（`bin/` 目录下所有文件和子目录）打包为 zip
   - 上传到你自己的 GitHub Release（如 `shifengzhou/unity-debug-bin`）

4. **更新下载 URL**
   - 修改 `src/lib.rs` 中的 `UNITY_DEBUG_DOWNLOAD_URL` 常量
   - 同步更新 `UNITY_DEBUG_VERSION`

5. **重新编译发布**
   ```powershell
   C:/Users/shifengzhou/.cargo/bin/cargo build --target wasm32-wasip2 --release
   ```

### 注意事项
- 自托管 Release 的 zip 内部结构可能与 vsix 不同，需同步调整 `ensure_binary()` 中的解压路径
- vsix 结构：`<zip-root>/extension/bin/...`
- 自托管 zip 建议保持相同结构，或调整 `src_dir` 路径

---

## Phase E — 发布到 Zed 扩展市场 🔲 待执行

### 前提条件
- Phase C 手动验证全部通过
- 扩展功能稳定

### 操作步骤

1. **推到独立 GitHub 仓库**
   ```powershell
   cd D:/zed-unity-debug
   git init
   git add src/ extension.toml Cargo.toml Cargo.lock debug_adapter_schemas/
   # 注意：不要提交 _unity-debug-src/、target/、bin/
   git commit -m "Initial: Unity debug extension for Zed"
   git remote add origin https://github.com/shifengzhou/zed-unity-debug.git
   git push -u origin main
   ```

2. **Fork zed-industries/extensions**
   ```powershell
   gh repo fork zed-industries/extensions --clone
   ```

3. **添加子模块并更新配置**
   ```powershell
   cd extensions
   git submodule add https://github.com/shifengzhou/zed-unity-debug.git extensions/unity-debug
   ```
   在 `extensions.toml` 中添加：
   ```toml
   [unity-debug]
   submodule = "extensions/unity-debug"
   version = "0.1.0"
   ```

4. **提交 PR**
   ```powershell
   git checkout -b add-unity-debug
   git add .
   git commit -m "Add Unity Debug extension"
   gh pr create --title "Add Unity Debug extension" --body "..."
   ```

5. **等待审核**
   - Zed 团队审核 → 合并 → 自动发布到扩展市场
   - 审核周期不可控

### 风险
| 风险 | 影响 | 缓解措施 |
|------|------|----------|
| GitHub Release 在中国大陆访问慢 | 首次下载 ~24MB 可能超时 | Phase D 中可改用国内镜像/自托管 |
| Zed 扩展 API 版本更新 | `zed_extension_api` 接口变更 | 关注 Zed changelog，及时适配 |
| PR 审核周期长 | 延迟上架 | 可先通过 `dev extensions` 本地使用 |

---

## 技术备忘

### WASM 沙箱路径转换
Zed 扩展运行在 WASM 沙箱中，`std::env::current_dir()` 返回的路径格式为 `/D:/Users/...`（多一个前导 `/`）。`to_host_path()` 负责去除前导 `/`，转为 Windows 可识别的 `D:/Users/...`。

### vsix 解压结构
```
unity-debug-vsix/          ← download_file 的 directory_name 参数
└── extension/
    └── bin/
        ├── UnityDebug.exe  ← 主程序
        ├── Mono.Cecil.dll
        ├── ...
        ├── cs/             ← 资源子目录（需递归复制）
        ├── de/
        ├── es/
        └── ...
```

### zed_extension_api 关键接口
- `download_file(url, dir_name, file_type)` — 下载并解压到 `dir_name/`
- `DownloadedFileType::Zip` — vsix 本质是 zip
- `DebugAdapterBinary` — 返回给 Zed 的 DAP 配置
- `StartDebuggingRequestArgumentsRequest::Launch` — UnityDebug 用 launch 实现 attach
