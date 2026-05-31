use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ServiceConfig {
    pub name: String,
    pub path: PathBuf,
    pub config_files: Vec<PathBuf>,
}

pub fn discover_services(root: &Path) -> Vec<ServiceConfig> {
    let mut services: Vec<ServiceConfig> = Vec::new();
    let mut seen_names: HashMap<String, PathBuf> = HashMap::new();
    let mut visited_canonical: HashSet<PathBuf> = HashSet::new();

    if let Ok(canonical) = root.canonicalize() {
        visited_canonical.insert(canonical);
    }

    let service_markers = [
        "pom.xml",
        "build.gradle",
        "build.gradle.kts",
        "package.json",
        "Cargo.toml",
        "go.mod",
        "requirements.txt",
        "pyproject.toml",
        "Gemfile",
    ];

    let config_patterns = [
        "application.yml",
        "application.yaml",
        "application.properties",
        "bootstrap.yml",
        "bootstrap.yaml",
        "bootstrap.properties",
        "config.toml",
        "config.yaml",
        "config.yml",
        "config.json",
        ".env",
        "appsettings.json",
        "appsettings.Development.json",
    ];

    for entry in walkdir::WalkDir::new(root)
        .max_depth(4)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.path_is_symlink() {
                return false;
            }
            !is_ignored_dir(e.path())
        })
    {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();

        if !path.is_dir() {
            continue;
        }

        let canonical = match path.canonicalize() {
            Ok(c) => c,
            Err(_) => path.to_path_buf(),
        };

        if !visited_canonical.insert(canonical.clone()) {
            continue;
        }

        let is_service = service_markers.iter().any(|marker| {
            path.join(marker).exists()
        });

        if !is_service {
            continue;
        }

        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        if seen_names.contains_key(&name) {
            continue;
        }

        let config_files = collect_config_files(path, &config_patterns);

        if config_files.is_empty() {
            continue;
        }

        seen_names.insert(name.clone(), path.to_path_buf());
        services.push(ServiceConfig {
            name,
            path: path.to_path_buf(),
            config_files,
        });
    }

    services
}

fn collect_config_files(dir: &Path, patterns: &[&str]) -> Vec<PathBuf> {
    let mut result = Vec::new();
    let mut visited_canonical: HashSet<PathBuf> = HashSet::new();

    if let Ok(canonical) = dir.canonicalize() {
        visited_canonical.insert(canonical);
    }

    for entry in walkdir::WalkDir::new(dir)
        .max_depth(4)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.path_is_symlink() {
                return false;
            }
            !is_ignored_dir(e.path())
        })
    {
        let Ok(entry) = entry else {
            continue;
        };

        if !entry.file_type().is_file() {
            continue;
        }

        let path = entry.path();
        let file_name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        if patterns.iter().any(|p| file_name == *p) {
            result.push(path.to_path_buf());
        }

        if file_name.starts_with("application-")
            && (file_name.ends_with(".yml")
                || file_name.ends_with(".yaml")
                || file_name.ends_with(".properties"))
        {
            result.push(path.to_path_buf());
        }
    }

    result
}

fn is_ignored_dir(path: &Path) -> bool {
    const IGNORED: &[&str] = &[
        "node_modules",
        ".git",
        ".svn",
        "target",
        "build",
        "dist",
        ".gradle",
        ".idea",
        ".vscode",
        "__pycache__",
        ".next",
        "vendor",
        ".cargo",
        "out",
    ];

    path.is_dir()
        && path
            .file_name()
            .map(|n| IGNORED.iter().any(|ig| n == *ig))
            .unwrap_or(false)
}
