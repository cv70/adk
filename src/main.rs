//! ADK应用主程序 - CLI入口

use adk::cli::Cli;
use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 解析命令行参数
    let cli = Cli::parse();
    
    // 执行命令
    cli.execute()?;
    
    Ok(())
}
