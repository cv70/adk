//! CLI工具和模板生成器模块

use std::path::Path;
use std::fs;
use std::io::{Write, BufRead, BufReader};
use std::env;
use std::process::Command;
use clap::{Parser, Subcommand, ArgAction};

/// Rust Agent CLI工具
#[derive(Parser)]
#[command(name = "rust-agent")]
#[command(about = "一站式Rust智能体应用开发框架", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// 创建新的智能体项目
    New {
        #[arg(short, long)]
        name: String,
        #[arg(short, long, default_value = "default")]
        template: String,
    },
    /// 生成智能体模板
    Generate {
        #[arg(short, long)]
        template: String,
        #[arg(short, long)]
        output: Option<String>,
    },
    /// 运行智能体
    Run {
        #[arg(short, long)]
        config: Option<String>,
    },
    /// 列出可用模板
    ListTemplates,
}

impl Cli {
    pub fn execute(&self) -> Result<(), Box<dyn std::error::Error>> {
        match &self.command {
            Commands::New { name, template } => self.create_project(name, template)?,
            Commands::Generate { template, output } => self.generate_template(template, output)?,
            Commands::Run { config } => self.run_agent(config)?,
            Commands::ListTemplates => self.list_templates()?,
        }
        Ok(())
    }

    fn create_project(&self, name: &str, template: &str) -> Result<(), Box<dyn std::error::Error>> {
        let project_path = Path::new(name);
        
        if project_path.exists() {
            return Err(format!("项目目录 '{}' 已存在", name).into());
        }
        
        fs::create_dir_all(project_path)?;
        
        // 复制模板文件
        self.copy_template_files(template, project_path)?;
        
        // 初始化git仓库
        let status = Command::new("git")
            .arg("init")
            .current_dir(project_path)
            .status()?;
        
        if !status.success() {
            eprintln!("警告: 无法初始化git仓库");
        }
        
        println!("成功创建新项目: {}", name);
        println!("进入项目目录并运行: cargo run");
        
        Ok(())
    }

    fn copy_template_files(&self, template: &str, target: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let template_dir = match template {
            "default" => "templates/default",
            "multi-agent" => "templates/multi-agent",
            "llm-only" => "templates/llm-only",
            _ => return Err(format!("未知模板: {}", template).into()),
        };
        
        // 复制模板目录内容
        let template_path = Path::new(template_dir);
        if !template_path.exists() {
            return Err(format!("模板目录不存在: {}", template_dir).into());
        }
        
        for entry in fs::read_dir(template_path)? {
            let entry = entry?;
            let path = entry.path();
            let dest = target.join(entry.file_name());
            
            if path.is_dir() {
                fs::create_dir_all(&dest)?;
                for file in fs::read_dir(&path)? {
                    let file = file?;
                    let file_path = file.path();
                    let dest_file = dest.join(file.file_name());
                    fs::copy(file_path, dest_file)?;
                }
            } else {
                fs::copy(path, dest)?;
            }
        }
        
        Ok(())
    }

    fn generate_template(&self, template: &str, output: &Option<String>) -> Result<(), Box<dyn std::error::Error>> {
        let output_path = output.as_ref().map_or_else(
            || Path::new(&format!("{}.zip", template)),
            |p| Path::new(p)
        );
        
        // 创建临时目录
        let temp_dir = tempfile::tempdir()?;
        let temp_path = temp_dir.path();
        
        // 复制模板文件
        self.copy_template_files(template, temp_path)?;
        
        // 创建zip文件
        let mut archive = zip::ZipWriter::new(fs::File::create(output_path)?);
        let options = zip::write::FileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(0o755);
        
        for entry in walkdir::WalkDir::new(temp_path) {
            let entry = entry?;
            let path = entry.path();
            let relative_path = path.strip_prefix(temp_path)?;
            
            if path.is_file() {
                archive.start_file(relative_path.to_string_lossy(), options)?;
                let mut file = fs::File::open(path)?;
                std::io::copy(&mut file, &mut archive)?;
            }
        }
        
        archive.finish()?;
        
        println!("模板已生成: {}", output_path.display());
        Ok(())
    }

    fn run_agent(&self, config: &Option<String>) -> Result<(), Box<dyn std::error::Error>> {
        let config_path = config.as_ref().map_or_else(
            || "config/agent.toml",
            |p| p.as_str()
        );
        
        // 检查配置文件是否存在
        if !Path::new(config_path).exists() {
            return Err(format!("配置文件不存在: {}", config_path).into());
        }
        
        // 运行主程序
        let status = Command::new("cargo")
            .arg("run")
            .arg("--")
            .arg("--config")
            .arg(config_path)
            .status()?;
        
        if !status.success() {
            return Err("运行智能体失败".into());
        }
        
        Ok(())
    }

    fn list_templates(&self) -> Result<(), Box<dyn std::error::Error>> {
        println!("可用模板:");
        println!("  default: 基础智能体模板");
        println!("  multi-agent: 多智能体协作模板");
        println!("  llm-only: 仅LLM模型模板");
        
        Ok(())
    }
}