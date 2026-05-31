use std::collections::HashMap;

use console::Style;
use console::Term;

use crate::extractor::AnalyzedService;

pub fn print_tree(services: &[AnalyzedService], exit_on_conflict: bool) {
    let term = Term::stdout();

    let conflict_map = build_conflict_map(services);

    let bold = Style::new().bold();
    let green = Style::new().green().bold();
    let red_bold = Style::new().red().bold();
    let cyan = Style::new().cyan();
    let dim = Style::new().dim();
    let yellow = Style::new().yellow();

    let _ = term.write_line(&bold.apply_to("🔍 微服务依赖链与端口检测报告").to_string());
    let _ = term.write_line(&dim.apply_to("─".repeat(60)).to_string());

    for (i, svc) in services.iter().enumerate() {
        let is_last = i == services.len() - 1;
        let prefix = if is_last { "└── " } else { "├── " };

        let svc_label = cyan.apply_to(&svc.name).to_string();

        let _ = term.write_line(&format!("{}{}", prefix, svc_label));

        let child_prefix = if is_last { "    " } else { "│   " };

        for (j, port) in svc.ports.iter().enumerate() {
            let port_is_last = j == svc.ports.len() - 1 && svc.dependencies.is_empty();
            let port_prefix = if port_is_last { "└── " } else { "├── " };

            let has_conflict = conflict_map.contains_key(port);

            let port_str = if has_conflict {
                let conflict_services = &conflict_map[port];
                let conflict_names: Vec<&str> = conflict_services
                    .iter()
                    .filter(|n| *n != &svc.name)
                    .map(|s| s.as_str())
                    .collect();
                red_bold
                    .apply_to(format!(
                        "端口 {} ⚠ 冲突! 与 [{}] 重复",
                        port,
                        conflict_names.join(", ")
                    ))
                    .to_string()
            } else {
                green.apply_to(format!("端口 {}", port)).to_string()
            };

            let _ = term.write_line(&format!(
                "{}{}{}",
                child_prefix, port_prefix, port_str
            ));
        }

        for (j, dep) in svc.dependencies.iter().enumerate() {
            let dep_is_last = j == svc.dependencies.len() - 1;
            let dep_prefix = if dep_is_last { "└── " } else { "├── " };

            let arrow = yellow.apply_to("→").to_string();
            let _ = term.write_line(&format!(
                "{}{}依赖 {} {}",
                child_prefix, dep_prefix, arrow, dep
            ));
        }
    }

    if !conflict_map.is_empty() {
        let _ = term.write_line("");
        let _ = term.write_line(
            &red_bold
                .apply_to("🚨 端口冲突汇总")
                .to_string(),
        );
        let _ = term.write_line(&dim.apply_to("─".repeat(60)).to_string());

        for (port, svcs) in &conflict_map {
            if svcs.len() > 1 {
                let _ = term.write_line(&format!(
                    "  {} {}",
                    red_bold.apply_to(format!("端口 {}:", port)),
                    red_bold.apply_to(svcs.join(", "))
                ));
            }
        }

        if exit_on_conflict {
            std::process::exit(1);
        }
    }
}

fn build_conflict_map(services: &[AnalyzedService]) -> HashMap<u16, Vec<String>> {
    let mut port_to_services: HashMap<u16, Vec<String>> = HashMap::new();

    for svc in services {
        for port in &svc.ports {
            port_to_services
                .entry(*port)
                .or_default()
                .push(svc.name.clone());
        }
    }

    port_to_services.retain(|_, svcs| svcs.len() > 1);

    port_to_services
}
