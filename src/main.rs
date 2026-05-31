mod discovery;
mod extractor;
mod dependency;
mod printer;
mod watcher;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "port-hawk", about = "本地多微服务项目依赖链与端口冲突检测工具")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Check {
        #[arg(long, default_value = ".")]
        path: String,
    },
    Watch {
        #[arg(long, default_value = ".")]
        path: String,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Check { path } => {
            let root = std::path::Path::new(&path);
            if !root.exists() {
                eprintln!("错误: 路径不存在 - {}", path);
                std::process::exit(1);
            }

            let services = discovery::discover_services(root);

            if services.is_empty() {
                println!("未发现任何服务项目。");
                return;
            }

            let mut analyzed = extractor::extract_ports(&services);
            dependency::resolve_dependencies(&mut analyzed, &services);
            printer::print_tree(&analyzed, true);
        }
        Commands::Watch { path } => {
            let root = std::path::Path::new(&path);
            if !root.exists() {
                eprintln!("错误: 路径不存在 - {}", path);
                std::process::exit(1);
            }

            if let Err(e) = watcher::watch_path(root) {
                eprintln!("监控出错: {}", e);
                std::process::exit(1);
            }
        }
    }
}
