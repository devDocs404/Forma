//! Read-only client for Pandora, the electronics-parts inventory (Turso / libSQL).
//!
//! One HTTP round trip to the libSQL "Hrana over HTTP" pipeline endpoint reads
//! parts, supplier links, projects and BOM lines. Nothing is ever written.
//! Stock maths mirrors Pandora: `reserved` = required qty of BOM lines in
//! `planned` projects, `available` = quantity − reserved.

use crate::model::now_ms;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierLink {
    pub supplier: String,
    pub part_number: Option<String>,
    pub url: Option<String>,
    pub unit_price: Option<f64>,
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub value: Option<String>,
    pub package: Option<String>,
    pub location: Option<String>,
    pub specs: Option<String>,
    pub notes: Option<String>,
    pub quantity: i64,
    pub min_stock: i64,
    pub reserved: i64,
    pub available: i64,
    pub low_stock: bool,
    /// Cheapest rupee price across supplier links.
    pub unit_price_inr: Option<f64>,
    pub suppliers: Vec<SupplierLink>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BomLine {
    pub id: i64,
    pub part_id: Option<i64>,
    pub ref_des: Option<String>,
    pub raw_text: Option<String>,
    pub required_qty: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub status: String,
    pub notes: Option<String>,
    pub updated_at: i64,
    pub lines: Vec<BomLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub synced_at: i64,
    pub parts: Vec<Part>,
    pub projects: Vec<Project>,
}

/// `libsql://db-org.turso.io` → `https://db-org.turso.io/v2/pipeline`.
fn pipeline_url(url: &str) -> Result<String> {
    let url = url.trim().trim_end_matches('/');
    let base = if let Some(rest) = url.strip_prefix("libsql://") {
        format!("https://{rest}")
    } else if url.starts_with("https://") || url.starts_with("http://") {
        url.to_string()
    } else {
        return Err(Error::Network("database URL must start with libsql:// or https://".into()));
    };
    Ok(format!("{base}/v2/pipeline"))
}

const QUERIES: [&str; 4] = [
    "SELECT id, name, category, value, package, location, specs, notes, quantity, min_stock \
     FROM part WHERE archived = 0 ORDER BY category, name",
    "SELECT part_id, supplier_name, supplier_part_number, url, unit_price, currency FROM supplier_link",
    "SELECT id, name, status, notes, updated_at FROM project ORDER BY updated_at DESC",
    "SELECT id, project_id, part_id, ref_des, raw_text, required_qty FROM project_line ORDER BY id",
];

type Row = HashMap<String, Value>;

/// Hrana values: `{"type":"integer","value":"42"}`, `{"type":"float","value":1.5}`,
/// `{"type":"text","value":"x"}`, `{"type":"null"}`.
fn cell(v: &Value) -> Value {
    match v.get("type").and_then(Value::as_str) {
        Some("integer") => v
            .get("value")
            .and_then(|x| x.as_str().and_then(|s| s.parse::<i64>().ok()).or_else(|| x.as_i64()))
            .map_or(Value::Null, Value::from),
        Some("float") | Some("text") => v.get("value").cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn parse_results(body: &Value) -> Result<Vec<Vec<Row>>> {
    let results = body
        .get("results")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Network("unexpected response from database".into()))?;
    let mut out = Vec::new();
    for r in results.iter().take(QUERIES.len()) {
        if r.get("type").and_then(Value::as_str) == Some("error") {
            let msg = r.pointer("/error/message").and_then(Value::as_str).unwrap_or("query failed");
            return Err(Error::Network(msg.to_string()));
        }
        let result = r
            .pointer("/response/result")
            .ok_or_else(|| Error::Network("missing query result".into()))?;
        let cols: Vec<String> = result
            .get("cols")
            .and_then(Value::as_array)
            .map(|c| c.iter().map(|c| c.get("name").and_then(Value::as_str).unwrap_or("").to_string()).collect())
            .unwrap_or_default();
        let rows = result
            .get("rows")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(Value::as_array)
                    .map(|row| cols.iter().cloned().zip(row.iter().map(cell)).collect())
                    .collect()
            })
            .unwrap_or_default();
        out.push(rows);
    }
    if out.len() != QUERIES.len() {
        return Err(Error::Network("incomplete response from database".into()));
    }
    Ok(out)
}

