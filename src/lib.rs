use std::fs;

use zed_extension_api::{
    self as zed, DebugAdapterBinary, DebugTaskDefinition, DownloadedFileType,
    StartDebuggingRequestArguments, StartDebuggingRequestArgumentsRequest,
    Worktree,
};
use zed_extension_api::serde_json::{self, Value};

/// GitHub Release 下载地址（vsix 本质是 zip）
const UNITY_DEBUG_VERSION: &str = "3.0.1";
const UNITY_DEBUG_DOWNLOAD_URL: &str =
    "https://github.com/Unity-Technologies/vscode-unity-debug/releases/download/Version-3.0.1/unity-debug-3.0.1.vsix";

struct UnityDebugExtension;

impl UnityDebugExtension {
    /// 将 WASM 沙箱内的路径转为 Windows 宿主绝对路径
    fn to_host_path(wasm_path: std::path::PathBuf) -> String {
        let mut path = wasm_path.to_string_lossy().to_string();
        // WASM 路径开头可能有多余的 / 前缀（如 /D:/...）
        if path.starts_with('/') && path.chars().nth(2) == Some(':') {
            path.remove(0);
        }
        path
    }

    /// 递归复制目录（含子目录），处理 vsix 中 cs/de/es 等资源目录
    fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) -> Result<(), String> {
        fs::create_dir_all(dst)
            .map_err(|e| format!("创建目录 {} 失败: {e}", dst.display()))?;

        let entries = fs::read_dir(src)
            .map_err(|e| format!("读取目录 {} 失败: {e}", src.display()))?;

        for entry in entries {
            let entry = entry.map_err(|e| format!("遍历文件失败: {e}"))?;
            let src_path = entry.path();
            let dst_path = dst.join(entry.file_name());

            if src_path.is_dir() {
                Self::copy_dir_recursive(&src_path, &dst_path)?;
            } else {
                fs::copy(&src_path, &dst_path)
                    .map_err(|e| format!("复制 {} 失败: {e}", src_path.display()))?;
            }
        }
        Ok(())
    }

    /// 确保 UnityDebug.exe 存在于扩展工作目录，不存在则自动下载
    fn ensure_binary(&self) -> Result<String, String> {
        let exe_rel = "bin/UnityDebug.exe";

        // 检查是否已存在
        if fs::metadata(exe_rel).is_ok() {
            let abs = std::env::current_dir()
                .map_err(|e| format!("无法获取工作目录: {e}"))?
                .join(exe_rel);
            return Ok(Self::to_host_path(abs));
        }

        zed::download_file(
            UNITY_DEBUG_DOWNLOAD_URL,
            "unity-debug-vsix",
            DownloadedFileType::Zip,
        )
        .map_err(|e| format!("下载 UnityDebug v{UNITY_DEBUG_VERSION} 失败: {e}"))?;

        // vsix 解压后结构为 unity-debug-vsix/extension/bin/...
        // 递归复制整个 extension/bin/ 到 bin/（含 cs/de/es 等资源子目录）
        let src_dir = std::path::Path::new("unity-debug-vsix/extension/bin");
        let dst_dir = std::path::Path::new("bin");
        Self::copy_dir_recursive(src_dir, dst_dir)?;

        // 清理临时目录
        let _ = fs::remove_dir_all("unity-debug-vsix");

        let abs = std::env::current_dir()
            .map_err(|e| format!("无法获取工作目录: {e}"))?
            .join(exe_rel);
        Ok(Self::to_host_path(abs))
    }
}

impl zed::Extension for UnityDebugExtension {
    fn new() -> Self {
        Self
    }

    fn get_dap_binary(
        &mut self,
        _adapter_name: String,
        config: DebugTaskDefinition,
        user_provided_path: Option<String>,
        _worktree: &Worktree,
    ) -> Result<DebugAdapterBinary, String> {
        let exe_path = match user_provided_path {
            Some(path) => path,
            None => self.ensure_binary()?,
        };

        // 注入 UnityDebug 必需的 name 字段
        let mut cfg: Value = serde_json::from_str(&config.config)
            .unwrap_or(Value::Object(Default::default()));
        if let Value::Object(ref mut map) = cfg {
            if !map.contains_key("name") {
                map.insert("name".to_string(), Value::String("Unity Editor".to_string()));
            }
        }
        let configuration = serde_json::to_string(&cfg)
            .unwrap_or_else(|_| "{}".to_string());

        Ok(DebugAdapterBinary {
            command: Some(exe_path),
            arguments: vec![],
            envs: vec![],
            cwd: None,
            connection: None,
            request_args: StartDebuggingRequestArguments {
                configuration,
                request: StartDebuggingRequestArgumentsRequest::Launch,
            },
        })
    }

    fn dap_request_kind(
        &mut self,
        _adapter_name: String,
        _config: Value,
    ) -> Result<StartDebuggingRequestArgumentsRequest, String> {
        // UnityDebug 用 launch 请求实现 attach 到 Unity Editor
        Ok(StartDebuggingRequestArgumentsRequest::Launch)
    }
}

zed::register_extension!(UnityDebugExtension);
