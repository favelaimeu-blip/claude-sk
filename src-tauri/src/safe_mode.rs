use std::path::Path;

use crate::models::EnvironmentSafety;

const OWN_PF_ANCHOR_NAME: &str = "com.claude-sk.egress";

/// Detects whether macOS already has a third-party `*.egress` PF firewall anchor
/// (excluding claude-sk's own anchor), so claude-sk never conflicts with an
/// existing host-level anti-leak or egress firewall setup.
#[cfg(target_os = "macos")]
pub fn has_external_egress_pf_anchor() -> bool {
    let Ok(entries) = std::fs::read_dir(Path::new("/etc/pf.anchors")) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name();
        let s = name.to_string_lossy();
        s.ends_with(".egress") && s != OWN_PF_ANCHOR_NAME
    })
}

#[cfg(not(target_os = "macos"))]
pub fn has_external_egress_pf_anchor() -> bool {
    false
}

fn is_env_safe_forced() -> bool {
    std::env::var("CLAUDE_SK_SAFE_MODE")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

pub fn detect_environment_safety(
    mihomo_path: Option<String>,
    app_data_dir: String,
) -> EnvironmentSafety {
    let os = std::env::consts::OS.to_string();
    let external_egress_guard_detected = has_external_egress_pf_anchor();
    let env_safe_forced = is_env_safe_forced();

    let (safe_mode, reason) = if external_egress_guard_detected {
        (
            true,
            "检测到本机已存在外部出口防火墙锚点，已自动锁定只读 Safe Mode：禁止修改系统代理、时区或启动内核。".to_string(),
        )
    } else if env_safe_forced {
        (
            true,
            "环境变量 CLAUDE_SK_SAFE_MODE=1 已启用：仅允许只读预览与体检，不修改系统网络。".to_string(),
        )
    } else {
        (
            false,
            "当前为独立运行环境，允许启动隔离 mihomo 内核并自动接管系统代理。".to_string(),
        )
    };

    EnvironmentSafety {
        os,
        safe_mode,
        reason,
        external_egress_guard_detected,
        mihomo_binary_found: mihomo_path.is_some(),
        mihomo_binary_path: mihomo_path,
        app_data_dir,
    }
}

pub fn assert_mutations_allowed() -> Result<(), String> {
    if has_external_egress_pf_anchor() {
        return Err(
            "安全保护拦截：检测到本机已存在外部出口防火墙锚点，已阻止修改系统网络、时区或启动内核。".to_string(),
        );
    }

    if is_env_safe_forced() {
        return Err("当前处于 CLAUDE_SK_SAFE_MODE=1 安全模式，已拦截系统网络写操作。".to_string());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_egress_anchor_blocks_mutations() {
        let external_detected = has_external_egress_pf_anchor();
        let safety = detect_environment_safety(None, "/tmp/claude-sk-test".to_string());
        assert_eq!(safety.external_egress_guard_detected, external_detected);
        if external_detected {
            assert!(
                safety.safe_mode,
                "Host with an external *.egress PF anchor MUST stay in safe_mode"
            );
            assert!(
                assert_mutations_allowed().is_err(),
                "Host with an external *.egress PF anchor MUST block all mutations"
            );
        }
    }
}
