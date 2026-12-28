use gateway_plugin_sdk::{ErrorCode, PluginFault, call::management::*, client::*};
use serde_json::{Value, json};
use std::sync::Arc;
type Result<T> = std::result::Result<T, PluginFault>;

fn fault() -> PluginFault {
    PluginFault::new(ErrorCode::Fault, "Snapshot unavailable")
}
fn registration() -> ManagementRegistration {
    ManagementRegistration {
        routes: vec![ManagementRoute {
            method: "GET".into(),
            path: "snapshot".into(),
            request_content_types: vec![],
            response_content_types: vec!["application/json".into()],
        }],
        pages: vec![ManagementPage {
            id: "live-concurrency".into(),
            title: "实时并发".into(),
            description: None,
            entry: "web/index.html".into(),
            icon: None,
        }],
        resources: ["web/index.html", "web/app.js", "web/app.css"]
            .into_iter()
            .map(|path| ManagementResource {
                path: path.into(),
                public: false,
            })
            .collect(),
        callbacks: vec![],
    }
}
fn response(value: Value) -> Result<TypedReply<ManagementResponse>> {
    Ok(TypedReply::new(ManagementResponse {
        status: 200,
        headers: vec![],
        content_type: "application/json".into(),
    })
    .with_payload(serde_json::to_vec(&value).map_err(|_| fault())?))
}
use gateway_plugin_sdk::call::middleware::http::Version;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

async fn query(host: &HostClient, uri: String) -> Result<Value> {
    let mut reply = host
        .dispatch_http(HttpRequest {
            method: "GET".into(),
            uri,
            headers: vec![],
            body: HttpBody::empty(),
            version: Version::Http11,
            timeout_ms: Some(3000),
            settings: Value::Null,
        })
        .await?;
    if reply.status != 200 {
        reply.body.close().await?;
        return Err(fault());
    }
    let mut bytes = Vec::new();
    while let Some(frame) = reply.body.read().await? {
        if let HttpFrame::Data(chunk) = frame {
            if bytes.len() + chunk.len() > 8 * 1024 * 1024 {
                reply.body.close().await?;
                return Err(fault());
            }
            bytes.extend(chunk);
        }
    }
    let mut obj: Value = serde_json::from_slice(&bytes).map_err(|_| fault())?;
    if obj["code"] != 200 {
        return Err(fault());
    }
    Ok(obj["data"].take())
}

// Only an ordinal, a known provider category, and counters may cross the bridge.
fn summarize(a: &Value, ordinal: usize) -> Value {
    let kind = match a["provider"].as_str() {
        Some("openai") => "OpenAI",
        Some("antigravity") => "Antigravity",
        Some("gemini") => "Gemini",
        _ => "其他",
    };
    let cap = &a["capacity"];
    json!({"number":ordinal,"provider":kind,"enabled":a["enabled"]==true,"used":cap["usedSlots"].as_u64(),"limit":cap["totalSlots"].as_u64()})
}

async fn snapshot(h: &HostClient) -> Result<Value> {
    let mut accounts = std::collections::BTreeMap::new();
    for page in 1..=100 {
        let data = query(h, format!("/api/admin/accounts?page={page}&pageSize=100")).await?;
        for a in data["items"].as_array().ok_or_else(fault)? {
            let id = a["id"].as_str().ok_or_else(fault)?;
            accounts.insert(id.to_owned(), summarize(a, 0));
        }
        if page >= data["page"]["totalPages"].as_u64().ok_or_else(fault)? {
            break;
        }
        if page == 100 {
            return Err(fault());
        }
    }
    let mut rows = vec![];
    let mut remaining = 12;
    for (id, mut row) in accounts {
        row["number"] = json!(rows.len() + 1);
        if row["used"].as_u64().unwrap_or(0) > 0
            && remaining > 0
            && !id.is_empty()
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            remaining -= 1;
            if let Ok(page) = query(
                h,
                format!("/api/admin/accounts/concurrency?accountId={id}&page=1&pageSize=100"),
            )
            .await
                && page["accountId"] == id
                && let Some(entries) = page["entries"].as_array()
            {
                let mut durations: Vec<u64> = entries
                    .iter()
                    .filter_map(|e| e["occupiedMs"].as_u64())
                    .collect();
                durations.sort_unstable_by(|a, b| b.cmp(a));
                row["durations"] = json!(durations);
            }
        }
        rows.push(row);
    }
    Ok(json!({"rows":rows}))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let session = PluginSession::accept(
        tokio::io::stdin(),
        tokio::io::stdout(),
        SessionConfig::default(),
    )
    .await?;
    let cache = Arc::new(Mutex::new(None::<(Instant, Value)>));
    let plugin = PluginBuilder::from_json(include_bytes!("../../plugin.json"))?
        .management(registration(), move |call| {
            let cache = cache.clone();
            async move {
                let mut guard = cache.lock().await;
                if let Some((t, v)) = &*guard
                    && t.elapsed() < Duration::from_secs(2)
                {
                    return response(v.clone());
                }
                let v = tokio::time::timeout(Duration::from_secs(8), snapshot(&call.host))
                    .await
                    .map_err(|_| fault())??;
                *guard = Some((Instant::now(), v.clone()));
                response(v)
            }
        })?
        .build()?;
    session.run(plugin).await?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_allowed_fields_leave_the_plugin() {
        let a = json!({"id":"private","email":"private","name":"private","provider":"private","enabled":true,"capacity":{"usedSlots":0,"totalSlots":3}});
        assert_eq!(
            summarize(&a, 1),
            json!({"number":1,"used":0,"limit":3,"enabled":true,"provider":"其他"})
        );
    }
    #[test]
    fn unknown_usage_is_not_zero() {
        assert!(summarize(&json!({}), 1)["used"].is_null());
    }
}
#[test]
fn validates_public_manifest() {
    assert_eq!(gateway_plugin_sdk::PROTOCOL_VERSION, 9);
    PluginBuilder::from_json(include_bytes!("../../plugin.json")).unwrap();
}
