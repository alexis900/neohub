//! End-to-end identity tests against a simulated NeoID provider.
//!
//! Database-backed tests are ignored by default. Run them with
//! `TEST_DATABASE_URL=... cargo test -p neohub-api --test auth -- --ignored`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::extract::{Form, Path, State};
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use http_body_util::BodyExt as _;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use neohub_api::{ApiError, AppState, CurrentPrincipal, router, with_permission};
use neohub_core::Secret;
use neohub_identity::{ALL_PERMISSIONS, IdentityConfig, IdentityOptions, IdentityService};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tower::ServiceExt as _;
use url::Url;
use uuid::Uuid;

const CLIENT_ID: &str = "neohub";
const CLIENT_SECRET: &str = "client-secret";
const PUBLIC_ISSUER: &str = "http://localhost:8080";
const ORGANIZATION: &str = "homelab";

struct MockKeys {
    encoding: EncodingKey,
    n: String,
    e: String,
}

const TEST_PRIVATE_KEY_PEM: &str = r"-----BEGIN PRIVATE KEY-----
MIIEvgIBADANBgkqhkiG9w0BAQEFAASCBKgwggSkAgEAAoIBAQC7BDxs89w0Zgo6
jv/L1VwDRsVJB66Ce0nJAMIDe/UhFcuO+xSIK8G34n/SXwJZ0pCLfnfnI+uJS4+K
5LUmwOgt1oTUSzJhgO7IQbnis5N2jRsKkiDnjLhZ3DjGhumQx/A37Su3SEYPnmAH
eNy+0ar7EbFfnyFoaazrvmO09XdyGWVfG/seR6GV4cHLChawilmhZdvXQYcUC1CM
NXcWXiir0SZYGI3Rq3GBgo56tWOXswcmVo//YYYa6jWtLdPKilZjdf+pCB9AjBaa
QodCWDdbkxcGX2aZrVY8RfVcHOj5nF2/RjVQ4uLu6ZqDhotmM1X3Z7X/4OthSgNX
XlZ5vXC3AgMBAAECggEAAKB8eBk8ybbbNUK7KKRRX+4ZC57O3gsfg1xr5eXW+yCK
oya9fw2etJXGIjZTxbUimzgpYRk3vmdl6r1hCgqm6R1dTjknLTY8SMNSs24I5lq/
iR5EJKYt2WnWoZi+bBLUptx0Y6JbFVCmfZVZBZS/UeA0isp0chM1aR09v0dr2wvl
hUOofXqLCtutB1ZuRUphuH9cSSdum/xIbOD8HPZ2BLkAphRu6LB6obI2FYSdto+v
4PlBCAchOzccZuKUaqcO5JZm4zL0yIZ+RU1JIbcjWCsUtD6DDipKLYRgcr+TP/2+
mO9/pg0N0gxjb7VdnqeBplWWHcg8FH7IkLSzKpiEAQKBgQDpiWkVRKS7AAQtkIb/
VmxXiNyTKf8vO51bwO+aChMNjWN6Vl3EUB9XVBqL03KOm3AbYP3YEBlj2vDElYls
nh34YU28cqZsXekTGO6vArPiFv2eOXQh3VaCipCJj5DOWpjV1dJL+u9KbIC/+MyD
89Qh0IgXooPivF2oLHkMLHLJFwKBgQDNAVDVSQzkgbcLH57tUiRt9eDFe7Fu8Dc0
iNwNzu19JOtif0sarjJ3ddPWoHd8u68De3lm1guSJEHKpwPb42ODghEpwdoZbWj/
Ke47gARA1mNzwBeduZioEErXlGx4gxqTlUHc3r0mHs1N/FXd9Y8AWuo9YL59yEEB
8ZvfocQZYQKBgQCDdlKtIkMI8W1oqN8VhXTfoa9pOE7qK8jdCbLXJ6yqCFljWJLY
G7JI2pNG+vSVynJFN0guBIIGcAzw3KzLdAay9zNnTbLZddPqaDKUWhUgxIhoNTdm
iM5WFeJfTW3ae61lUkRbeRqS7plbd5bJAMz9bAHwLA/J5vdh4AcUD0FeaQKBgQCI
HlaIt89qrkJWjXFeDIuJw5eyKJZAnhlZtYG/XWVNEcWFChZZKc7yiPbWbIfJ92iW
fFa4lGjsaUyR/WFPkGUT/bndqwxgk8gCnNnFAhRQ5Mj2I1bK8F/PP7oh+DgpsItl
8NXhjLe05wDUxjZRgWmpB7S+ek0hgWTAoKcpzuRBIQKBgCR1v7bdGBbFAmzY8ey/
S8IzWGtVz9G0KB2V1ZYJb+gOkkdjcQqFbAKvifDlMYyJ4iw4YIpLxBlvgzi2nG5A
9FsDi7ANDx8raMkl6NYeKu6qdBUKEhF7F2BxEdNK6FXiRYEIsJWDK5iEzCjhT4f/
o/0l18vqEtPvhPJsinjtMgcq
-----END PRIVATE KEY-----";
const TEST_KEY_N: &str = "uwQ8bPPcNGYKOo7_y9VcA0bFSQeugntJyQDCA3v1IRXLjvsUiCvBt-J_0l8CWdKQi3535yPriUuPiuS1JsDoLdaE1EsyYYDuyEG54rOTdo0bCpIg54y4Wdw4xobpkMfwN-0rt0hGD55gB3jcvtGq-xGxX58haGms675jtPV3chllXxv7HkehleHBywoWsIpZoWXb10GHFAtQjDV3Fl4oq9EmWBiN0atxgYKOerVjl7MHJlaP_2GGGuo1rS3TyopWY3X_qQgfQIwWmkKHQlg3W5MXBl9mma1WPEX1XBzo-Zxdv0Y1UOLi7umag4aLZjNV92e1_-DrYUoDV15Web1wtw";
const TEST_KEY_E: &str = "AQAB";

