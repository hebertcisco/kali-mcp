use serde_json::Value;

pub fn validate_schema(schema: &Value, value: &Value) -> Result<(), String> {
    if schema.get("type").and_then(Value::as_str) != Some("object") {
        return Ok(());
    }

    let object = value.as_object().ok_or("arguments must be an object")?;
    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for key in required {
            let key = key.as_str().unwrap_or_default();
            if !object.contains_key(key) {
                return Err(format!("missing required argument: {key}"));
            }
        }
    }

    let properties = schema
        .get("properties")
        .and_then(Value::as_object)
        .ok_or("invalid tool schema")?;
    for (key, value) in object {
        let property = properties.get(key);
        if property.is_none() && schema.get("additionalProperties") == Some(&Value::Bool(false)) {
            return Err(format!("unknown argument: {key}"));
        }
        if let Some(property) = property {
            validate_value(key, property, value)?;
        }
    }
    Ok(())
}

fn validate_value(name: &str, schema: &Value, value: &Value) -> Result<(), String> {
    let expected = schema
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let matches_type = match expected {
        "string" => value.is_string(),
        "integer" => value.as_i64().is_some(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        _ => true,
    };
    if !matches_type {
        return Err(format!("{name} must be {expected}"));
    }

    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        if !values.contains(value) {
            return Err(format!("{name} has an unsupported value"));
        }
    }
    if let Some(number) = value.as_u64() {
        if let Some(minimum) = schema.get("minimum").and_then(Value::as_u64) {
            if number < minimum {
                return Err(format!("{name} must be at least {minimum}"));
            }
        }
        if let Some(maximum) = schema.get("maximum").and_then(Value::as_u64) {
            if number > maximum {
                return Err(format!("{name} must be at most {maximum}"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn checks_required_types_bounds_and_unknown_arguments() {
        let schema = json!({"type":"object","required":["target"],"properties":{"target":{"type":"string"},"count":{"type":"integer","minimum":1}},"additionalProperties":false});
        assert!(validate_schema(&schema, &json!({"target":"host","count":2})).is_ok());
        assert!(validate_schema(&schema, &json!({})).is_err());
        assert!(validate_schema(&schema, &json!({"target":5})).is_err());
        assert!(validate_schema(&schema, &json!({"target":"x","count":0})).is_err());
        assert!(validate_schema(&schema, &json!({"target":"x","extra":true})).is_err());
    }
}
