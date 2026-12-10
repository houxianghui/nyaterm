use base64::{Engine as _, engine::general_purpose};

use crate::models::connection::AiExecutionProfile;

const MARKER_PREFIX: &str = "__DF_CMD_";

/// Infer the capture dialect from a local shell executable. Unknown shells
/// use `SendOnly`: assuming POSIX would leave the capture waiting for markers
/// that the shell never prints.
pub fn infer_local_ai_execution_profile(shell_path: &str) -> AiExecutionProfile {
    let name = shell_path
        .trim()
        .trim_matches('"')
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    if name.contains("powershell") || name.contains("pwsh") {
        AiExecutionProfile::Powershell
    } else if name == "cmd" || name == "command" {
        AiExecutionProfile::Cmd
    } else if name.contains("wsl")
        || (name
            .trim_end_matches(|ch: char| ch.is_ascii_digit())
            .ends_with("sh")
            && !name.contains("fish"))
    {
        AiExecutionProfile::Posix
    } else {
        AiExecutionProfile::SendOnly
    }
}

/// Resolve Auto and repair the Posix default persisted by older local
/// connections. Prompt evidence describes the current child shell and takes
/// priority over the executable used to launch the tab. Explicit non-Posix
/// choices remain authoritative.
pub fn resolve_shell_capture_profile(
    configured: AiExecutionProfile,
    shell_path: Option<&str>,
    prompt: Option<AiExecutionProfile>,
) -> AiExecutionProfile {
    let inferred = prompt.or_else(|| shell_path.map(infer_local_ai_execution_profile));
    match configured {
        AiExecutionProfile::Auto => inferred.unwrap_or(AiExecutionProfile::Posix),
        // Only unambiguous PowerShell/CMD evidence repairs the old Posix
        // default. Unknown shells keep an explicit Posix choice.
        AiExecutionProfile::Posix => match inferred {
            Some(AiExecutionProfile::Powershell) => AiExecutionProfile::Powershell,
            Some(AiExecutionProfile::Cmd) => AiExecutionProfile::Cmd,
            _ => AiExecutionProfile::Posix,
        },
        other => other,
    }
}

pub fn build_agent_capture_command(
    profile: AiExecutionProfile,
    marker_id: &str,
    command: &str,
) -> Option<String> {
    match profile {
        AiExecutionProfile::Posix => Some(build_posix_capture_command(marker_id, command)),
        AiExecutionProfile::Powershell => {
            Some(build_powershell_capture_command(marker_id, command))
        }
        AiExecutionProfile::Cmd => Some(build_cmd_capture_command(marker_id, command)),
        AiExecutionProfile::Auto | AiExecutionProfile::SendOnly | AiExecutionProfile::Disabled => {
            None
        }
    }
}

fn build_posix_capture_command(marker_id: &str, command: &str) -> String {
    // The command's last line must remain a complete shell line: a heredoc
    // delimiter, comment or compound statement cannot share our closing brace.
    // The colon also makes empty/comment-only commands a valid command group.
    format!(
        " printf '\\n{MARKER_PREFIX}''START_{marker_id}__\\n'; {{\n:\n{command}\n}}; _dfec=$?; printf '\\n{MARKER_PREFIX}''END_{marker_id}_'\"$_dfec\"'__\\n'; unset _dfec\n",
    )
}

fn build_powershell_capture_command(marker_id: &str, command: &str) -> String {
    let encoded_command = general_purpose::STANDARD.encode(command.as_bytes());
    format!(
        concat!(
            "$nyaiEc = 0; ",
            "$nyaiSuccess = $true; ",
            "$nyaiLastExit = 0; ",
            "$global:LASTEXITCODE = 0; ",
            "Write-Output (\"`n{MARKER_PREFIX}\" + \"START_{marker_id}__\"); ",
            "try {{ ",
            "$nyaiScript = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String(\"{encoded_command}\")); ",
            "$nyaiScript = $nyaiScript + \"`r`n`$nyaiSuccess = `$?; `$nyaiLastExit = `$LASTEXITCODE\"; ",
            ". ([scriptblock]::Create($nyaiScript)); ",
            "if (($nyaiLastExit -is [int]) -and $nyaiLastExit -ne 0) {{ $nyaiEc = $nyaiLastExit }} ",
            "elseif ($nyaiSuccess) {{ $nyaiEc = 0 }} else {{ $nyaiEc = 1 ",
            "}} ",
            "}} catch {{ Write-Error $_; $nyaiEc = 1 }}; ",
            "Write-Output (\"`n{MARKER_PREFIX}\" + \"END_{marker_id}_\" + $nyaiEc + \"__\"); ",
            "Remove-Variable nyaiEc,nyaiSuccess,nyaiLastExit,nyaiScript -ErrorAction SilentlyContinue\r\n",
        ),
        MARKER_PREFIX = MARKER_PREFIX,
        marker_id = marker_id,
        encoded_command = encoded_command,
    )
}