fn keys() -> &'static MockKeys {
    static KEYS: OnceLock<MockKeys> = OnceLock::new();
    KEYS.get_or_init(|| MockKeys {
        encoding: EncodingKey::from_rsa_pem(TEST_PRIVATE_KEY_PEM.as_bytes()).expect("encoding key"),
        n: TEST_KEY_N.to_owned(),
        e: TEST_KEY_E.to_owned(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IdTokenFault {
    WrongNonce,
    WrongAudience,
    WrongIssuer,
    BadSignature,
    Hs256,
    Expired,
    UnknownKid,
}

#[derive(Debug, Clone)]
struct IdentityData {
    subject: String,
    org: String,
    org_id: String,
    name: Option<String>,
    email: Option<String>,
    permissions: Vec<String>,
}

#[derive(Debug, Clone)]
struct CodeData {
    redirect_uri: String,
    challenge: String,
    nonce: String,
    identity: IdentityData,
}

#[derive(Debug, Clone)]
struct AccessData {
    identity: IdentityData,
}

#[derive(Debug, Clone)]
struct RefreshData {
    identity: IdentityData,
}

#[derive(Debug)]
struct OpState {
    issuer: String,
    active_kid: String,
    fault: Option<IdTokenFault>,
    reject_exchange: bool,
    fail_refresh: bool,
    userinfo_override: Option<Value>,
    identity: IdentityData,
    codes: HashMap<String, CodeData>,
    access_tokens: HashMap<String, AccessData>,
    refresh_tokens: HashMap<String, RefreshData>,
    used_refresh: HashSet<String>,
    revoked_refresh: HashSet<String>,
    token_requests: Vec<(String, String)>,
    revoke_requests: Vec<String>,
    jwks_fetches: usize,
    last_access: Option<String>,
    last_refresh: Option<String>,
}

impl OpState {
    fn new(issuer: String) -> Self {
        Self {
            issuer,
            active_kid: "kid-1".to_owned(),
            fault: None,
            reject_exchange: false,
            fail_refresh: false,
            userinfo_override: None,
            identity: IdentityData {
                subject: format!("subject-{}", Uuid::now_v7()),
                org: ORGANIZATION.to_owned(),
                org_id: "org-homelab".to_owned(),
                name: Some("Ada".to_owned()),
                email: Some("ada@example.test".to_owned()),
                permissions: ALL_PERMISSIONS
                    .iter()
                    .map(|value| (*value).to_owned())
                    .collect(),
            },
            codes: HashMap::new(),
            access_tokens: HashMap::new(),
            refresh_tokens: HashMap::new(),
            used_refresh: HashSet::new(),
            revoked_refresh: HashSet::new(),
            token_requests: Vec::new(),
            revoke_requests: Vec::new(),
            jwks_fetches: 0,
            last_access: None,
            last_refresh: None,
        }
    }

    fn issue_tokens(&mut self, identity: &IdentityData, nonce: Option<String>) -> Value {
        let access = format!("access-{}", Uuid::now_v7());
        let refresh = format!("refresh-{}", Uuid::now_v7());
        self.access_tokens.insert(
            access.clone(),
            AccessData {
                identity: identity.clone(),
            },
        );
        self.refresh_tokens.insert(
            refresh.clone(),
            RefreshData {
                identity: identity.clone(),
            },
        );
        self.last_access = Some(access.clone());
        self.last_refresh = Some(refresh.clone());
        let id_token = self.sign_id_token(identity, nonce);
        json!({
            "access_token": access,
            "token_type": "Bearer",
            "expires_in": 600,
            "id_token": id_token,
            "refresh_token": refresh,
            "scope": "openid profile email offline_access"
        })
    }

    fn sign_id_token(&self, identity: &IdentityData, nonce: Option<String>) -> String {
        let now = unix_now();
        let mut iss = self.issuer.clone();
        let mut aud = CLIENT_ID.to_owned();
        let mut token_nonce = nonce;
        let mut exp = now + 600;
        let mut iat = now;
        let mut kid = self.active_kid.clone();
        let mut alg = Algorithm::RS256;
        match self.fault {
            Some(IdTokenFault::WrongNonce) => token_nonce = Some("wrong-nonce".to_owned()),
            Some(IdTokenFault::WrongAudience) => aud = "other-client".to_owned(),
            Some(IdTokenFault::WrongIssuer) => iss = "https://evil.example".to_owned(),
            Some(IdTokenFault::Hs256) => alg = Algorithm::HS256,
            Some(IdTokenFault::Expired) => {
                exp = now - 3600;
                iat = now - 7200;
            }
            Some(IdTokenFault::UnknownKid) => kid = "unknown-kid".to_owned(),
            Some(IdTokenFault::BadSignature) | None => {}
        }
        let mut claims = json!({
            "iss": iss,
            "sub": identity.subject,
            "aud": aud,
            "exp": exp,
            "iat": iat,
            "auth_time": now,
            "amr": ["pwd"],
            "aal": 2,
            "acr": "urn:neoid:aal2",
            "sid": format!("sid-{}", identity.subject),
            "name": identity.name,
            "email": identity.email,
            "org": identity.org,
            "org_id": identity.org_id
        });
        if let Some(nonce) = token_nonce {
            claims["nonce"] = Value::String(nonce);
        }
        let header = Header {
            typ: Some("JWT".to_owned()),
            alg,
            kid: Some(kid),
            ..Header::default()
        };
        let token = if alg == Algorithm::HS256 {
            encode(
                &header,
                &claims,
                &EncodingKey::from_secret(CLIENT_SECRET.as_bytes()),
            )
        } else {
            encode(&header, &claims, &keys().encoding)
        }
        .expect("sign id token");
        if self.fault == Some(IdTokenFault::BadSignature) {
            let (prefix, signature) = token.rsplit_once('.').expect("jwt signature");
            let mut chars: Vec<char> = signature.chars().collect();
            chars[0] = if chars[0] == 'A' { 'B' } else { 'A' };
            let mutated: String = chars.into_iter().collect();
            format!("{prefix}.{mutated}")
        } else {
            token
        }
    }
}

#[derive(Clone)]
struct MockOp {
    state: Arc<Mutex<OpState>>,
}

impl MockOp {
    fn new(issuer: String) -> Self {
        Self {
            state: Arc::new(Mutex::new(OpState::new(issuer))),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, OpState> {
        self.state.lock().expect("mock op lock")
    }

    fn set_permissions(&self, permissions: &[&str]) {
        self.lock().identity.permissions = permissions
            .iter()
            .map(|value| (*value).to_owned())
            .collect();
    }

    fn set_identity(&self, subject: &str, org: &str, org_id: &str) {
        let mut state = self.lock();
        state.identity.subject = subject.to_owned();
        state.identity.org = org.to_owned();
        state.identity.org_id = org_id.to_owned();
    }

    fn set_fault(&self, fault: Option<IdTokenFault>) {
        self.lock().fault = fault;
    }

    fn set_reject_exchange(&self, reject: bool) {
        self.lock().reject_exchange = reject;
    }

    fn set_fail_refresh(&self, fail: bool) {
        self.lock().fail_refresh = fail;
    }

    fn set_active_kid(&self, kid: &str) {
        self.lock().active_kid = kid.to_owned();
    }

    fn set_userinfo_override(&self, value: Option<Value>) {
        self.lock().userinfo_override = value;
    }

    fn revoke_last_access(&self) {
        let mut state = self.lock();
        if let Some(access) = state.last_access.take() {
            state.access_tokens.remove(&access);
        }
    }

    fn last_access(&self) -> String {
        self.lock().last_access.clone().expect("last access token")
    }

    fn last_refresh(&self) -> String {
        self.lock()
            .last_refresh
            .clone()
            .expect("last refresh token")
    }

    fn refresh_requests(&self) -> Vec<String> {
        self.lock()
            .token_requests
            .iter()
            .filter(|(grant, _)| grant == "refresh_token")
            .map(|(_, token)| token.clone())
            .collect()
    }

    fn revoke_requests(&self) -> Vec<String> {
        self.lock().revoke_requests.clone()
    }

    fn jwks_fetches(&self) -> usize {
        self.lock().jwks_fetches
    }

    fn authorize(&self, location: &str, issuer: &str, redirect_uri: &str) -> (String, String) {
        let url = Url::parse(location).expect("authorize url");
        let expected = Url::parse(&format!("{issuer}/oauth2/authorize")).expect("issuer");
        assert_eq!(url.scheme(), expected.scheme());
        assert_eq!(url.host_str(), expected.host_str());
        assert_eq!(
            url.port_or_known_default(),
            expected.port_or_known_default()
        );
        assert_eq!(url.path(), "/oauth2/authorize");
        let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
        assert_eq!(query.get("client_id").map(String::as_str), Some(CLIENT_ID));
        assert_eq!(
            query.get("redirect_uri").map(String::as_str),
            Some(redirect_uri)
        );
        assert_eq!(query.get("response_type").map(String::as_str), Some("code"));
        assert_eq!(
            query.get("code_challenge_method").map(String::as_str),
            Some("S256")
        );
        assert_eq!(
            query.get("neoid_organization").map(String::as_str),
            Some(ORGANIZATION)
        );
        let scope = query.get("scope").map(String::as_str).unwrap_or_default();
        for permission in ALL_PERMISSIONS {
            assert!(scope.split(' ').any(|item| item == permission));
        }
        let state_value = query.get("state").expect("state").clone();
        let nonce = query.get("nonce").expect("nonce").clone();
        let challenge = query.get("code_challenge").expect("challenge").clone();
        assert_eq!(state_value.len(), 43);
        assert_eq!(nonce.len(), 43);
        assert_eq!(challenge.len(), 43);

        let mut mock = self.lock();
        let code = format!("code-{}", Uuid::now_v7());
        let identity = mock.identity.clone();
        mock.codes.insert(
            code.clone(),
            CodeData {
                redirect_uri: redirect_uri.to_owned(),
                challenge,
                nonce,
                identity,
            },
        );
        (code, state_value)
    }
}

async fn start_mock_op() -> (MockOp, String) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock op");
    let address = listener.local_addr().expect("mock op addr");
    let issuer = format!("http://{address}");
    let op = MockOp::new(issuer.clone());
    let app = Router::new()
        .route("/oauth2/token", post(mock_token))
        .route("/oauth2/userinfo", get(mock_userinfo))
        .route("/oauth2/revoke", post(mock_revoke))
        .route("/.well-known/jwks.json", get(mock_jwks))
        .with_state(op.clone());
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("mock op server");
    });
    (op, issuer)
}

fn basic_credentials(headers: &HeaderMap) -> Option<(String, String)> {
    let value = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Basic ")?;
    let decoded = STANDARD.decode(value).ok()?;
    let text = String::from_utf8(decoded).ok()?;
    let (client_id, secret) = text.split_once(':')?;
    Some((client_id.to_owned(), secret.to_owned()))
}

async fn mock_token(
    State(op): State<MockOp>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    if basic_credentials(&headers)
        .as_ref()
        .map(|(id, secret)| id == CLIENT_ID && secret == CLIENT_SECRET)
        != Some(true)
    {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": "invalid_client"})),
        )
            .into_response();
    }
    let grant = form.get("grant_type").cloned().unwrap_or_default();
    let mut state = op.lock();
    match grant.as_str() {
        "authorization_code" => {
            let code = form.get("code").cloned().unwrap_or_default();
            state
                .token_requests
                .push(("authorization_code".to_owned(), code.clone()));
            let Some(data) = state.codes.remove(&code) else {
                return oauth_error();
            };
            if data.redirect_uri != form.get("redirect_uri").cloned().unwrap_or_default() {
                return oauth_error();
            }
            let verifier = form.get("code_verifier").cloned().unwrap_or_default();
            let digest = Sha256::digest(verifier.as_bytes());
            if URL_SAFE_NO_PAD.encode(digest) != data.challenge || state.reject_exchange {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({
                        "error": "invalid_grant",
                        "error_description": "code verifier mismatch"
                    })),
                )
                    .into_response();
            }
            let tokens = state.issue_tokens(&data.identity, Some(data.nonce));
            (StatusCode::OK, Json(tokens)).into_response()
        }
        "refresh_token" => {
            let token = form.get("refresh_token").cloned().unwrap_or_default();
            state
                .token_requests
                .push(("refresh_token".to_owned(), token.clone()));
            if state.fail_refresh
                || state.used_refresh.contains(&token)
                || state.revoked_refresh.contains(&token)
            {
                return oauth_error();
            }
            let Some(data) = state.refresh_tokens.get(&token).cloned() else {
                return oauth_error();
            };
            state.used_refresh.insert(token);
            let tokens = state.issue_tokens(&data.identity, None);
            (StatusCode::OK, Json(tokens)).into_response()
        }
        _ => oauth_error(),
    }
}

