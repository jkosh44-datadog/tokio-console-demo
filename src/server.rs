use log::LevelFilter;
use observability::{
    Level, LoggerImpl, Observability, ObservabilityBuilder, TracingConfiguration,
    setup_global_tracing,
};
use std::time::Instant;
use tonic::{Request, Response, Status, transport::Server};

use hello_world::greeter_server::{Greeter, GreeterServer};
use hello_world::{HelloReply, HelloRequest};

const SERVICE_NAME: &'static str = "tokio-console-demo";

pub mod hello_world {
    tonic::include_proto!("helloworld"); // The string specified here must match the proto package name
}

#[derive(Debug, Default)]
pub struct MyGreeter {}

#[tonic::async_trait]
impl Greeter for MyGreeter {
    async fn say_hello(
        &self,
        request: Request<HelloRequest>, // Accept request of type HelloRequest
    ) -> Result<Response<HelloReply>, Status> {
        // Return an instance of type HelloReply
        println!("Got a request: {:?}", request);

        let reply = HelloReply {
            message: format!("Hello {}!", request.into_inner().name), // We must use .into_inner() as the fields of gRPC requests and responses are private
        };

        Ok(Response::new(reply)) // Send back our formatted greeting
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _obs = init_observability();

    let addr = "[::1]:50051".parse()?;
    let greeter = MyGreeter::default();

    Server::builder()
        .add_service(GreeterServer::new(greeter))
        .serve(addr)
        .await?;

    Ok(())
}

fn init_observability() -> Observability {
    let tracing_config =
        TracingConfiguration::new(SERVICE_NAME.to_string(), "tokio-console-demo-telemetry")
            .with_dd_trace(dd_trace::Config::builder())
            .enable_tokio_console();

    let obs = ObservabilityBuilder::new()
        .with_tags(vec![("service.name", SERVICE_NAME)])
        .with_logger_impl(LoggerImpl::StdoutWithTags(Level::Info, Instant::now()))
        .build()
        .unwrap()
        .with_tracing(tracing_config)
        .expect("unable to create tracing configuration");

    setup_global_tracing(&obs).expect("tracing already set");

    log::set_max_level(LevelFilter::Info);
    log::set_boxed_logger(Box::new(obs.clone())).expect("logger already set");

    obs
}
