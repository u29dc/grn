use serde_json::{Map, Value};

#[must_use]
pub fn camelize_value(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(camelize_value).collect()),
        Value::Object(map) => Value::Object(camelize_map(map)),
        other => other,
    }
}

fn camelize_map(map: Map<String, Value>) -> Map<String, Value> {
    map.into_iter()
        .map(|(key, value)| (snake_to_camel(&key), camelize_value(value)))
        .collect()
}

fn snake_to_camel(key: &str) -> String {
    let mut output = String::with_capacity(key.len());
    let mut uppercase_next = false;

    for character in key.chars() {
        if character == '_' {
            uppercase_next = true;
        } else if uppercase_next {
            output.push(character.to_ascii_uppercase());
            uppercase_next = false;
        } else {
            output.push(character);
        }
    }

    output
}