fn oauth_error() -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({"error": "invalid_grant"})),
    )
        .into_response()
}

async fn mock_userinfo(State(op): State<MockOp>, headers: HeaderMap) -> Response {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or("")
        .to_owned();
    let state = op.lock();
    let Some(access) = state.access_tokens.get(&token) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if let Some(override_value) = &state.userinfo_override {
        return (StatusCode::OK, Json(override_value.clone())).into_response();
    }
    let identity = &access.identity;
    (
        StatusCode::OK,
        Json(json!({
            "sub": identity.subject,
            "name": identity.name,
            "email": identity.email,
            "org": identity.org,
            "org_id": identity.org_id,
            "permissions": identity.permissions
        })),
    )
        .into_response()
}

async fn mock_revoke(
    State(op): State<MockOp>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let token = form.get("token").cloned().unwrap_or_default();
    let mut state = op.lock();
    state.revoke_requests.push(token.clone());
    state.revoked_refresh.insert(token);
    StatusCode::OK.into_response()
}

async fn mock_jwks(State(op): State<MockOp>) -> Response {
    let mut state = op.lock();
    state.jwks_fetches += 1;
    let keys = keys();
    (
        StatusCode::OK,
        Json(json!({
            "keys": [{
                "kty": "RSA",
                "use": "sig",
                "alg": "RS256",
                "kid": state.active_kid,
                "n": keys.n,
                "e": keys.e
            }]
        })),
    )
        .into_response()
}

