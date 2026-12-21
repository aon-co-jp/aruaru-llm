//! Loopback-only aruaru-llm Connect worker. No news jobs, model downloads or web search.
#[allow(dead_code)]
#[path = "../src/bow_fallback.rs"]
mod bow_fallback;
#[allow(dead_code)]
#[path = "../src/scoring.rs"]
mod scoring;
use http_body_util::{BodyExt, Limited};
use open_runo_poem_compat::hyper_compat::json_response;
use open_runo_poem_compat::{
    handler_fn, post, Request, Response, Route, Server, StatusCode, TcpListener,
};
use opencuda_core::GpuDevice;
use opencuda_cpu::CpuDevice;
use serde_json::json;
use std::{net::SocketAddr, sync::Arc};

#[derive(serde::Deserialize)]
struct Input {
    query: String,
    documents: Vec<String>,
}

async fn rerank(
    req: Request,
    dev: Arc<dyn GpuDevice>,
    slots: Arc<tokio::sync::Semaphore>,
) -> Response {
    let bad = || {
        json_response(
            StatusCode::BAD_REQUEST,
            &json!({"code":"invalid_argument","message":"Invalid local request"}),
        )
    };
    if req.headers().contains_key("origin")
        || req.headers().get("x-tenant").and_then(|s| s.to_str().ok()) != Some("aruaru-search")
    {
        return bad();
    }
    let Ok(permit) = slots.try_acquire_owned() else {
        return json_response(
            StatusCode::TOO_MANY_REQUESTS,
            &json!({"code":"resource_exhausted","message":"Busy"}),
        );
    };
    let Ok(body) = Limited::new(req.into_body(), 65536).collect().await else {
        return bad();
    };
    let bytes = body.to_bytes();
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return bad();
    };
    let Ok(input) = rjson::secure::from_str_secure::<Input>(
        text,
        &rjson::secure::Limits {
            max_bytes: 65536,
            ..Default::default()
        },
    ) else {
        return bad();
    };
    if input.query.trim().is_empty()
        || input.query.chars().count() > 300
        || !(1..=15).contains(&input.documents.len())
    {
        return bad();
    }
    let result = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<f32>> {
        let _permit = permit;
        let query = scoring::embed(&dev, input.query.trim(), true)?;
        input
            .documents
            .iter()
            .map(|doc| {
                let value =
                    scoring::embed(&dev, &doc.chars().take(400).collect::<String>(), false)?;
                Ok(open_cuda_bert::cosine_similarity(&query, &value))
            })
            .collect()
    })
    .await;
    match result {
        Ok(Ok(scores)) => json_response(
            StatusCode::OK,
            &json!({"scores":scores,"engine":"aruaru-llm-local"}),
        ),
        _ => json_response(
            StatusCode::SERVICE_UNAVAILABLE,
            &json!({"code":"unavailable","message":"Local embedding model unavailable"}),
        ),
    }
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let dev: Arc<dyn GpuDevice> = CpuDevice::new(0);
    let slots = Arc::new(tokio::sync::Semaphore::new(1));
    let app = Route::new().at(
        "/aruaru_llm.Llm/Rerank",
        post(handler_fn(move |req, _| {
            rerank(req, dev.clone(), slots.clone())
        })),
    );
    let bind: SocketAddr = "127.0.0.1:4600".parse()?;
    let (_, handle) = Server::new(TcpListener::bind(bind)).run(app).await?;
    tokio::select! {_=handle=>{},_=tokio::signal::ctrl_c()=>{}}
    Ok(())
}
