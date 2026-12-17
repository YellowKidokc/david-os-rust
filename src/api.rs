//! api — the flexible call engine. Method, URL, headers, body, timeout in;
//! {status, body} out, receipted. ureq + rustls, no system OpenSSL.
use serde_json::Value;

pub struct CallResult {
    pub status: u16,
    pub body: Value,
}

pub fn call(method: &str, url: &str, headers: &str, body: &str, timeout_s: u64) -> Result<CallResult, String> {
    let mut req = match method.to_uppercase().as_str() {
        "GET" => ureq::get(url),
        "POST" => ureq::post(url),
        "PUT" => ureq::put(url),
        "PATCH" => ureq::patch(url),
        "DELETE" => ureq::delete(url),
        "HEAD" => ureq::head(url),
        other => return Err(format!("unsupported method {other}")),
    };
    req = req.timeout(std::time::Duration::from_secs(timeout_s.max(1)));
    if !headers.trim().is_empty() {
        let hv: Value = serde_json::from_str(headers).map_err(|e| format!("headers JSON: {e}"))?;
        if let Some(obj) = hv.as_object() {
            for (k, v) in obj {
                req = req.set(k, v.as_str().unwrap_or(""));
            }
        }
    }
    let resp = if body.trim().is_empty() {
        req.call()
    } else {
        req.send_string(body)
    };
    match resp {
        Ok(r) => {
            let status = r.status();
            let text = r.into_string().map_err(|e| e.to_string())?;
            let parsed = serde_json::from_str(&text).unwrap_or(Value::String(text));
            Ok(CallResult { status, body: parsed })
        }
        Err(ureq::Error::Status(status, r)) => {
            let text = r.into_string().unwrap_or_default();
            let parsed = serde_json::from_str(&text).unwrap_or(Value::String(text));
            Ok(CallResult { status, body: parsed })
        }
        Err(e) => Err(format!("{e}")),
    }
}