async fn pool() -> PgPool {
    let url = std::env::var("TEST_DATABASE_URL")
        .or_else(|_| std::env::var("NEOHUB_DATABASE_URL"))
        .expect("TEST_DATABASE_URL or NEOHUB_DATABASE_URL must point to migrated PostgreSQL");
    PgPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .expect("connect test database")
}

fn identity_state(
    pool: &PgPool,
    issuer: &str,
    public_issuer: &str,
    secure: bool,
    options: IdentityOptions,
) -> AppState {
    let config = IdentityConfig {
        public_issuer: public_issuer.to_owned(),
        neoid_issuer: issuer.to_owned(),
        client_id: CLIENT_ID.to_owned(),
        client_secret: Secret::new(CLIENT_SECRET),
        organization: ORGANIZATION.to_owned(),
        cookie_secure: secure,
        master_key: Secret::new("0123456789abcdef0123456789abcdef"),
    };
    let identity =
        IdentityService::with_options(pool.clone(), config, options).expect("identity service");
    AppState::with_identity(pool.clone(), identity)
}

fn default_options() -> IdentityOptions {
    IdentityOptions::default()
}

async fn send(app: &Router, request: Request<axum::body::Body>) -> Response {
    app.clone()
        .oneshot(request)
        .await
        .expect("response from app")
}