fn s(r: &Row, k: &str) -> Option<String> {
    r.get(k).and_then(Value::as_str).map(str::to_string).filter(|s| !s.trim().is_empty())
}
fn i(r: &Row, k: &str) -> i64 {
    r.get(k).and_then(Value::as_i64).unwrap_or(0)
}
fn f(r: &Row, k: &str) -> Option<f64> {
    r.get(k).and_then(Value::as_f64)
}

fn is_rupee(currency: &Option<String>) -> bool {
    match currency.as_deref().map(|c| c.trim().to_ascii_uppercase()) {
        None => true,
        Some(c) => c.is_empty() || c == "INR" || c == "₹" || c == "RS" || c == "RS.",
    }
}

/// Builds the snapshot from the four query results (parts, suppliers, projects, lines).
fn build(mut sets: Vec<Vec<Row>>) -> Snapshot {
    let line_rows = sets.pop().unwrap_or_default();
    let project_rows = sets.pop().unwrap_or_default();
    let supplier_rows = sets.pop().unwrap_or_default();
    let part_rows = sets.pop().unwrap_or_default();

    let mut suppliers: HashMap<i64, Vec<SupplierLink>> = HashMap::new();
    for r in &supplier_rows {
        suppliers.entry(i(r, "part_id")).or_default().push(SupplierLink {
            supplier: s(r, "supplier_name").unwrap_or_default(),
            part_number: s(r, "supplier_part_number"),
            url: s(r, "url"),
            unit_price: f(r, "unit_price"),
            currency: s(r, "currency"),
        });
    }

    let mut projects: Vec<Project> = project_rows
        .iter()
        .map(|r| Project {
            id: i(r, "id"),
            name: s(r, "name").unwrap_or_default(),
            status: s(r, "status").unwrap_or_else(|| "planned".into()),
            notes: s(r, "notes"),
            updated_at: i(r, "updated_at"),
            lines: Vec::new(),
        })
        .collect();
    let index: HashMap<i64, usize> = projects.iter().enumerate().map(|(n, p)| (p.id, n)).collect();
    let mut reserved: HashMap<i64, i64> = HashMap::new();
    for r in &line_rows {
        let Some(&pi) = index.get(&i(r, "project_id")) else { continue };
        let line = BomLine {
            id: i(r, "id"),
            part_id: r.get("part_id").and_then(Value::as_i64),
            ref_des: s(r, "ref_des"),
            raw_text: s(r, "raw_text"),
            required_qty: i(r, "required_qty"),
        };
        if projects[pi].status == "planned" {
            if let Some(pid) = line.part_id {
                *reserved.entry(pid).or_default() += line.required_qty;
            }
        }
        projects[pi].lines.push(line);
    }

    let parts = part_rows
        .iter()
        .map(|r| {
            let id = i(r, "id");
            let quantity = i(r, "quantity");
            let min_stock = i(r, "min_stock");
            let res = reserved.get(&id).copied().unwrap_or(0);
            let links = suppliers.remove(&id).unwrap_or_default();
            let unit_price_inr = links
                .iter()
                .filter(|l| is_rupee(&l.currency))
                .filter_map(|l| l.unit_price)
                .filter(|p| *p > 0.0)
                .min_by(f64::total_cmp);
            Part {
                id,
                name: s(r, "name").unwrap_or_default(),
                category: s(r, "category").unwrap_or_else(|| "Other".into()),
                value: s(r, "value"),
                package: s(r, "package"),
                location: s(r, "location"),
                specs: s(r, "specs"),
                notes: s(r, "notes"),
                quantity,
                min_stock,
                reserved: res,
                available: quantity - res,
                low_stock: quantity < min_stock,
                unit_price_inr,
                suppliers: links,
            }
        })
        .collect();

    Snapshot { synced_at: now_ms(), parts, projects }
}