fn build_cmd_capture_command(marker_id: &str, command: &str) -> String {
    let command = command.replace("\r\n", " & ").replace(['\n', '\r'], " & ");
    let command = command.trim();
    let command_segment = if command.is_empty() {
        String::new()
    } else {
        format!(" & {command}")
    };

    format!(
        concat!(
            "echo {MARKER_PREFIX}^START_{marker_id}__",
            "{command_segment}",
            " & call echo {MARKER_PREFIX}^END_{marker_id}_^%ERRORLEVEL^%__\r\n",
        ),
        MARKER_PREFIX = MARKER_PREFIX,
        marker_id = marker_id,
        command_segment = command_segment,
    )
}

#[cfg(test)]
mod tests {
    use super::{infer_local_ai_execution_profile, resolve_shell_capture_profile};
    use crate::AiExecutionProfile;

    #[test]
    fn local_shell_paths_identify_powershell_cmd_and_posix_shells() {
        for path in [
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
            r"C:\Program Files\PowerShell\7\pwsh.exe",
            "powershell",
            "pwsh-preview",
        ] {
            assert_eq!(
                infer_local_ai_execution_profile(path),
                AiExecutionProfile::Powershell,
                "{path}"
            );
        }
        for path in [r"C:\Windows\System32\cmd.exe", "cmd"] {
            assert_eq!(
                infer_local_ai_execution_profile(path),
                AiExecutionProfile::Cmd,
                "{path}"
            );
        }
        for path in [
            "/bin/bash",
            "/usr/bin/zsh",
            "/bin/dash",
            "/bin/ksh93",
            "/bin/sh",
            r"C:\Windows\System32\wsl.exe",
            r"C:\Program Files\Git\bin\bash.exe",
        ] {
            assert_eq!(
                infer_local_ai_execution_profile(path),
                AiExecutionProfile::Posix,
                "{path}"
            );
        }
        for path in ["nu.exe", "/usr/local/bin/fish", "unknown-shell", ""] {
            assert_eq!(
                infer_local_ai_execution_profile(path),
                AiExecutionProfile::SendOnly,
                "{path}"
            );
        }
    }

    #[test]
    fn auto_and_legacy_posix_follow_shell_path_and_prompt_evidence() {
        let powershell = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
        let cmd = r"C:\Windows\System32\cmd.exe";
        assert_eq!(
            resolve_shell_capture_profile(AiExecutionProfile::Auto, Some(powershell), None),
            AiExecutionProfile::Powershell
        );
        assert_eq!(
            resolve_shell_capture_profile(AiExecutionProfile::Posix, Some(powershell), None),
            AiExecutionProfile::Powershell
        );
        assert_eq!(
            resolve_shell_capture_profile(AiExecutionProfile::Posix, Some(cmd), None),
            AiExecutionProfile::Cmd
        );
        assert_eq!(
            resolve_shell_capture_profile(
                AiExecutionProfile::Auto,
                None,
                Some(AiExecutionProfile::Cmd)
            ),
            AiExecutionProfile::Cmd
        );
        // A prompt reflects the current child shell and is stronger than the
        // executable used to launch the tab.
        assert_eq!(
            resolve_shell_capture_profile(
                AiExecutionProfile::Posix,
                Some("/bin/bash"),
                Some(AiExecutionProfile::Powershell)
            ),
            AiExecutionProfile::Powershell
        );
        assert_eq!(
            resolve_shell_capture_profile(AiExecutionProfile::Posix, Some("/bin/bash"), None),
            AiExecutionProfile::Posix
        );
        // Unknown executables must not erase an explicit/legacy Posix choice.
        assert_eq!(
            resolve_shell_capture_profile(AiExecutionProfile::Posix, Some("nu.exe"), None),
            AiExecutionProfile::Posix
        );
        assert_eq!(
            resolve_shell_capture_profile(
                AiExecutionProfile::Posix,
                Some(powershell),
                Some(AiExecutionProfile::Posix)
            ),
            AiExecutionProfile::Posix
        );
        assert_eq!(
            resolve_shell_capture_profile(AiExecutionProfile::Auto, None, None),
            AiExecutionProfile::Posix
        );
    }

    #[test]
    fn explicit_execution_policies_are_not_overridden_by_shell_evidence() {
        for explicit in [
            AiExecutionProfile::Powershell,
            AiExecutionProfile::Cmd,
            AiExecutionProfile::SendOnly,
            AiExecutionProfile::Disabled,
        ] {
            assert_eq!(
                resolve_shell_capture_profile(
                    explicit,
                    Some(r"C:\Windows\System32\cmd.exe"),
                    Some(AiExecutionProfile::Powershell)
                ),
                explicit
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn legacy_posix_powershell_selection_emits_real_capture_markers() {
        let profile = resolve_shell_capture_profile(
            AiExecutionProfile::Posix,
            Some(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"),
            None,
        );
        assert_eq!(profile, AiExecutionProfile::Powershell);
        let wrapper =
            crate::build_agent_capture_command(profile, "regression", "Write-Output hello")
                .expect("PowerShell capture wrapper");
        let output = std::process::Command::new("powershell.exe")
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                wrapper.as_str(),
            ])
            .output()
            .expect("run powershell.exe");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "stderr: {stderr}");
        assert!(
            stdout.contains("__DF_CMD_START_regression__"),
            "missing START marker: {stdout}"
        );
        assert!(
            stdout.contains("__DF_CMD_END_regression_0__"),
            "missing END marker: {stdout}"
        );
    }
}
