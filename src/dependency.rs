use std::collections::HashMap;

use regex::Regex;

use crate::discovery::ServiceConfig;
use crate::extractor::AnalyzedService;

pub fn resolve_dependencies(
    analyzed: &mut [AnalyzedService],
    services: &[ServiceConfig],
) {
    let name_map: HashMap<String, &ServiceConfig> = services
        .iter()
        .map(|s| (s.name.clone(), s))
        .collect();

    let service_names: Vec<String> = services.iter().map(|s| s.name.clone()).collect();

    for svc in analyzed.iter_mut() {
        let config_svc = match name_map.get(&svc.name) {
            Some(s) => *s,
            None => continue,
        };

        let mut deps = Vec::new();

        for cf in &config_svc.config_files {
            let content = match std::fs::read_to_string(cf) {
                Ok(c) => c,
                Err(_) => continue,
            };

            for other_name in &service_names {
                if *other_name == svc.name {
                    continue;
                }

                if content_contains_service_ref(&content, other_name) {
                    if !deps.contains(other_name) {
                        deps.push(other_name.clone());
                    }
                }
            }

            deps.extend(extract_url_service_refs(&content, &service_names, &svc.name));
        }

        deps.dedup();
        svc.dependencies = deps;
    }
}

fn content_contains_service_ref(content: &str, service_name: &str) -> bool {
    let lower = content.to_lowercase();
    let name_lower = service_name.to_lowercase();

    let patterns = [
        format!("{}-service", name_lower),
        format!("{}_service", name_lower),
        format!("{}.service", name_lower),
        format!("service.{}", name_lower),
        format!("{}-url", name_lower),
        format!("{}_url", name_lower),
        format!("{}-host", name_lower),
        format!("{}_host", name_lower),
        format!("{}-endpoint", name_lower),
        format!("{}_endpoint", name_lower),
        format!("{}-uri", name_lower),
        format!("{}_uri", name_lower),
        format!("{}-address", name_lower),
        format!("{}_address", name_lower),
        format!("{}-base-url", name_lower),
        format!("{}_base_url", name_lower),
    ];

    for pat in &patterns {
        if lower.contains(pat) {
            return true;
        }
    }

    let re_patterns = [
        format!(r"(?mi)^\s*{}[\s:=]", regex::escape(&name_lower)),
        format!(r"(?mi)/{}(-service)?(/|\s|$)", regex::escape(&name_lower)),
    ];

    for pat in &re_patterns {
        if let Ok(re) = Regex::new(&pat) {
            if re.is_match(content) {
                return true;
            }
        }
    }

    false
}

fn extract_url_service_refs(
    content: &str,
    service_names: &[String],
    self_name: &str,
) -> Vec<String> {
    let mut deps = Vec::new();

    let url_re = Regex::new(r"(?i)https?://([a-zA-Z0-9_-]+)(?::\d+)?(?:/|$)").unwrap();

    for cap in url_re.captures_iter(content) {
        if let Some(host) = cap.get(1) {
            let host_str = host.as_str().to_lowercase();

            if host_str == "localhost"
                || host_str == "127.0.0.1"
                || host_str == "0.0.0.0"
                || host_str == "::1"
            {
                continue;
            }

            for name in service_names {
                if name == self_name {
                    continue;
                }
                let name_lower = name.to_lowercase();
                if host_str == name_lower
                    || host_str == format!("{}-service", name_lower)
                    || host_str == format!("{}_service", name_lower)
                    || host_str == format!("{}service", name_lower)
                {
                    if !deps.contains(name) {
                        deps.push(name.clone());
                    }
                }
            }
        }
    }

    deps
}
