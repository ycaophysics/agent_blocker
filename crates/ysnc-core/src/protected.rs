use std::path::{Path, PathBuf};

use crate::model::{MatchKind, ProtectedTool};

#[derive(Debug, Clone)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub exe: Option<PathBuf>,
    pub cmd: Vec<String>,
}

/// Our own processes, identified by executable path rather than by name.
/// Trusting a basename such as `desktop.exe` meant renaming a coding agent to
/// that name bought an exemption.
pub fn is_our_process(info: &ProcessInfo, own_paths: &[PathBuf]) -> bool {
    let Some(exe) = &info.exe else {
        return false;
    };
    own_paths.iter().any(|known| same_file(known, exe))
}

fn same_file(left: &Path, right: &Path) -> bool {
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let (a, b) = (canon(left), canon(right));
    if cfg!(windows) {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    } else {
        a == b
    }
}

pub fn matches_protected(
    info: &ProcessInfo,
    tools: &[ProtectedTool],
    own_paths: &[PathBuf],
) -> Option<String> {
    if is_our_process(info, own_paths) {
        return None;
    }
    for tool in tools {
        if tool_matches(info, tool) {
            return Some(tool.name.clone());
        }
    }
    None
}

fn tool_matches(info: &ProcessInfo, tool: &ProtectedTool) -> bool {
    match tool.match_kind {
        MatchKind::ProcessName => {
            let proc_name = basename(&info.name);
            let exe_name = info
                .exe
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("");
            tool.process_names.iter().any(|candidate| {
                eq_process(proc_name, candidate) || eq_process(exe_name, candidate)
            })
        }
        MatchKind::Cli => {
            let invoked = invoked_tokens(info);
            tool.process_names
                .iter()
                .any(|candidate| invoked.iter().any(|token| eq_cli(token, candidate)))
        }
    }
}

fn invoked_tokens(info: &ProcessInfo) -> Vec<String> {
    let mut tokens = Vec::new();
    tokens.push(basename(&info.name).to_string());
    if let Some(exe) = &info.exe {
        if let Some(name) = exe.file_name().and_then(|n| n.to_str()) {
            tokens.push(name.to_string());
        }
    }
    if let Some(first) = info.cmd.first() {
        tokens.push(basename(first).to_string());
    }
    // python -m aider / npx @anthropic-ai/claude-code / bunx gemini
    let wrappers = [
        "python",
        "python.exe",
        "py",
        "py.exe",
        "node",
        "node.exe",
        "npx",
        "npx.exe",
        "bun",
        "bun.exe",
        "bunx",
        "bunx.exe",
        "cmd",
        "cmd.exe",
        "powershell",
        "powershell.exe",
        "pwsh",
        "pwsh.exe",
    ];
    let first = info
        .cmd
        .first()
        .map(|s| basename(s).to_ascii_lowercase())
        .unwrap_or_default();
    if wrappers.iter().any(|w| first == *w) {
        for arg in info.cmd.iter().skip(1) {
            if arg.starts_with('-') {
                continue;
            }
            tokens.push(basename(arg).to_string());
            if let Some(pkg) = arg.rsplit(['/', '\\']).next() {
                tokens.push(pkg.to_string());
            }
        }
    }
    tokens
}

fn basename(value: &str) -> &str {
    Path::new(value)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(value)
}

fn eq_process(actual: &str, candidate: &str) -> bool {
    strip_exe(actual).eq_ignore_ascii_case(strip_exe(candidate))
}

fn eq_cli(actual: &str, candidate: &str) -> bool {
    let a = strip_exe(actual).to_ascii_lowercase();
    let c = strip_exe(candidate).to_ascii_lowercase();
    a == c || a == format!("@anthropic-ai/{c}") || a.ends_with(&format!("/{c}"))
}

fn strip_exe(name: &str) -> &str {
    name.strip_suffix(".exe").unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::default_protected_tools;

    fn proc(name: &str, cmd: &[&str]) -> ProcessInfo {
        ProcessInfo {
            pid: 1,
            name: name.into(),
            exe: None,
            cmd: cmd.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn proc_at(name: &str, exe: &str, cmd: &[&str]) -> ProcessInfo {
        ProcessInfo {
            pid: 1,
            name: name.into(),
            exe: Some(PathBuf::from(exe)),
            cmd: cmd.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn blocks_codex_cli() {
        let tools = default_protected_tools();
        assert!(matches_protected(&proc("codex", &["codex"]), &tools, &[]).is_some());
        assert!(matches_protected(&proc("node", &["npx", "codex"]), &tools, &[]).is_some());
    }

    #[test]
    fn does_not_block_random_node() {
        let tools = default_protected_tools();
        assert!(matches_protected(&proc("node", &["node", "vite"]), &tools, &[]).is_none());
    }

    #[test]
    fn blocks_cursor_by_process_name_only() {
        let tools = default_protected_tools();
        assert!(matches_protected(&proc("Cursor", &["Cursor"]), &tools, &[]).is_some());
        assert!(matches_protected(
            &proc("rustc", &["rustc", "C:\\Users\\me\\.cursor\\foo.rs"]),
            &tools,
            &[]
        )
        .is_none());
    }

    #[test]
    fn never_matches_enforcer() {
        let tools = default_protected_tools();
        assert!(
            matches_protected(&proc("ysnc-enforcer", &["ysnc-enforcer"]), &tools, &[]).is_none()
        );
    }

    #[test]
    fn renaming_a_coding_agent_to_our_name_does_not_exempt_it() {
        let mut tools = default_protected_tools();
        tools.push(ProtectedTool {
            id: "codex-exe".into(),
            name: "Codex".into(),
            process_names: vec!["desktop.exe".into()],
            custom: true,
            match_kind: MatchKind::ProcessName,
        });
        let own = vec![PathBuf::from(
            "C:/Program Files/YouShallNotCode/desktop.exe",
        )];
        let renamed = proc_at(
            "desktop.exe",
            "C:/Users/me/Downloads/desktop.exe",
            &["desktop.exe"],
        );
        assert!(matches_protected(&renamed, &tools, &own).is_some());

        let ours = proc_at(
            "desktop.exe",
            "C:/Program Files/YouShallNotCode/desktop.exe",
            &["desktop.exe"],
        );
        assert!(matches_protected(&ours, &tools, &own).is_none());
    }
}
