use clap::{Parser, Subcommand};
use sea_orm::Database;
use tracing::info;

mod balance_history;
mod config;
mod maintenance;
mod upstream;
mod web;

#[derive(Parser)]
#[command(about = "Record and expose upstream balance totals")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    Init,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();
    let config = config::load()?;
    if config.max_hours < 0 {
        return Err("max_hours must be non-negative".into());
    }
    let db = Database::connect(&config.database).await?;

    match cli.command {
        Some(Command::Init) => {
            maintenance::initialize_database(&db).await?;
            info!("database schema synchronized");
        }
        None => web::run(config, db).await?,
    }
    Ok(())
}
