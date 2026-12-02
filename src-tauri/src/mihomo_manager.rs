use std::fs::{self, File};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::models::{RoutingMode, ServerProfile};
use crate::safe_mode;
use crate::templates;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const ISOLATED_MIXED_PORT: u16 = 17890;
pub const ISOLATED_CONTROLLER_PORT: u16 = 19090;

pub fn get_app_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("claude-sk")
}

pub fn get_runtime_dir() -> PathBuf {
    get_app_data_dir().join("runtime")
}

pub fn get_profile_path() -> PathBuf {
    get_app_data_dir().join("profile.json")
}

pub fn get_mihomo_log_path() -> PathBuf {
    get_runtime_dir().join("mihomo.log")
}

pub fn load_saved_profile() -> Result<Option<ServerProfile>, String> {
    let path = get_profile_path();
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path).map_err(|e| format!("读取本地档案失败: {e}"))?;
    let profile: ServerProfile =
        serde_json::from_str(&raw).map_err(|e| format!("解析本地档案失败: {e}"))?;
    Ok(Some(profile))
}

pub fn save_profile_to_disk(profile: &ServerProfile) -> Result<(), String> {
    let dir = get_app_data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
    let raw = serde_json::to_string_pretty(profile).map_err(|e| format!("序列化档案失败: {e}"))?;
    fs::write(get_profile_path(), raw).map_err(|e| format!("写入本地档案失败: {e}"))?;
    Ok(())
}

pub fn delete_saved_profile() -> Result<(), String> {
    let path = get_profile_path();
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("删除本地档案失败: {e}"))?;
    }
    Ok(())
}

pub fn find_mihomo_binary() -> Option<PathBuf> {
    let bin_name = if cfg!(target_os = "windows") {
        "mihomo.exe"
    } else {
        "mihomo"
    };

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(bin_name));
            candidates.push(dir.join("binaries").join(bin_name));
            // macOS .app bundle: Contents/MacOS/claude-sk -> Contents/Resources/binaries/mihomo
            if let Some(contents_dir) = dir.parent() {
                let res = contents_dir.join("Resources");
                candidates.push(res.join("binaries").join(bin_name));
                candidates.push(res.join(bin_name));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("binaries").join(bin_name));
        candidates.push(cwd.join("src-tauri").join("binaries").join(bin_name));
    }
    candidates.push(get_app_data_dir().join("bin").join(bin_name));

    for c in candidates {
        if c.exists() && c.is_file() {
            return Some(c);
        }
    }

    // Fallback: check PATH
    let lookup_cmd = if cfg!(target_os = "windows") {
        "where"
    } else {
        "which"
    };
    let mut cmd = Command::new(lookup_cmd);
    cmd.arg(bin_name);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    if let Ok(out) = cmd.output() {
        if out.status.success() {
            if let Some(first_line) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(first_line.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }

    None
}

fn seed_bundled_geo_assets(runtime_dir: &Path) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(exe_dir) = exe.parent() else {
        return;
    };

    let mut source_dirs = vec![exe_dir.join("runtime"), exe_dir.join("geo")];
    if let Some(contents_dir) = exe_dir.parent() {
        let res = contents_dir.join("Resources");
        source_dirs.push(res.join("runtime"));
        source_dirs.push(res.join("geo"));
        source_dirs.push(res);
    }
    let asset_names = [
        "geosite.dat",
        "geoip.dat",
        "country.mmdb",
        "GeoSite.dat",
        "GeoIP.dat",
        "Country.mmdb",
    ];

    for src_dir in source_dirs {
        if !src_dir.is_dir() {
            continue;
        }
        for name in asset_names {
            let src = src_dir.join(name);
            let dst = runtime_dir.join(name);
            if src.is_file() && !dst.exists() {
                let _ = fs::copy(&src, &dst);
            }
        }
    }
}

pub fn write_runtime_config(
    profile: &ServerProfile,
    mode: &RoutingMode,
) -> Result<(PathBuf, String), String> {
    let runtime_dir = get_runtime_dir();
    fs::create_dir_all(&runtime_dir).map_err(|e| format!("创建 runtime 目录失败: {e}"))?;
    seed_bundled_geo_assets(&runtime_dir);

    let api_secret = templates::generate_api_secret();
    let yaml = templates::render_mihomo_config(profile, mode, &api_secret);
    let config_path = runtime_dir.join("config.yaml");
    fs::write(&config_path, yaml).map_err(|e| format!("写入 mihomo config.yaml 失败: {e}"))?;
    Ok((config_path, api_secret))
}

fn read_mihomo_log_tail() -> String {
    let Ok(raw) = fs::read_to_string(get_mihomo_log_path()) else {
        return String::new();
    };
    let lines: Vec<&str> = raw.lines().collect();
    let start = lines.len().saturating_sub(6);
    lines[start..].join(" | ")
}

pub fn spawn_mihomo(config_path: &Path) -> Result<Child, String> {
    safe_mode::assert_mutations_allowed()?;

    let bin = find_mihomo_binary().ok_or_else(|| {
        format!(
            "未检测到 mihomo 内核二进制文件。请将官方 mihomo{} 放入 {} 后重试。",
            if cfg!(target_os = "windows") {
                ".exe"
            } else {
                ""
            },
            get_app_data_dir().join("bin").display()
        )
    })?;

    let runtime_dir = get_runtime_dir();
    let log_path = get_mihomo_log_path();
    let (stdout_cfg, stderr_cfg) = match File::create(&log_path) {
        Ok(f) => match f.try_clone() {
            Ok(f2) => (Stdio::from(f), Stdio::from(f2)),
            Err(_) => (Stdio::from(f), Stdio::null()),
        },
        Err(_) => (Stdio::null(), Stdio::null()),
    };

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(&bin) {
            let mode = meta.permissions().mode();
            if mode & 0o111 == 0 {
                let mut perms = meta.permissions();
                perms.set_mode(mode | 0o755);
                let _ = fs::set_permissions(&bin, perms);
            }
        }
    }

    let mut cmd = Command::new(&bin);
    cmd.args([
        "-d",
        runtime_dir.to_string_lossy().as_ref(),
        "-f",
        config_path.to_string_lossy().as_ref(),
    ])
    .stdout(stdout_cfg)
    .stderr(stderr_cfg);

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 mihomo 内核失败: {e}"))?;

    // Wait up to 3.5s until 127.0.0.1:17890 is actively listening (and detect early crash)
    let addr: SocketAddr = format!("127.0.0.1:{ISOLATED_MIXED_PORT}")
        .parse()
        .expect("valid loopback addr");
    let deadline = Instant::now() + Duration::from_millis(3500);
    while Instant::now() < deadline {
        if let Ok(Some(exit_status)) = child.try_wait() {
            let tail = read_mihomo_log_tail();
            return Err(format!(
                "mihomo 内核启动后意外退出 ({exit_status})：{}",
                if tail.is_empty() {
                    "请检查 ISP 或代理配置格式是否正确".to_string()
                } else {
                    tail
                }
            ));
        }
        if TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_ok() {
            return Ok(child);
        }
        thread::sleep(Duration::from_millis(120));
    }

    // Still running but port never became ready
    let _ = child.kill();
    let _ = child.wait();
    let tail = read_mihomo_log_tail();
    Err(format!(
        "mihomo 内核在 3.5 秒内未能监听 127.0.0.1:{ISOLATED_MIXED_PORT}。日志：{}",
        if tail.is_empty() {
            "无日志输出".to_string()
        } else {
            tail
        }
    ))
}

pub fn stop_mihomo_child(child_slot: &mut Option<Child>) {
    if let Some(mut child) = child_slot.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}
