use std::collections::HashMap;
use regex::Regex;

use crate::discovery::ServiceConfig;

#[derive(Debug, Clone)]
pub struct AnalyzedService {
    pub name: String,
    #[allow(dead_code)]
    pub path: std::path::PathBuf,
    pub ports: Vec<u16>,
    pub dependencies: Vec<String>,
    #[allow(dead_code)]
    pub port_sources: HashMap<u16, String>,
}

pub fn extract_ports(services: &[ServiceConfig]) -> Vec<AnalyzedService> {
    services
        .iter()
        .map(|svc| {
            let (ports, port_sources) = extract_ports_from_configs(&svc.config_files);
            AnalyzedService {
                name: svc.name.clone(),
                path: svc.path.clone(),
                ports,
                dependencies: Vec::new(),
                port_sources,
            }
        })
        .collect()
}

fn extract_ports_from_configs(config_files: &[std::path::PathBuf]) -> (Vec<u16>, HashMap<u16, String>) {
    let mut ports: Vec<u16> = Vec::new();
    let mut port_sources: HashMap<u16, String> = HashMap::new();

    for cf in config_files {
        let content = match std::fs::read_to_string(cf) {
            Ok(c) => c,
            Err(_) => continue,
        };

        let file_name = cf
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        let cf_str = cf.to_string_lossy().to_string();

        let found = if file_name.ends_with(".yml") || file_name.ends_with(".yaml") {
            extract_from_yaml(&content)
        } else if file_name.ends_with(".properties") {
            extract_from_properties(&content)
        } else if file_name == ".env" {
            extract_from_env(&content)
        } else if file_name.ends_with(".json") {
            extract_from_json(&content)
        } else if file_name.ends_with(".toml") {
            extract_from_toml(&content)
        } else {
            Vec::new()
        };

        for port in found {
            if !ports.contains(&port) {
                ports.push(port);
                port_sources.insert(port, cf_str.clone());
            }
        }
    }

    (ports, port_sources)
}

fn extract_from_yaml(content: &str) -> Vec<u16> {
    let mut ports = Vec::new();

    if let Ok(doc) = serde_yaml::from_str::<serde_yaml::Value>(content) {
        ports.extend(extract_yaml_ports_recursive(&doc));
    }

    ports.extend(extract_ports_by_regex(
        content,
        &[
            r"(?m)^\s*port\s*:\s*(\d{2,5})\s*$",
            r"(?m)^\s*server:\s*\n\s*port:\s*(\d{2,5})",
        ],
    ));

    ports.dedup();
    ports
}

fn extract_yaml_ports_recursive(val: &serde_yaml::Value) -> Vec<u16> {
    let mut ports = Vec::new();

    match val {
        serde_yaml::Value::Mapping(map) => {
            for (k, v) in map {
                if let serde_yaml::Value::String(key) = k {
                    let key_lower = key.to_lowercase();
                    if key_lower == "port"
                        || key_lower == "server-port"
                        || key_lower == "server_port"
                    {
                        if let Some(port) = yaml_value_to_port(v) {
                            ports.push(port);
                        }
                    }
                }
                ports.extend(extract_yaml_ports_recursive(v));
            }
        }
        serde_yaml::Value::Sequence(seq) => {
            for item in seq {
                ports.extend(extract_yaml_ports_recursive(item));
            }
        }
        _ => {}
    }

    ports
}

fn yaml_value_to_port(val: &serde_yaml::Value) -> Option<u16> {
    match val {
        serde_yaml::Value::Number(n) => n.as_u64().and_then(|p| u16::try_from(p).ok()),
        serde_yaml::Value::String(s) => s.parse::<u16>().ok(),
        _ => None,
    }
}

fn extract_from_properties(content: &str) -> Vec<u16> {
    let mut ports = Vec::new();

    let patterns = [
        r"(?m)^server\.port\s*=\s*(\d{2,5})",
        r"(?m)^port\s*=\s*(\d{2,5})",
        r"(?m)^[^#].*\.port\s*=\s*(\d{2,5})",
    ];

    ports.extend(extract_ports_by_regex(content, &patterns));
    ports.dedup();
    ports
}

fn extract_from_env(content: &str) -> Vec<u16> {
    let patterns = [
        r"(?m)^(?:PORT|SERVER_PORT|APP_PORT|HTTP_PORT|WEB_PORT)\s*=\s*(\d{2,5})",
        r"(?mi)^[^#].*_PORT\s*=\s*(\d{2,5})",
    ];

    extract_ports_by_regex(content, &patterns)
}

fn extract_from_json(content: &str) -> Vec<u16> {
    let mut ports = Vec::new();

    if let Ok(val) = serde_json::from_str::<serde_json::Value>(content) {
        ports.extend(extract_json_ports_recursive(&val));
    }

    ports
}

fn extract_json_ports_recursive(val: &serde_json::Value) -> Vec<u16> {
    let mut ports = Vec::new();

    match val {
        serde_json::Value::Object(map) => {
            for (key, v) in map {
                let key_lower = key.to_lowercase();
                if key_lower == "port"
                    || key_lower == "server-port"
                    || key_lower == "server_port"
                    || key_lower == "httpport"
                    || key_lower == "http_port"
                {
                    if let Some(p) = v.as_u64().and_then(|n| u16::try_from(n).ok()) {
                        ports.push(p);
                    }
                }
                ports.extend(extract_json_ports_recursive(v));
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                ports.extend(extract_json_ports_recursive(item));
            }
        }
        _ => {}
    }

    ports
}

fn extract_from_toml(content: &str) -> Vec<u16> {
    let patterns = [
        r"(?m)^\s*port\s*=\s*(\d{2,5})",
        r"(?mi)^\s*_?port\s*=\s*(\d{2,5})",
    ];

    extract_ports_by_regex(content, &patterns)
}

fn extract_ports_by_regex(content: &str, patterns: &[&str]) -> Vec<u16> {
    let mut ports = Vec::new();

    for pat in patterns {
        if let Ok(re) = Regex::new(pat) {
            for cap in re.captures_iter(content) {
                if let Some(m) = cap.get(1) {
                    if let Ok(p) = m.as_str().parse::<u16>() {
                        if p >= 1 && !ports.contains(&p) {
                            ports.push(p);
                        }
                    }
                }
            }
        }
    }

    ports
}