async fn body_bytes(response: Response) -> (StatusCode, HeaderMap, Vec<u8>) {
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (status, headers, bytes.to_vec())
}

async fn body_json(response: Response) -> (StatusCode, HeaderMap, Value) {
    let (status, headers, bytes) = body_bytes(response).await;
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, headers, value)
}

fn header_string(headers: &HeaderMap, name: header::HeaderName) -> String {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_owned()
}

struct LoginFlow {
    session_pair: String,
    csrf_token: String,
    cookie_header: String,
    set_cookies: Vec<String>,
    return_to: String,
}

fn collect_login(response: Response) -> LoginFlow {
    let status = response.status();
    let headers = response.headers().clone();
    assert_eq!(status, StatusCode::SEE_OTHER, "callback must redirect");
    let return_to = header_string(&headers, header::LOCATION);
    let set_cookies: Vec<String> = headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok().map(str::to_owned))
        .collect();
    let session_raw = set_cookies
        .iter()
        .find(|value| {
            value.starts_with("neohub_session=") || value.starts_with("__Host-neohub_session=")
        })
        .expect("session cookie");
    let csrf_raw = set_cookies
        .iter()
        .find(|value| value.starts_with("neohub_csrf=") || value.starts_with("__Host-neohub_csrf="))
        .expect("csrf cookie");
    let session_pair = session_raw
        .split(';')
        .next()
        .expect("session pair")
        .to_owned();
    let csrf_pair = csrf_raw.split(';').next().expect("csrf pair").to_owned();
    let csrf_token = csrf_pair.split_once('=').expect("csrf value").1.to_owned();
    let cookie_header = format!("{session_pair}; {csrf_pair}");
    LoginFlow {
        session_pair,
        csrf_token,
        cookie_header,
        set_cookies,
        return_to,
    }
}

