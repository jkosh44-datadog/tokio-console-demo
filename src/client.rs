use clap::{Parser, Subcommand};
use hello_world::DemoRequest;
use hello_world::greeter_client::GreeterClient;

pub mod hello_world {
    tonic::include_proto!("helloworld");
}

#[derive(Debug, Parser)]
#[command(version, about, long_about = None)]
struct Args {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Sleep,
    BlockRuntime,
    BlockRuntimeWithYield,
    Deadlock,
    SpawnBlocking,
    Leak,
    Resources,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    let mut client = GreeterClient::connect("http://[::1]:50051").await?;

    let request = tonic::Request::new(DemoRequest { id: 42 });

    let response = match args.command {
        Commands::Sleep => client.sleep(request).await?,
        Commands::BlockRuntime => client.block_runtime(request).await?,
        Commands::BlockRuntimeWithYield => client.block_runtime_with_yield(request).await?,
        Commands::Deadlock => client.deadlock(request).await?,
        Commands::SpawnBlocking => client.spawn_blocking(request).await?,
        Commands::Leak => client.leak(request).await?,
        Commands::Resources => client.resources(request).await?,
    };

    println!("RESPONSE={:?}", response);

    Ok(())
}
