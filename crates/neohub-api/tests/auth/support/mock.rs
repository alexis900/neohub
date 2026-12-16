//! Mock NeoID provider and shared test state.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

use axum::extract::{Form, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use neohub_identity::ALL_PERMISSIONS;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use tokio::net::TcpListener;
use url::Url;
use uuid::Uuid;

pub(crate) const CLIENT_ID: &str = "neohub";
pub(crate) const CLIENT_SECRET: &str = "client-secret";
pub(crate) const PUBLIC_ISSUER: &str = "http://localhost:8080";
pub(crate) const ORGANIZATION: &str = "homelab";
pub(crate) const ORG_ID: &str = "0190f2f4-0000-7000-8000-000000000002";
pub(crate) const ORG_A: &str = "0190f2f4-0000-7000-8000-000000000003";
pub(crate) const ORG_B: &str = "0190f2f4-0000-7000-8000-000000000004";

pub(crate) struct MockKeys {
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
pub(crate) enum IdTokenFault {
    WrongNonce,
    WrongAudience,
    WrongIssuer,
    BadSignature,
    Hs256,
    Expired,
    UnknownKid,
}

#[derive(Debug, Clone)]
pub(crate) struct IdentityData {
    pub(crate) subject: String,
    pub(crate) org: String,
    pub(crate) org_id: String,
    pub(crate) name: Option<String>,
    pub(crate) email: Option<String>,
    pub(crate) permissions: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct CodeData {
    redirect_uri: String,
    challenge: String,
    nonce: String,
    identity: IdentityData,
}

#[derive(Debug, Clone)]
pub(crate) struct AccessData {
    identity: IdentityData,
}

#[derive(Debug, Clone)]
pub(crate) struct RefreshData {
    identity: IdentityData,
}

#[derive(Debug)]
pub(crate) struct OpState {
    issuer: String,
    active_kid: String,
    fault: Option<IdTokenFault>,
    reject_exchange: bool,
    fail_refresh: bool,
    userinfo_override: Option<Value>,
    pub(crate) identity: IdentityData,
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
                org_id: ORG_ID.to_owned(),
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
pub(crate) struct MockOp {
    state: Arc<Mutex<OpState>>,
}

impl MockOp {
    fn new(issuer: String) -> Self {
        Self {
            state: Arc::new(Mutex::new(OpState::new(issuer))),
        }
    }

    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, OpState> {
        self.state.lock().expect("mock op lock")
    }

    pub(crate) fn set_permissions(&self, permissions: &[&str]) {
        self.lock().identity.permissions = permissions
            .iter()
            .map(|value| (*value).to_owned())
            .collect();
    }

    pub(crate) fn set_identity(&self, subject: &str, org: &str, org_id: &str) {
        let mut state = self.lock();
        state.identity.subject = subject.to_owned();
        state.identity.org = org.to_owned();
        state.identity.org_id = org_id.to_owned();
    }

    pub(crate) fn set_fault(&self, fault: Option<IdTokenFault>) {
        self.lock().fault = fault;
    }

    pub(crate) fn set_reject_exchange(&self, reject: bool) {
        self.lock().reject_exchange = reject;
    }

    pub(crate) fn set_fail_refresh(&self, fail: bool) {
        self.lock().fail_refresh = fail;
    }

    pub(crate) fn set_active_kid(&self, kid: &str) {
        self.lock().active_kid = kid.to_owned();
    }

    pub(crate) fn set_userinfo_override(&self, value: Option<Value>) {
        self.lock().userinfo_override = value;
    }

    pub(crate) fn revoke_last_access(&self) {
        let mut state = self.lock();
        if let Some(access) = state.last_access.take() {
            state.access_tokens.remove(&access);
        }
    }

    pub(crate) fn last_access(&self) -> String {
        self.lock().last_access.clone().expect("last access token")
    }

    pub(crate) fn last_refresh(&self) -> String {
        self.lock()
            .last_refresh
            .clone()
            .expect("last refresh token")
    }

    pub(crate) fn refresh_requests(&self) -> Vec<String> {
        self.lock()
            .token_requests
            .iter()
            .filter(|(grant, _)| grant == "refresh_token")
            .map(|(_, token)| token.clone())
            .collect()
    }

    pub(crate) fn revoke_requests(&self) -> Vec<String> {
        self.lock().revoke_requests.clone()
    }

    pub(crate) fn jwks_fetches(&self) -> usize {
        self.lock().jwks_fetches
    }

    pub(crate) fn authorize(
        &self,
        location: &str,
        issuer: &str,
        redirect_uri: &str,
    ) -> (String, String) {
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

pub(crate) async fn start_mock_op() -> (MockOp, String) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock op");
    let address = listener.local_addr().expect("mock op addr");
    let issuer = format!("http://{address}");
    let op = MockOp::new(issuer.clone());
    let app = Router::new()
        .route("/.well-known/openid-configuration", get(mock_discovery))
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

async fn mock_discovery(State(op): State<MockOp>) -> Response {
    let state = op.lock();
    let issuer = state.issuer.clone();
    (
        StatusCode::OK,
        Json(json!({
            "issuer": issuer,
            "authorization_endpoint": format!("{issuer}/oauth2/authorize"),
            "token_endpoint": format!("{issuer}/oauth2/token"),
            "userinfo_endpoint": format!("{issuer}/oauth2/userinfo"),
            "jwks_uri": format!("{issuer}/.well-known/jwks.json"),
            "revocation_endpoint": format!("{issuer}/oauth2/revoke"),
            "end_session_endpoint": format!("{issuer}/oauth2/logout"),
            "code_challenge_methods_supported": ["S256"],
            "id_token_signing_alg_values_supported": ["RS256"],
            "token_endpoint_auth_methods_supported": [
                "client_secret_basic", "client_secret_post", "none"
            ]
        })),
    )
        .into_response()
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

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| i64::try_from(duration.as_secs()).unwrap_or(0))
}
