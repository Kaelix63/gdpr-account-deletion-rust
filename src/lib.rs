use std::env;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InfraiError {
    MissingApiKey,
    Rejected { code: String, message: String, status: u16 },
    Transport(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub ok: bool,
    pub data: String,
    pub error: Option<String>,
    pub metadata: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub authorization: String,
    pub body: Option<String>,
}

pub trait Transport {
    fn send(&self, request: HttpRequest) -> Result<(u16, Envelope), InfraiError>;
}

pub struct InfraiClient<T> {
    pub base_url: String,
    key: String,
    pub transport: T,
}

impl<T: Transport> InfraiClient<T> {
    pub fn from_environment(transport: T) -> Result<Self, InfraiError> {
        let key = env::var("INFRAI_API_KEY").map_err(|_| InfraiError::MissingApiKey)?;
        Ok(Self { base_url: "https://api.infrai.cc/v1".to_string(), key, transport })
    }

    fn call(&self, method: &str, path: &str, body: Option<String>) -> Result<Envelope, InfraiError> {
        let request = HttpRequest {
            method: method.to_string(),
            path: path.to_string(),
            authorization: format!("Bearer {}", self.key),
            body,
        };
        let (status, envelope) = self.transport.send(request)?;
        if !envelope.ok {
            let message = envelope.error.clone().unwrap_or_else(|| "request rejected".to_string());
            return Err(InfraiError::Rejected { code: "business rejection".to_string(), message, status });
        }
        if status == 429 {
            return Err(InfraiError::Transport("retry with exponential backoff and Retry-After".to_string()));
        }
        if status >= 500 {
            return Err(InfraiError::Transport(format!("server status {}", status)));
        }
        Ok(envelope)
    }

    pub async fn revoke_sessions_and_key(&self, user_id: &str, sessions: &[&str], account_key_id: &str) -> Result<DeletionDecision, InfraiError> {
        self.call("GET", &format!("/v1/auth/session/list_for_user/{}", user_id), None)?;
        for session_id in sessions {
            let body = format!(r#"{{"session_id":"{}"}}"#, session_id);
            self.call("POST", &format!("/v1/auth/session/revoke/{}", session_id), Some(body))?;
        }
        self.call("DELETE", &format!("/v1/account/keys/revoke/{}", account_key_id), None)?;
        Ok(DeletionDecision::ReadyForTenantRemoval)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeletionDecision { ReadyForTenantRemoval }

pub fn onboarding_request(email: &str, idempotency_key: &str) -> HttpRequest {
    HttpRequest {
        method: "POST".to_string(),
        path: "/v1/auth/user/create".to_string(),
        authorization: "Bearer <INFRAI_API_KEY>".to_string(),
        body: Some(format!(r#"{{"email":"{}","password":"initial-secret","name":"Tenant admin","metadata":{{"tenant":"acme"}},"vendor":"in-house","mode":"default_vendor","idempotency_key":"{}"}}"#, email, idempotency_key)),
    }
}

pub fn temporary_key_requests() -> [HttpRequest; 3] {
    [
        HttpRequest { method: "POST".to_string(), path: "/v1/account/keys/create".to_string(), authorization: "Bearer <INFRAI_API_KEY>".to_string(), body: Some(r#"{"project_id":"tenant-acme","name":"rotation-check","scopes":["tenant:write"],"idempotency_key":"rotate-check-1"}"#.to_string()) },
        HttpRequest { method: "POST".to_string(), path: "/v1/account/keys/rotate/temp-key-id".to_string(), authorization: "Bearer <INFRAI_API_KEY>".to_string(), body: Some(r#"{"grace_hours":1,"idempotency_key":"rotate-check-2"}"#.to_string()) },
        HttpRequest { method: "DELETE".to_string(), path: "/v1/account/keys/revoke/temp-key-id".to_string(), authorization: "Bearer <INFRAI_API_KEY>".to_string(), body: None },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Recorder { requests: std::sync::Mutex<Vec<HttpRequest>> }
    impl Transport for Recorder {
        fn send(&self, request: HttpRequest) -> Result<(u16, Envelope), InfraiError> {
            self.requests.lock().unwrap().push(request);
            Ok((200, Envelope { ok: true, data: "done".to_string(), error: None, metadata: None }))
        }
    }

    #[test]
    fn deletion_is_ready_only_after_each_session_and_account_key() {
        env::set_var("INFRAI_API_KEY", "test-key");
        let recorder = Recorder { requests: std::sync::Mutex::new(Vec::new()) };
        let client = InfraiClient::from_environment(recorder).unwrap();
        let decision = super::block_on(client.revoke_sessions_and_key("user-7", &["s-1", "s-2"], "key-9")).unwrap();
        assert_eq!(decision, DeletionDecision::ReadyForTenantRemoval);
        assert_eq!(client.transport.requests.lock().unwrap().len(), 4);
    }
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {}
    fn clone(_: *const ()) -> RawWaker { RawWaker::new(std::ptr::null(), &VTABLE) }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop { if let Poll::Ready(value) = future.as_mut().poll(&mut context) { return value; } }
}