/// Reads the whole inventory in one request. Blocking; call it off the UI thread.
pub fn fetch_snapshot(url: &str, token: &str) -> Result<Snapshot> {
    let mut requests: Vec<Value> = QUERIES
        .iter()
        .map(|q| json!({ "type": "execute", "stmt": { "sql": q } }))
        .collect();
    requests.push(json!({ "type": "close" }));

    let mut resp = ureq::post(&pipeline_url(url)?)
        .header("Authorization", &format!("Bearer {}", token.trim()))
        .send_json(json!({ "requests": requests }))
        .map_err(|e| match e {
            ureq::Error::StatusCode(401) | ureq::Error::StatusCode(403) => {
                Error::Network("the database rejected the token".into())
            }
            ureq::Error::StatusCode(404) => Error::Network("database not found: check the URL".into()),
            other => Error::Network(other.to_string()),
        })?;
    let body: Value = resp.body_mut().read_json().map_err(|e| Error::Network(e.to_string()))?;
    Ok(build(parse_results(&body)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(n: i64) -> Value {
        json!({"type":"integer","value": n.to_string()})
    }
    fn text(s: &str) -> Value {
        json!({"type":"text","value": s})
    }
    fn null() -> Value {
        json!({"type":"null"})
    }
    fn result(cols: &[&str], rows: Vec<Vec<Value>>) -> Value {
        json!({"type":"ok","response":{"type":"execute","result":{
            "cols": cols.iter().map(|c| json!({"name": c})).collect::<Vec<_>>(),
            "rows": rows }}})
    }

    #[test]
    fn url_conversion() {
        assert_eq!(pipeline_url("libsql://a-b.turso.io/").unwrap(), "https://a-b.turso.io/v2/pipeline");
        assert!(pipeline_url("a-b.turso.io").is_err());
    }

    #[test]
    fn snapshot_reserves_planned_lines_and_picks_rupee_price() {
        let body = json!({"results": [
            result(&["id","name","category","value","package","location","specs","notes","quantity","min_stock"],
                vec![vec![int(1), text("Resistor 10k"), text("Resistor"), text("10k"), text("0603"), null(), null(), null(), int(100), int(20)],
                     vec![int(2), text("ESP32-C3"), text("Module"), null(), null(), null(), null(), null(), int(1), int(2)]]),
            result(&["part_id","supplier_name","supplier_part_number","url","unit_price","currency"],
                vec![vec![int(1), text("LCSC"), null(), null(), json!({"type":"float","value":0.5}), text("USD")],
                     vec![int(1), text("Robu"), null(), null(), json!({"type":"float","value":0.8}), text("INR")]]),
            result(&["id","name","status","notes","updated_at"],
                vec![vec![int(7), text("Sensor hub"), text("planned"), null(), int(5)],
                     vec![int(8), text("Old"), text("built"), null(), int(4)]]),
            result(&["id","project_id","part_id","ref_des","raw_text","required_qty"],
                vec![vec![int(1), int(7), int(1), text("R1,R2"), null(), int(30)],
                     vec![int(2), int(8), int(1), null(), null(), int(50)],
                     vec![int(3), int(7), null(), null(), text("JST-PH 4p"), int(2)]]),
            {"type":"ok","response":{"type":"close"}}
        ]});
        let snap = build(parse_results(&body).unwrap());
        let r = &snap.parts[0];
        assert_eq!((r.reserved, r.available), (30, 70));
        assert_eq!(r.unit_price_inr, Some(0.8));
        assert!(snap.parts[1].low_stock);
        assert_eq!(snap.projects[0].lines.len(), 2);
        assert_eq!(snap.projects[0].lines[1].part_id, None);
    }

    #[test]
    fn query_error_is_reported() {
        let body = json!({"results": [{"type":"error","error":{"message":"no such table: part"}}]});
        assert!(parse_results(&body).unwrap_err().to_string().contains("no such table"));
    }
}
