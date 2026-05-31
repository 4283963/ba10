use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use notify::{Event, EventKind, RecursiveMode, Watcher};

use crate::discovery;
use crate::extractor;
use crate::dependency;
use crate::printer;

const DEBOUNCE_MS: u64 = 1000;

pub fn watch_path(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    println!("🚀 port-hawk 后台监控已启动，正在监听: {}", root.display());
    println!("💡 保存配置文件或增减项目时自动检测端口冲突");
    println!("📢 发现冲突会自动弹窗提醒，Ctrl+C 退出");
    println!();

    let (tx, rx) = mpsc::channel();

    let mut watcher = notify::RecommendedWatcher::new(
        move |res: Result<Event, notify::Error>| {
            if let Ok(event) = res {
                let _ = tx.send(event);
            }
        },
        notify::Config::default(),
    )?;

    watcher.watch(root, RecursiveMode::Recursive)?;

    let mut pending_event = false;
    let mut notified_conflicts: HashSet<String> = HashSet::new();

    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(event) => {
                if is_relevant_event(&event) {
                    pending_event = true;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if pending_event {
                    std::thread::sleep(Duration::from_millis(DEBOUNCE_MS));
                    while let Ok(_) = rx.try_recv() {}
                    pending_event = false;

                    let services = discovery::discover_services(root);
                    if services.is_empty() {
                        notified_conflicts.clear();
                        continue;
                    }

                    let mut analyzed = extractor::extract_ports(&services);
                    dependency::resolve_dependencies(&mut analyzed, &services);

                    let conflicts = collect_conflicts(&analyzed);

                    let new_conflicts: Vec<String> = conflicts
                        .iter()
                        .filter(|c| !notified_conflicts.contains(*c))
                        .cloned()
                        .collect();

                    if !new_conflicts.is_empty() {
                        for c in &new_conflicts {
                            notified_conflicts.insert(c.clone());
                        }

                        show_notification(&new_conflicts);

                        println!();
                        printer::print_tree(&analyzed, false);
                        println!();
                        println!("👆 以上冲突已弹窗提醒");
                        println!();
                    }

                    let current_conflict_keys: HashSet<String> = conflicts.into_iter().collect();
                    notified_conflicts.retain(|k| current_conflict_keys.contains(k));
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    Ok(())
}

fn is_relevant_event(event: &Event) -> bool {
    match event.kind {
        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) => {
            for path in &event.paths {
                if let Some(file_name) = path.file_name() {
                    let name = file_name.to_string_lossy();
                    if name.ends_with(".yml")
                        || name.ends_with(".yaml")
                        || name.ends_with(".properties")
                        || name.ends_with(".json")
                        || name.ends_with(".toml")
                        || name == ".env"
                        || name == "pom.xml"
                        || name == "package.json"
                        || name == "Cargo.toml"
                        || name == "go.mod"
                        || name == "build.gradle"
                        || name == "build.gradle.kts"
                    {
                        return true;
                    }
                }
            }
            false
        }
        _ => false,
    }
}

fn collect_conflicts(analyzed: &[extractor::AnalyzedService]) -> Vec<String> {
    use std::collections::HashMap;
    let mut port_map: HashMap<u16, Vec<String>> = HashMap::new();

    for svc in analyzed {
        for port in &svc.ports {
            port_map
                .entry(*port)
                .or_default()
                .push(svc.name.clone());
        }
    }

    let mut result = Vec::new();
    for (port, services) in port_map {
        if services.len() > 1 {
            let key = format!("{}:{}", port, services.join(","));
            result.push(key);
        }
    }
    result
}

fn show_notification(conflicts: &[String]) {
    if conflicts.is_empty() {
        return;
    }

    let mut summary = Vec::new();
    for c in conflicts {
        let parts: Vec<&str> = c.splitn(2, ':').collect();
        if parts.len() == 2 {
            let port = parts[0];
            let services = parts[1].replace(',', " 和 ");
            summary.push(format!("端口 {}: {}", port, services));
        }
    }

    let title = "⚠️ 端口冲突检测到";
    let body = if summary.len() == 1 {
        format!(
            "兄弟，你端口配重了，一会该起不来了！\n{}",
            summary[0]
        )
    } else {
        format!(
            "兄弟，你端口配重了，一会该起不来了！\n检测到 {} 处冲突",
            summary.len()
        )
    };

    if let Err(e) = notify_rust::Notification::new()
        .summary(title)
        .body(&body)
        .icon("dialog-warning")
        .timeout(notify_rust::Timeout::Milliseconds(8000))
        .show()
    {
        eprintln!("发送通知失败: {}", e);
    }
}