async fn start_login(app: &Router, query: &str) -> String {
    let response = send(
        app,
        Request::get(format!("/v1/auth/login{query}"))
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    let status = response.status();
    let location = header_string(response.headers(), header::LOCATION);
    assert_eq!(
        status,
        StatusCode::SEE_OTHER,
        "login must redirect: {location}"
    );
    location
}

async fn perform_login(
    app: &Router,
    op: &MockOp,
    op_issuer: &str,
    public_issuer: &str,
) -> LoginFlow {
    let location = start_login(app, "?return_to=%2Fapps").await;
    let redirect_uri = format!("{public_issuer}/v1/auth/callback");
    let (code, state) = op.authorize(&location, op_issuer, &redirect_uri);
    let response = send(
        app,
        Request::get(format!("/v1/auth/callback?code={code}&state={state}"))
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    collect_login(response)
}

async fn login_to(
    app: &Router,
    op: &MockOp,
    location: &str,
    issuer: &str,
    public: &str,
) -> Response {
    let redirect_uri = format!("{public}/v1/auth/callback");
    let (code, state) = op.authorize(location, issuer, &redirect_uri);
    send(
        app,
        Request::get(format!("/v1/auth/callback?code={code}&state={state}"))
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await
}

fn session_request(cookie: &str, path: &str) -> Request<axum::body::Body> {
    Request::get(path)
        .header(header::COOKIE, cookie)
        .body(axum::body::Body::empty())
        .expect("request")
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn full_login_session_logout_flow() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        default_options(),
    ));

    let flow = {
        let location = start_login(&app, "?return_to=%2Fapps").await;
        let redirect_uri = format!("{PUBLIC_ISSUER}/v1/auth/callback");
        let (code, state) = op.authorize(&location, &issuer, &redirect_uri);
        let response = send(
            &app,
            Request::get(format!("/v1/auth/callback?code={code}&state={state}"))
                .body(axum::body::Body::empty())
                .expect("request"),
        )
        .await;
        collect_login(response)
    };
    assert_eq!(flow.return_to, "/apps");
    let session_raw = flow
        .set_cookies
        .iter()
        .find(|value| value.starts_with("neohub_session="))
        .expect("session set-cookie");
    assert!(session_raw.contains("HttpOnly"));
    assert!(session_raw.contains("SameSite=Lax"));
    assert!(session_raw.contains("Path=/"));
    let csrf_raw = flow
        .set_cookies
        .iter()
        .find(|value| value.starts_with("neohub_csrf="))
        .expect("csrf set-cookie");
    assert!(!csrf_raw.contains("HttpOnly"));
    let session_value = flow.session_pair.split_once('=').expect("session value").1;
    assert_eq!(session_value.len(), 43);
    assert!(!session_value.contains('.'));
    let access_token = op.last_access();
    let refresh_token = op.last_refresh();
    assert!(!session_raw.contains(&access_token));
    assert!(!csrf_raw.contains(&access_token));

    let subject = op.lock().identity.subject.clone();
    let (status, _, body) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["subject"], subject);
    assert_eq!(body["organization"]["slug"], ORGANIZATION);
    assert_eq!(body["organization"]["id"], "org-homelab");
    assert_eq!(body["aal"], 2);
    assert_eq!(body["csrf_token"], flow.csrf_token);
    let session_text = serde_json::to_string(&body).expect("json");
    assert!(!session_text.contains(&access_token));
    assert!(!session_text.contains(&refresh_token));
    assert!(!session_text.contains("eyJ"));

    // Mutation without Origin or CSRF header is rejected.
    let logout_without_origin = Request::post("/v1/auth/logout")
        .header(header::COOKIE, &flow.cookie_header)
        .body(axum::body::Body::empty())
        .expect("request");
    let (status, _, body) = body_json(send(&app, logout_without_origin).await).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["type"], "urn:neohub:csrf");

    let logout_without_token = Request::post("/v1/auth/logout")
        .header(header::COOKIE, &flow.cookie_header)
        .header(header::ORIGIN, PUBLIC_ISSUER)
        .body(axum::body::Body::empty())
        .expect("request");
    let (status, _, _) = body_json(send(&app, logout_without_token).await).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Session still valid after rejected CSRF attempts.
    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let logout = Request::post("/v1/auth/logout")
        .header(header::COOKIE, &flow.cookie_header)
        .header(header::ORIGIN, PUBLIC_ISSUER)
        .header("x-csrf-token", &flow.csrf_token)
        .body(axum::body::Body::empty())
        .expect("request");
    let (status, headers, _) = body_bytes(send(&app, logout).await).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let location = header_string(&headers, header::LOCATION);
    assert!(location.starts_with(&format!("{issuer}/oauth2/logout?")));
    let logout_url = Url::parse(&location).expect("logout url");
    let params: HashMap<String, String> = logout_url.query_pairs().into_owned().collect();
    assert!(
        params
            .get("id_token_hint")
            .is_some_and(|value| !value.is_empty())
    );
    assert_eq!(
        params.get("post_logout_redirect_uri").map(String::as_str),
        Some("http://localhost:8080/")
    );
    assert!(
        op.revoke_requests()
            .iter()
            .any(|token| token == &refresh_token)
    );
    let cleared: Vec<String> = headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok().map(str::to_owned))
        .collect();
    assert!(
        cleared
            .iter()
            .any(|value| value.starts_with("neohub_session=") && value.contains("Max-Age=0"))
    );
    assert!(
        cleared
            .iter()
            .any(|value| value.starts_with("neohub_csrf=") && value.contains("Max-Age=0"))
    );

    let (status, _, body) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:session-expired");
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn state_is_single_use_and_open_redirects_are_rejected() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        default_options(),
    ));

    let missing = send(
        &app,
        Request::get("/v1/auth/callback")
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    let (status, _, body) = body_json(missing).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["type"], "urn:neohub:invalid-state");

    let unknown = send(
        &app,
        Request::get("/v1/auth/callback?code=code-x&state=unknown")
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    assert_eq!(unknown.status(), StatusCode::BAD_REQUEST);

    let location = start_login(&app, "?return_to=https%3A%2F%2Fevil.example").await;
    let redirect_uri = format!("{PUBLIC_ISSUER}/v1/auth/callback");
    let (code, state) = op.authorize(&location, &issuer, &redirect_uri);
    let callback_uri = format!("/v1/auth/callback?code={code}&state={state}");
    let first = send(
        &app,
        Request::get(&callback_uri)
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    let flow = collect_login(first);
    assert_eq!(flow.return_to, "/");
    let replay = send(
        &app,
        Request::get(&callback_uri)
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    let (status, _, body) = body_json(replay).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["type"], "urn:neohub:invalid-state");

    let denied = send(
        &app,
        Request::get("/v1/auth/callback?error=access_denied")
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    let (status, headers, bytes) = body_bytes(denied).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(header_string(&headers, header::CONTENT_TYPE).starts_with("text/html"));
    let html = String::from_utf8(bytes).expect("html");
    assert!(html.contains("Acceso denegado"));
    assert!(html.contains("política"));
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn id_token_faults_are_rejected() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        default_options(),
    ));
    let faults = [
        IdTokenFault::WrongNonce,
        IdTokenFault::WrongAudience,
        IdTokenFault::WrongIssuer,
        IdTokenFault::BadSignature,
        IdTokenFault::Hs256,
        IdTokenFault::Expired,
        IdTokenFault::UnknownKid,
    ];
    for fault in faults {
        op.set_fault(Some(fault));
        let location = start_login(&app, "").await;
        let response = login_to(&app, &op, &location, &issuer, PUBLIC_ISSUER).await;
        let (status, headers, body) = body_json(response).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "fault {fault:?}");
        assert_eq!(
            body["type"], "urn:neohub:authentication-failed",
            "fault {fault:?}"
        );
        assert!(!headers.get_all(header::SET_COOKIE).iter().any(|value| {
            value
                .to_str()
                .is_ok_and(|cookie| cookie.contains("neohub_session="))
        }));
    }
    op.set_fault(None);
    let location = start_login(&app, "").await;
    let response = login_to(&app, &op, &location, &issuer, PUBLIC_ISSUER).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn token_exchange_failures_do_not_leak_details() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        default_options(),
    ));
    op.set_reject_exchange(true);
    let location = start_login(&app, "").await;
    let response = login_to(&app, &op, &location, &issuer, PUBLIC_ISSUER).await;
    let (status, _, body) = body_json(response).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:authentication-failed");
    let text = serde_json::to_string(&body).expect("json");
    assert!(!text.contains("invalid_grant"));
    assert!(!text.contains("verifier"));
    assert!(!text.contains("code_verifier"));
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn jwks_cache_refreshes_on_unknown_kid() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        default_options(),
    ));
    let location = start_login(&app, "").await;
    let response = login_to(&app, &op, &location, &issuer, PUBLIC_ISSUER).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let first_fetches = op.jwks_fetches();
    assert!(first_fetches >= 1);

    op.set_active_kid("kid-2");
    let location = start_login(&app, "").await;
    let response = login_to(&app, &op, &location, &issuer, PUBLIC_ISSUER).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert!(op.jwks_fetches() > first_fetches);

    let before = op.jwks_fetches();
    op.set_fault(Some(IdTokenFault::UnknownKid));
    let location = start_login(&app, "").await;
    let response = login_to(&app, &op, &location, &issuer, PUBLIC_ISSUER).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(op.jwks_fetches() > before);
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn revoked_session_fails_on_revalidation_and_identity_change_revokes() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let options = IdentityOptions {
        revalidate_after: Duration::ZERO,
        ..IdentityOptions::default()
    };
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        options,
    ));
    let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;
    let subject = op.lock().identity.subject.clone();

    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    op.revoke_last_access();
    let (status, _, body) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:session-expired");
    let revoked: bool = sqlx::query_scalar(
        "SELECT revoked_at IS NOT NULL FROM hub_sessions
          WHERE subject = $1 ORDER BY issued_at DESC LIMIT 1",
    )
    .bind(&subject)
    .fetch_one(&pool)
    .await
    .expect("session row");
    assert!(revoked);
    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Changing sub or org in UserInfo revokes the local session.
    op.set_identity("other-subject", ORGANIZATION, "org-homelab");
    let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;
    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut changed = json!({
        "sub": "different-subject",
        "org": ORGANIZATION,
        "org_id": "org-homelab",
        "permissions": ALL_PERMISSIONS
    });
    op.set_userinfo_override(Some(changed.clone()));
    let (status, _, body) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:session-expired");
    op.set_userinfo_override(None);
    op.set_identity("fresh-subject", ORGANIZATION, "org-homelab");
    let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;
    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    changed["sub"] = json!("fresh-subject");
    changed["org"] = json!("other-org");
    op.set_userinfo_override(Some(changed));
    let (status, _, body) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:session-expired");
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn refresh_tokens_rotate_and_failures_revoke_the_session() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let options = IdentityOptions {
        revalidate_after: Duration::ZERO,
        refresh_skew: Duration::from_secs(3600),
        ..IdentityOptions::default()
    };
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        options,
    ));
    let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;
    let subject = op.lock().identity.subject.clone();
    let initial_refresh = op.last_refresh();

    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let requests = op.refresh_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0], initial_refresh);
    let rotated_refresh = op.last_refresh();
    assert_ne!(rotated_refresh, initial_refresh);
    let stored: Vec<u8> = sqlx::query_scalar(
        "SELECT refresh_token_enc FROM hub_sessions
          WHERE subject = $1 ORDER BY issued_at DESC LIMIT 1",
    )
    .bind(&subject)
    .fetch_one(&pool)
    .await
    .expect("encrypted refresh");
    assert!(
        !stored
            .windows(rotated_refresh.len())
            .any(|window| window == rotated_refresh.as_bytes())
    );
    assert!(
        !stored
            .windows(initial_refresh.len())
            .any(|window| window == initial_refresh.as_bytes())
    );

    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let requests = op.refresh_requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1], rotated_refresh);

    op.set_fail_refresh(true);
    let (status, _, body) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:session-expired");
    let revoked: bool = sqlx::query_scalar(
        "SELECT revoked_at IS NOT NULL FROM hub_sessions
          WHERE subject = $1 ORDER BY issued_at DESC LIMIT 1",
    )
    .bind(&subject)
    .fetch_one(&pool)
    .await
    .expect("session row");
    assert!(revoked);
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn production_cookies_use_host_prefix_and_secure() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let public = "https://hub.example.test";
    let app = router(identity_state(
        &pool,
        &issuer,
        public,
        true,
        default_options(),
    ));
    let flow = perform_login(&app, &op, &issuer, public).await;
    let session_cookie = flow
        .set_cookies
        .iter()
        .find(|value| value.starts_with("__Host-neohub_session="))
        .expect("host session cookie");
    assert!(session_cookie.contains("Secure"));
    assert!(session_cookie.contains("HttpOnly"));
    assert!(!session_cookie.contains("Domain="));
    let csrf_cookie = flow
        .set_cookies
        .iter()
        .find(|value| value.starts_with("__Host-neohub_csrf="))
        .expect("host csrf cookie");
    assert!(csrf_cookie.contains("Secure"));
    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

