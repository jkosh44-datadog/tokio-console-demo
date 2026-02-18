mod client;

use log::LevelFilter;
use observability::{
    Level, LoggerImpl, Observability, ObservabilityBuilder, TracingConfiguration,
    setup_global_tracing,
};
use std::sync::Arc;
use std::time::Instant;
use tonic::{Request, Response, Status, transport::Server};

use hello_world::greeter_server::{Greeter, GreeterServer};
use hello_world::{DemoReply, DemoRequest, HelloReply, HelloRequest};

const SERVICE_NAME: &'static str = "tokio-console-demo";

const BLOCKING_THREADS: usize = 32;

pub mod hello_world {
    tonic::include_proto!("helloworld"); // The string specified here must match the proto package name
}

#[derive(Debug, Default)]
pub struct MyGreeter {
    resource_lock: Arc<tokio::sync::Mutex<()>>,
}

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

    async fn sleep(&self, _request: Request<DemoRequest>) -> Result<Response<DemoReply>, Status> {
        tokio::task::Builder::new()
            .name("sleep")
            .spawn(async {
                for _ in 0..15 {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                }
            })?
            .await
            .unwrap();
        Ok(Response::new(DemoReply {}))
    }

    async fn block_runtime(
        &self,
        _request: Request<DemoRequest>,
    ) -> Result<Response<DemoReply>, Status> {
        tokio::task::Builder::new()
            .name("block-runtime")
            .spawn(async {
                std::thread::sleep(std::time::Duration::from_secs(15));
            })?
            .await
            .unwrap();
        Ok(Response::new(DemoReply {}))
    }

    async fn block_runtime_with_yield(
        &self,
        _request: Request<DemoRequest>,
    ) -> Result<Response<DemoReply>, Status> {
        tokio::task::Builder::new()
            .name("block-runtime-with-yield")
            .spawn(async {
                tokio::task::yield_now().await;
                std::thread::sleep(std::time::Duration::from_secs(15));
            })?
            .await
            .unwrap();
        Ok(Response::new(DemoReply {}))
    }

    async fn deadlock(
        &self,
        _request: Request<DemoRequest>,
    ) -> Result<Response<DemoReply>, Status> {
        tokio::task::Builder::new()
            .name("deadlock")
            .spawn(async {
                let lock = tokio::sync::Mutex::new(());
                let _guard = lock.lock().await;
                let _other_guard = lock.lock().await;
            })?
            .await
            .unwrap();
        Ok(Response::new(DemoReply {}))
    }

    async fn spawn_blocking(
        &self,
        _request: Request<DemoRequest>,
    ) -> Result<Response<DemoReply>, Status> {
        let mut handles = Vec::with_capacity(2 * BLOCKING_THREADS);
        for _ in 0..2 * BLOCKING_THREADS {
            let handle = tokio::task::Builder::new()
                .name("blocking-example")
                .spawn_blocking(|| {
                    std::thread::sleep(std::time::Duration::from_secs(15));
                })?;
            handles.push(handle);
        }
        for handle in handles {
            handle.await.unwrap();
        }
        Ok(Response::new(DemoReply {}))
    }

    async fn leak(&self, _request: Request<DemoRequest>) -> Result<Response<DemoReply>, Status> {
        tokio::task::Builder::new()
            .name("leak")
            .spawn(async {
                std::future::pending::<()>().await;
            })?
            .await
            .unwrap();
        Ok(Response::new(DemoReply {}))
    }

    async fn resources(
        &self,
        request: Request<DemoRequest>,
    ) -> Result<Response<DemoReply>, Status> {
        let resource_lock = Arc::clone(&self.resource_lock);
        tokio::task::Builder::new()
            .name("resources")
            .spawn(async move {
                let (tx, rx) = tokio::sync::oneshot::channel();
                let _guard = resource_lock.lock().await;
                let send_handle = tokio::task::Builder::new()
                    .name("sender")
                    .spawn(async move {
                        tx.send(request.into_inner().id).unwrap();
                    })
                    .unwrap();
                let recv_handle = tokio::task::Builder::new()
                    .name("receiver")
                    .spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                        let id = rx.await.unwrap();
                        println!("{id}");
                    })
                    .unwrap();
                send_handle.await.unwrap();
                recv_handle.await.unwrap();
            })?
            .await
            .unwrap();
        Ok(Response::new(DemoReply {}))
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Build custom Tokio runtime with configurable blocking thread pool
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .max_blocking_threads(BLOCKING_THREADS)
        .build()?;

    runtime.block_on(async_main())
}

async fn async_main() -> Result<(), Box<dyn std::error::Error>> {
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
