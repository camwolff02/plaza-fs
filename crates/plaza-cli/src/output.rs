// SPDX-License-Identifier: AGPL-3.0-only
//! Printing Control API answers as JSON or as plain text lines.

use std::io::Write;

use serde_json::Value;

/// Renders `value` as text: one `key: value` line per field of an object, and one line of
/// `key=value` pairs per element of an array.
pub fn render(value: &Value) -> String {
    match value {
        Value::Array(items) if items.is_empty() => "(none)\n".to_owned(),
        Value::Array(items) => items.iter().map(|i| format!("{}\n", line(i))).collect(),
        Value::Object(map) => map
            .iter()
            .map(|(k, v)| format!("{k}: {}\n", scalar(v)))
            .collect(),
        Value::Null => String::new(),
        other @ (Value::Bool(_) | Value::Number(_) | Value::String(_)) => {
            format!("{}\n", scalar(other))
        }
    }
}

/// Writes `value` to stdout, as pretty JSON when `json` is set.
///
/// Fails when stdout is closed.
pub fn print(value: &Value, json: bool) -> std::io::Result<()> {
    let text = if json {
        format!(
            "{}\n",
            serde_json::to_string_pretty(value).unwrap_or_default()
        )
    } else {
        render(value)
    };
    std::io::stdout().lock().write_all(text.as_bytes())
}

fn line(v: &Value) -> String {
    match v {
        Value::Object(map) => map
            .iter()
            .filter(|(_, v)| !v.is_null() && !v.is_array() && !v.is_object())
            .map(|(k, v)| format!("{k}={}", scalar(v)))
            .collect::<Vec<_>>()
            .join(" "),
        other @ (Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::Array(_)) => scalar(other),
    }
}

fn scalar(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "-".to_owned(),
        Value::Array(a) => a.iter().map(scalar).collect::<Vec<_>>().join(","),
        Value::Object(_) => v.to_string(),
        Value::Bool(_) | Value::Number(_) => v.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn objects_and_arrays_render_as_lines() {
        assert_eq!(render(&json!({"a": "x", "b": 2})), "a: x\nb: 2\n");
        assert_eq!(
            render(&json!([{"id": "f", "n": null, "list": [1]}])),
            "id=f\n"
        );
        assert_eq!(render(&json!([])), "(none)\n");
        assert_eq!(render(&json!({"tags": ["a", "b"]})), "tags: a,b\n");
    }
}