async fn protected_handler(CurrentPrincipal(principal): CurrentPrincipal) -> Json<Value> {
    Json(json!({
        "subject": principal.subject,
        "organization_id": principal.organization_id,
        "permissions": principal.permissions
    }))
}

async fn scoped_handler(
    Path(organization): Path<String>,
    CurrentPrincipal(principal): CurrentPrincipal,
) -> Result<Json<Value>, ApiError> {
    principal
        .ensure_organization(&organization)
        .map_err(|_| ApiError::not_found())?;
    Ok(Json(json!({
        "organization_id": principal.organization_id,
        "requested": organization
    })))
}

fn viewer_permissions() -> Vec<&'static str> {
    vec![
        "neohub.app.read",
        "neohub.service.read",
        "neohub.health.read",
        "neohub.integration.read",
        "neohub.activity.read",
    ]
}

fn operator_permissions() -> Vec<&'static str> {
    let mut permissions = viewer_permissions();
    permissions.extend([
        "neohub.app.manage",
        "neohub.service.manage",
        "neohub.health.manage",
        "neohub.integration.manage",
    ]);
    permissions
}

fn admin_permissions() -> Vec<&'static str> {
    let mut permissions = operator_permissions();
    permissions.extend(["neohub.settings.manage", "neohub.admin"]);
    permissions
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn role_by_permission_matrix_and_csrf_guard() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let state = identity_state(&pool, &issuer, PUBLIC_ISSUER, false, default_options());
    let app = router(state.clone());
    let roles: [(&str, Vec<&'static str>, Vec<&'static str>); 3] = [
        (
            "viewer",
            viewer_permissions(),
            vec![
                "neohub.app.manage",
                "neohub.service.manage",
                "neohub.health.manage",
                "neohub.integration.manage",
                "neohub.settings.manage",
                "neohub.admin",
            ],
        ),
        (
            "operator",
            operator_permissions(),
            vec!["neohub.settings.manage", "neohub.admin"],
        ),
        ("admin", admin_permissions(), Vec::new()),
    ];
    for (role, granted, denied) in roles {
        op.set_permissions(&granted);
        let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;
        for permission in ALL_PERMISSIONS {
            let protected =
                Router::new().route("/protected", get(protected_handler).post(protected_handler));
            let guarded =
                with_permission(state.clone(), permission, protected).with_state(state.clone());
            let response = send(
                &guarded,
                Request::get("/protected")
                    .header(header::COOKIE, &flow.cookie_header)
                    .body(axum::body::Body::empty())
                    .expect("request"),
            )
            .await;
            let expected_allowed = !denied.contains(&permission);
            assert!(granted.contains(&permission) || !expected_allowed);
            if expected_allowed {
                assert_eq!(
                    response.status(),
                    StatusCode::OK,
                    "role {role} permission {permission}"
                );
            } else {
                let (status, _, body) = body_json(response).await;
                assert_eq!(
                    status,
                    StatusCode::FORBIDDEN,
                    "role {role} permission {permission}"
                );
                assert_eq!(body["type"], "urn:neohub:forbidden");
                assert_eq!(body["required_permission"], permission);
            }
        }
        // Unsafe mutation requires Origin and double-submit CSRF even when the
        // permission is granted.
        let protected =
            Router::new().route("/protected", get(protected_handler).post(protected_handler));
        let guarded =
            with_permission(state.clone(), "neohub.app.read", protected).with_state(state.clone());
        let no_csrf = Request::post("/protected")
            .header(header::COOKIE, &flow.cookie_header)
            .body(axum::body::Body::empty())
            .expect("request");
        let (status, _, body) = body_json(send(&guarded, no_csrf).await).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body["type"], "urn:neohub:csrf");
        let with_csrf = Request::post("/protected")
            .header(header::COOKIE, &flow.cookie_header)
            .header(header::ORIGIN, PUBLIC_ISSUER)
            .header("x-csrf-token", &flow.csrf_token)
            .body(axum::body::Body::empty())
            .expect("request");
        let (status, _, _) = body_json(send(&guarded, with_csrf).await).await;
        assert_eq!(status, StatusCode::OK);
    }
    let no_session = Request::get("/protected")
        .body(axum::body::Body::empty())
        .expect("request");
    let protected = Router::new().route("/protected", get(protected_handler));
    let guarded = with_permission(state.clone(), "neohub.app.read", protected).with_state(state);
    let (status, _, body) = body_json(send(&guarded, no_session).await).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:unauthenticated");
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn cross_organization_scope_and_missing_guard_fail_closed() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let state = identity_state(&pool, &issuer, PUBLIC_ISSUER, false, default_options());
    let app = router(state.clone());
    op.set_identity("subject-scope", ORGANIZATION, "org-a");
    let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;

    let scoped = Router::new().route("/scoped/{organization}", get(scoped_handler));
    let guarded =
        with_permission(state.clone(), "neohub.app.read", scoped).with_state(state.clone());
    let allowed = send(
        &guarded,
        session_request(&flow.cookie_header, "/scoped/org-a?organization_id=org-b"),
    )
    .await;
    let (status, _, body) = body_json(allowed).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["organization_id"], "org-a");
    assert_eq!(body["requested"], "org-a");

    let denied = send(
        &guarded,
        session_request(&flow.cookie_header, "/scoped/org-b"),
    )
    .await;
    let (status, _, body) = body_json(denied).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["type"], "urn:neohub:not-found");

    // A route without the permission guard does not receive a Principal and
    // fails closed instead of trusting the raw session cookie.
    let unprotected = Router::new()
        .route("/protected", get(protected_handler))
        .with_state(state);
    let response = send(
        &unprotected,
        session_request(&flow.cookie_header, "/protected"),
    )
    .await;
    let (status, _, body) = body_json(response).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:unauthenticated");
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| i64::try_from(duration.as_secs()).unwrap_or(0))
}
