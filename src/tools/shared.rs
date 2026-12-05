use crate::error::Result;
use crate::schema::*;
use crate::sonarr::format::items;
use serde_json::Value;

pub fn id_arg(description: &str) -> S {
    int().gt(0.0).describe(description)
}

pub fn id_arg_item() -> S {
    int().gt(0.0)
}

pub fn sort_direction() -> S {
    string_enum(&["default", "ascending", "descending"])
        .optional()
        .describe("Sort direction")
}

pub fn numbers(description: &str) -> S {
    array(number()).describe(description)
}

pub fn filter_rows(
    rows: &Value,
    expr: &str,
    keep: impl Fn(&Value) -> Result<bool>,
) -> Result<Value> {
    let mut out = Vec::new();
    for row in items(rows, expr, "filter")? {
        if keep(row)? {
            out.push(row.clone());
        }
    }
    Ok(Value::Array(out))
}
