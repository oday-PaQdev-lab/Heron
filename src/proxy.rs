use tokio::sync::mpsc::Sender;
use http_body_util::BodyExt;
use hudsucker::{
    certificate_authority::RcgenAuthority,
    decode_response,
    hyper::{HeaderMap, Method, Request, Response},
    rcgen::{
        BasicConstraints, CertificateParams, DistinguishedName, DnType, IsCa, Issuer, KeyPair,
        KeyUsagePurpose,
    },
    rustls::{crypto::aws_lc_rs::default_provider, server::ClientHello},
    Body, HttpContext, HttpHandler, Proxy, RequestOrResponse,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
struct LogHandler {
    tx: Sender<Value>,
    root_domain: String,
    log_path: String,
    counter: Arc<AtomicU64>,
    current_id: u64,
    ignore_response: bool,
    pending_request: Option<Value>,
}

impl LogHandler {
    fn is_target_match(&self, host: &str) -> bool {
        let host_clean = host.split(':').next().unwrap_or(host);

        host_clean == self.root_domain
            || host_clean.ends_with(&format!(".{}", self.root_domain))
    }

    fn is_sensitive_name(name: &str) -> bool {
        let name = name.to_lowercase().replace('-', "_");

        let sensitive = [
            "authorization",
            "proxy_authorization",
            "cookie",
            "set_cookie",
            "password",
            "passwd",
            "token",
            "access_token",
            "refresh_token",
            "secret",
            "client_secret",
            "api_key",
            "apikey",
            "access_key",
            "private_key",
        ];

        sensitive.iter().any(|item| {
            name == *item || name.contains(item)
        })
    }

    fn filter_headers(headers: &HeaderMap) -> HashMap<String, String> {
        let noisy = [
            "accept",
            "accept-encoding",
            "accept-language",
            "connection",
            "sec-ch-ua",
            "sec-ch-ua-mobile",
            "sec-ch-ua-platform",
            "sec-fetch-dest",
            "sec-fetch-mode",
            "sec-fetch-site",
            "sec-gpc",
            "user-agent",
            "alt-svc",
            "date",
            "vary",
            "via",
            "server",
            "content-length",
        ];

        let mut map = HashMap::new();

        for (name, value) in headers {
            let key = name.as_str().to_lowercase();

            if Self::is_sensitive_name(&key) {
                map.insert(key, "[REDACTED]".to_string());
                continue;
            }

            if !noisy.contains(&key.as_str()) {
                if let Ok(v) = value.to_str() {
                    map.insert(key, v.to_string());
                }
            }
        }

        map
    }

    fn redact_json(value: &mut Value) {
        match value {
            Value::Object(map) => {
                for (key, val) in map.iter_mut() {
                    if Self::is_sensitive_name(key) {
                        *val = Value::String("[REDACTED]".to_string());
                    } else {
                        Self::redact_json(val);
                    }
                }
            }

            Value::Array(items) => {
                for item in items {
                    Self::redact_json(item);
                }
            }

            _ => {}
        }
    }

    fn parse_body(bytes: &[u8]) -> Value {
        if bytes.is_empty() {
            return Value::Null;
        }

        let text = String::from_utf8_lossy(bytes);

        if let Ok(mut parsed_json) = serde_json::from_str::<Value>(&text) {
            Self::redact_json(&mut parsed_json);
            return parsed_json;
        }

        let truncated: String = text.chars().take(3000).collect();

        Value::String(truncated)
    }

    fn write_pretty_log(&self, entry: Value) {
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
        {
            if let Ok(pretty) = serde_json::to_string_pretty(&entry) {
                let _ = writeln!(file, "{}\n", pretty);
            }
        }
    }
}

impl HttpHandler for LogHandler {
    async fn should_intercept_tls(
        &mut self,
        _ctx: &HttpContext,
        client_hello: ClientHello<'_>,
    ) -> bool {
        if let Some(sni) = client_hello.server_name() {
            return self.is_target_match(sni);
        }

        false
    }

    async fn handle_request(
        &mut self,
        _ctx: &HttpContext,
        req: Request<Body>,
    ) -> RequestOrResponse {
        if req.method() == Method::CONNECT || req.method() == Method::OPTIONS {
            self.ignore_response = true;
            return req.into();
        }

        let host = req
            .uri()
            .host()
            .or_else(|| req.headers().get("host").and_then(|v| v.to_str().ok()))
            .unwrap_or("")
            .to_string();

        if !self.is_target_match(&host) {
            self.ignore_response = true;
            return req.into();
        }

        let path = req.uri().path().to_lowercase();

        let static_exts = [
            ".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp", ".ico", ".woff", ".woff2", ".ttf",
            ".css", ".js", ".mp4",
        ];

        if static_exts.iter().any(|ext| path.ends_with(ext)) {
            self.ignore_response = true;
            return req.into();
        }

        self.ignore_response = false;
        self.current_id = self.counter.fetch_add(1, Ordering::SeqCst);

        let (parts, body) = req.into_parts();

        let headers_map = Self::filter_headers(&parts.headers);

        let bytes = body
            .collect()
            .await
            .map(|c| c.to_bytes())
            .unwrap_or_default();

        let parsed_body = Self::parse_body(&bytes);

        self.pending_request = Some(json!({
            "method": parts.method.to_string(),
            "url": parts.uri.to_string(),
            "headers": headers_map,
            "body": parsed_body
        }));

        println!(
            "[+] Captured #{} -> {} {}",
            self.current_id, parts.method, parts.uri
        );

        Request::from_parts(parts, Body::from(bytes)).into()
    }

    async fn handle_response(
        &mut self,
        _ctx: &HttpContext,
        res: Response<Body>,
    ) -> Response<Body> {
        if self.ignore_response {
            return res;
        }

        let res = decode_response(res)
            .unwrap_or_else(|_| Response::new(Body::empty()));

        let (parts, body) = res.into_parts();

        let content_type = parts
            .headers
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();

        if content_type.starts_with("image/")
            || content_type.starts_with("font/")
            || content_type.starts_with("video/")
            || content_type.contains("javascript")
        {
            return Response::from_parts(parts, body);
        }

        let headers_map = Self::filter_headers(&parts.headers);

        let bytes = body
            .collect()
            .await
            .map(|c| c.to_bytes())
            .unwrap_or_default();

        let parsed_body = Self::parse_body(&bytes);

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let transaction = json!({
            "transaction_id": self.current_id,
            "timestamp": timestamp,
            "request": self.pending_request.take().unwrap_or(Value::Null),
            "response": {
                "status": parts.status.as_u16(),
                "headers": headers_map,
                "body": parsed_body
            }
        });

        self.write_pretty_log(transaction.clone());

        let _ = self.tx.try_send(transaction);

        Response::from_parts(parts, Body::from(bytes))
    }
}

fn extract_root_domain(input: &str) -> String {
    let without_scheme = input
        .trim_start_matches("https://")
        .trim_start_matches("http://");

    let host_only = without_scheme
        .split('/')
        .next()
        .unwrap_or(without_scheme)
        .split(':')
        .next()
        .unwrap_or(without_scheme);

    host_only.trim_end_matches('.').to_lowercase()
}

pub async fn http_p(target: &str, tx: Sender<Value>) {
    let root_domain = extract_root_domain(target);

    let mut params = CertificateParams::default();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.distinguished_name = DistinguishedName::new();
    params.distinguished_name.push(DnType::CommonName, "Rust Proxy CA");
    params.distinguished_name.push(DnType::OrganizationName, "My Proxy");
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];

    let key_path = "/home/the-plan/Downloads/ca_key.pem";
    let cert_path = "/home/the-plan/Downloads/ca_cert.crt";

    let key_pair = if Path::new(key_path).exists() {
        let pem = fs::read_to_string(key_path).expect("Failed to read key file");
        KeyPair::from_pem(&pem).expect("Failed to parse key pair")
    } else {
        let kp = KeyPair::generate().expect("Failed to generate key pair");

        fs::write(key_path, kp.serialize_pem())
            .expect("Failed to write key file");

        let cert = params.self_signed(&kp)
            .expect("Failed to self-sign cert");

        fs::write(cert_path, cert.pem())
            .expect("Failed to write cert file");

        kp
    };

    let issuer = Issuer::new(params, key_pair);

    let crypto_provider = default_provider();

    let ca = RcgenAuthority::new(
        issuer,
        1_000,
        crypto_provider.clone(),
    );

    let log_file_path = "traffic.json".to_string();

    let handler = LogHandler {
        tx,
        root_domain: root_domain.clone(),
        log_path: log_file_path.clone(),
        counter: Arc::new(AtomicU64::new(1)),
        current_id: 0,
        ignore_response: false,
        pending_request: None,
    };

    let proxy = Proxy::builder()
        .with_addr(SocketAddr::from(([127, 0, 0, 1], 8080)))
        .with_ca(ca)
        .with_rustls_connector(crypto_provider)
        .with_http_handler(handler)
        .build()
        .expect("Failed to build proxy");

    println!(
        "Proxy listening on 127.0.0.1:8080 | Target: *.{} | Clean Log: {}",
        root_domain, log_file_path
    );

    if let Err(e) = proxy.start().await {
        eprintln!("Proxy error: {}", e);
    }
}
