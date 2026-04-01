use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::process::Command;
use std::thread;
use std::time::Duration;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewWindow, WindowEvent};

const REFRESH_EVENT: &str = "ports:refresh";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct PortEntry {
    id: String,
    pid: u32,
    command: String,
    owner: String,
    port: u16,
    bindings: Vec<String>,
    display_host: String,
    state: String,
    terminable: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct TerminationResult {
    pid: u32,
    ok: bool,
    message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ProcessContext {
    pid: Option<u32>,
    command: String,
    owner: String,
}

#[derive(Debug, Clone)]
struct SocketRecord {
    pid: u32,
    command: String,
    owner: String,
    binding: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct HostPort {
    host: String,
    port: u16,
}

#[derive(Debug, Clone)]
struct AggregatedPortEntry {
    pid: u32,
    command: String,
    owner: String,
    port: u16,
    bindings: BTreeSet<String>,
}

#[derive(Debug)]
enum PortManagerError {
    CommandFailed(String),
    ParseFailed(String),
}

impl std::fmt::Display for PortManagerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CommandFailed(message) | Self::ParseFailed(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for PortManagerError {}

type PortManagerResult<T> = Result<T, PortManagerError>;

#[tauri::command]
fn list_ports() -> Result<Vec<PortEntry>, String> {
    list_ports_internal().map_err(|error| error.to_string())
}

#[tauri::command]
fn terminate_process(pid: u32) -> Result<TerminationResult, String> {
    terminate_process_internal(pid).map_err(|error| error.to_string())
}

fn list_ports_internal() -> PortManagerResult<Vec<PortEntry>> {
    let output = run_command(
        "/usr/sbin/lsof",
        &["-nP", "-iTCP", "-sTCP:LISTEN", "-F", "pcLnT"],
    )?;
    let records = parse_lsof_output(&output)?;
    Ok(aggregate_records(records))
}

fn terminate_process_internal(pid: u32) -> PortManagerResult<TerminationResult> {
    let current_ports = list_ports_internal()?;
    let Some(target) = current_ports.iter().find(|entry| entry.pid == pid) else {
        return Ok(TerminationResult {
            pid,
            ok: false,
            message: "This PID is no longer listening on a TCP port.".to_string(),
        });
    };

    if !target.terminable {
        return Ok(TerminationResult {
            pid,
            ok: false,
            message: "Permission denied. This process is not owned by the current user."
                .to_string(),
        });
    }

    let output = Command::new("/bin/kill")
        .args(["-TERM", &pid.to_string()])
        .output()
        .map_err(|error| {
            PortManagerError::CommandFailed(format!(
                "Failed to run kill for PID {pid}: {error}"
            ))
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let message = if stderr.contains("Operation not permitted") {
            "Permission denied. This process is not owned by the current user.".to_string()
        } else if stderr.contains("No such process") {
            "The process already exited.".to_string()
        } else if stderr.is_empty() {
            format!("Failed to terminate PID {pid}.")
        } else {
            stderr
        };

        return Ok(TerminationResult {
            pid,
            ok: false,
            message,
        });
    }

    for _ in 0..10 {
        thread::sleep(Duration::from_millis(150));

        match list_ports_internal() {
            Ok(entries) if entries.iter().all(|entry| entry.pid != pid) => {
                return Ok(TerminationResult {
                    pid,
                    ok: true,
                    message: format!("PID {pid} is no longer listening on TCP ports."),
                });
            }
            Ok(_) => continue,
            Err(error) => {
                return Ok(TerminationResult {
                    pid,
                    ok: false,
                    message: format!(
                        "Termination signal was sent, but the app could not verify the result: {error}"
                    ),
                });
            }
        }
    }

    Ok(TerminationResult {
        pid,
        ok: false,
        message: "Termination signal was sent, but the process is still listening on a TCP port."
            .to_string(),
    })
}

fn run_command(path: &str, args: &[&str]) -> PortManagerResult<String> {
    let output = Command::new(path)
        .args(args)
        .output()
        .map_err(|error| PortManagerError::CommandFailed(format!("Failed to run {path}: {error}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(PortManagerError::CommandFailed(if stderr.is_empty() {
            format!("{path} exited with status {}", output.status)
        } else {
            stderr
        }));
    }

    String::from_utf8(output.stdout)
        .map_err(|error| PortManagerError::ParseFailed(format!("Invalid UTF-8 from {path}: {error}")))
}

fn parse_lsof_output(output: &str) -> PortManagerResult<Vec<SocketRecord>> {
    let mut records = Vec::new();
    let mut current_process = ProcessContext::default();

    for raw_line in output.lines() {
        if raw_line.is_empty() {
            continue;
        }

        let (prefix, value) = raw_line.split_at(1);

        match prefix {
            "p" => {
                let pid = value.parse::<u32>().map_err(|error| {
                    PortManagerError::ParseFailed(format!("Invalid PID in lsof output: {error}"))
                })?;
                current_process = ProcessContext {
                    pid: Some(pid),
                    command: String::new(),
                    owner: String::new(),
                };
            }
            "c" => current_process.command = value.to_string(),
            "L" => current_process.owner = value.to_string(),
            "n" => {
                let Some(pid) = current_process.pid else {
                    continue;
                };

                if current_process.command.is_empty() {
                    continue;
                }

                records.push(SocketRecord {
                    pid,
                    command: current_process.command.clone(),
                    owner: current_process.owner.clone(),
                    binding: value.to_string(),
                });
            }
            _ => {}
        }
    }

    Ok(records)
}

fn aggregate_records(records: Vec<SocketRecord>) -> Vec<PortEntry> {
    let current_user = std::env::var("USER").unwrap_or_default();
    let mut grouped: HashMap<(u32, u16), AggregatedPortEntry> = HashMap::new();

    for record in records {
        let Some(host_port) = parse_binding(&record.binding) else {
            continue;
        };

        let entry = grouped
            .entry((record.pid, host_port.port))
            .or_insert_with(|| AggregatedPortEntry {
                pid: record.pid,
                command: record.command.clone(),
                owner: record.owner.clone(),
                port: host_port.port,
                bindings: BTreeSet::new(),
            });

        entry.bindings.insert(format_binding(&host_port));
    }

    let mut entries = grouped
        .into_values()
        .map(|entry| {
            let bindings = entry.bindings.into_iter().collect::<Vec<_>>();
            let display_host = describe_host(&bindings);
            PortEntry {
                id: format!("{}:{}", entry.pid, entry.port),
                pid: entry.pid,
                command: entry.command,
                owner: entry.owner.clone(),
                port: entry.port,
                bindings,
                display_host,
                state: "LISTEN".to_string(),
                terminable: !entry.owner.is_empty() && entry.owner == current_user,
            }
        })
        .collect::<Vec<_>>();

    entries.sort_by(|left, right| {
        left.port
            .cmp(&right.port)
            .then_with(|| left.command.cmp(&right.command))
            .then_with(|| left.pid.cmp(&right.pid))
    });
    entries
}

fn parse_binding(binding: &str) -> Option<HostPort> {
    let trimmed = binding.trim();

    if let Some(inner) = trimmed.strip_prefix('[') {
        let end = inner.find(']')?;
        let host = &inner[..end];
        let remainder = &inner[end + 1..];
        let port = remainder.strip_prefix(':')?.parse::<u16>().ok()?;
        return Some(HostPort {
            host: host.to_string(),
            port,
        });
    }

    let (host, port) = trimmed.rsplit_once(':')?;
    let port = port.parse::<u16>().ok()?;
    Some(HostPort {
        host: host.to_string(),
        port,
    })
}

fn format_binding(binding: &HostPort) -> String {
    if binding.host.contains(':') {
        format!("[{}]:{}", binding.host, binding.port)
    } else {
        format!("{}:{}", binding.host, binding.port)
    }
}

fn describe_host(bindings: &[String]) -> String {
    if bindings.is_empty() {
        return "Unknown".to_string();
    }

    let hosts = bindings
        .iter()
        .filter_map(|binding| parse_binding(binding))
        .map(|binding| binding.host)
        .collect::<BTreeSet<_>>();

    if hosts.is_empty() {
        return "Unknown".to_string();
    }

    if hosts
        .iter()
        .all(|host| matches!(host.as_str(), "*" | "0.0.0.0" | "::" | "[::]"))
    {
        return "All interfaces".to_string();
    }

    if hosts
        .iter()
        .all(|host| matches!(host.as_str(), "127.0.0.1" | "::1" | "localhost"))
    {
        return "Localhost".to_string();
    }

    if hosts.len() == 1 {
        return hosts.iter().next().cloned().unwrap_or_else(|| "Unknown".to_string());
    }

    "Multiple hosts".to_string()
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = restore_window(window);
        let _ = app.emit(REFRESH_EVENT, ());
    }
}

fn restore_window(window: WebviewWindow) -> tauri::Result<()> {
    window.show()?;
    window.unminimize()?;
    window.set_focus()?;
    Ok(())
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItemBuilder::with_id("open", "Open Port Manager").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
    let menu = MenuBuilder::new(app).items(&[&open, &quit]).build()?;

    let app_handle = app.clone();
    let mut tray = TrayIconBuilder::with_id("port-manager-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(move |_tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(&app_handle);
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        tray = tray.icon(icon);
    }

    tray.build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            build_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![list_ports, terminate_process])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen {
            has_visible_windows,
            ..
        } = event
        {
            if !has_visible_windows {
                show_main_window(app_handle);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{aggregate_records, describe_host, parse_binding, parse_lsof_output, SocketRecord};

    #[test]
    fn parses_ipv4_and_ipv6_bindings() {
        let ipv4 = parse_binding("127.0.0.1:3000").expect("expected ipv4 binding");
        assert_eq!(ipv4.host, "127.0.0.1");
        assert_eq!(ipv4.port, 3000);

        let ipv6 = parse_binding("[::1]:8080").expect("expected ipv6 binding");
        assert_eq!(ipv6.host, "::1");
        assert_eq!(ipv6.port, 8080);
    }

    #[test]
    fn parses_lsof_machine_output() {
        let output = "\
p2536
cLM Studio
Ltomoya
f65
PTCP
n127.0.0.1:1234
TST=LISTEN
f66
PTCP
n[::1]:1234
TST=LISTEN
";
        let records = parse_lsof_output(output).expect("expected records");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].pid, 2536);
        assert_eq!(records[0].command, "LM Studio");
    }

    #[test]
    fn aggregates_duplicate_ipv4_ipv6_records_by_pid_and_port() {
        let entries = aggregate_records(vec![
            SocketRecord {
                pid: 42,
                command: "Example".to_string(),
                owner: "tomoya".to_string(),
                binding: "127.0.0.1:3000".to_string(),
            },
            SocketRecord {
                pid: 42,
                command: "Example".to_string(),
                owner: "tomoya".to_string(),
                binding: "[::1]:3000".to_string(),
            },
        ]);

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].port, 3000);
        assert_eq!(entries[0].bindings.len(), 2);
        assert_eq!(entries[0].display_host, "Localhost");
    }

    #[test]
    fn keeps_multiple_ports_for_same_process() {
        let entries = aggregate_records(vec![
            SocketRecord {
                pid: 99,
                command: "Server".to_string(),
                owner: "tomoya".to_string(),
                binding: "*:5000".to_string(),
            },
            SocketRecord {
                pid: 99,
                command: "Server".to_string(),
                owner: "tomoya".to_string(),
                binding: "127.0.0.1:5001".to_string(),
            },
        ]);

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].port, 5000);
        assert_eq!(entries[1].port, 5001);
    }

    #[test]
    fn describes_hosts_consistently() {
        assert_eq!(describe_host(&["*:8080".to_string()]), "All interfaces");
        assert_eq!(describe_host(&["127.0.0.1:8080".to_string()]), "Localhost");
        assert_eq!(describe_host(&["192.168.0.20:8080".to_string()]), "192.168.0.20");
    }
}
