//! A scripted stand-in for the Claude Messages API on 127.0.0.1, so the real `LlmAdvisor`
//! (HTTP, retries, timeouts, parsing) runs in tests without the network or a key.
//! Each request takes the next scripted answer; the requests are recorded.

use std::{
    collections::VecDeque,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use serde_json::{Value, json};
use skillpath::advisor::{ApiKey, LlmSettings};

/// One scripted answer.
pub enum Answer {
    /// A valid plan: the input steps in order, half the rule minutes each, with a skip
    /// hint on the last step.
    Plan,
    /// Like `Plan`, with the steps changed first (dropped, reordered, ...).
    PlanWith(fn(Vec<Value>) -> Vec<Value>),
    /// An error status with extra headers.
    Status(u16, &'static [(&'static str, &'static str)]),
    /// A complete Messages reply body.
    Body(Value),
    /// Never answers in time.
    Hang,
}

/// A request the mock received.
pub struct Received {
    pub headers: HeaderMap,
    pub body: Value,
}

#[derive(Clone, Default)]
struct Mock {
    script: Arc<Mutex<VecDeque<Answer>>>,
    received: Arc<Mutex<Vec<Received>>>,
}

pub struct MockClaude {
    pub addr: SocketAddr,
    mock: Mock,
}

impl MockClaude {
    /// Starts a mock that gives `answers` in order (and 500 once they run out).
    pub async fn start(answers: impl IntoIterator<Item = Answer>) -> Self {
        let mock = Mock {
            script: Arc::new(Mutex::new(answers.into_iter().collect())),
            ..Mock::default()
        };
        let app = Router::new()
            .route("/v1/messages", post(answer))
            .with_state(mock.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { addr, mock }
    }

    /// Settings that reach this mock with a test key and short timeouts.
    pub fn settings(&self) -> LlmSettings {
        LlmSettings {
            endpoint: format!("http://{}/v1/messages", self.addr),
            attempt_timeout: Duration::from_millis(500),
            budget: Duration::from_secs(5),
            backoff: Duration::from_millis(10),
            ..LlmSettings::new(Some(ApiKey::new("sk-ant-test").unwrap()))
        }
    }

    pub fn hits(&self) -> usize {
        self.mock.received.lock().unwrap().len()
    }

    /// The first request received.
    pub fn first(&self) -> Received {
        let mut received = self.mock.received.lock().unwrap();
        assert!(!received.is_empty(), "no request reached the mock");
        received.remove(0)
    }
}

/// A Messages reply whose text block is `text`, after a thinking block.
pub fn reply(text: &str, stop_reason: &str) -> Value {
    json!({
        "id": "msg_test", "type": "message", "role": "assistant", "model": "claude-opus-5-5",
        "content": [
            {"type": "thinking", "thinking": "", "signature": "sig"},
            {"type": "text", "text": text}
        ],
        "stop_reason": stop_reason,
        "usage": {"input_tokens": 1, "output_tokens": 1}
    })
}

/// The steps Claude was asked about (from the user message's JSON context).
pub fn asked_steps(body: &Value) -> Vec<Value> {
    let context: Value =
        serde_json::from_str(body["messages"][0]["content"].as_str().unwrap()).unwrap();
    context["steps"].as_array().unwrap().clone()
}

fn plan(body: &Value, change: fn(Vec<Value>) -> Vec<Value>) -> Value {
    let asked = asked_steps(body);
    let last = asked.len().saturating_sub(1);
    let steps: Vec<Value> = asked
        .iter()
        .enumerate()
        .map(|(i, step)| {
            json!({
                "skill_id": step["skill_id"],
                "minutes": step["rule_minutes"].as_u64().unwrap() / 2,
                "rationale": format!("Claude: {} builds on your Go.", step["name"].as_str().unwrap()),
                "skip_reason": (i == last).then_some("Your Go covers most of it."),
            })
        })
        .collect();
    let steps = change(steps);
    reply(&json!({ "steps": steps }).to_string(), "end_turn")
}

async fn answer(State(mock): State<Mock>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let next = mock.script.lock().unwrap().pop_front();
    mock.received.lock().unwrap().push(Received {
        headers,
        body: body.clone(),
    });
    match next {
        Some(Answer::Plan) => Json(plan(&body, |steps| steps)).into_response(),
        Some(Answer::PlanWith(change)) => Json(plan(&body, change)).into_response(),
        Some(Answer::Status(code, extra)) => {
            let mut response = (
                StatusCode::from_u16(code).unwrap(),
                Json(json!({"type": "error", "error": {"type": "test_error", "message": "scripted"}})),
            )
                .into_response();
            for (name, value) in extra {
                response.headers_mut().insert(*name, value.parse().unwrap());
            }
            response
        }
        Some(Answer::Body(value)) => Json(value).into_response(),
        Some(Answer::Hang) => {
            tokio::time::sleep(Duration::from_secs(30)).await;
            StatusCode::GATEWAY_TIMEOUT.into_response()
        }
        None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
