/// Panics with an `IllegalArgumentException`-style message if `value` is `None`.
///
/// Mirrors the Java `Assertions.notNull(parameter, parameterName)` semantics:
/// throws `IllegalArgumentException` when `parameter == null`.
pub(crate) fn not_null<T>(value: Option<T>, parameter_name: &str) -> T {
    match value {
        Some(v) => v,
        None => panic!("Parameter '{}' must not be null!", parameter_name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_null_returns_value_when_some() {
        let result = not_null(Some(42), "x");
        assert_eq!(result, 42);
    }

    #[test]
    fn not_null_returns_string_when_some() {
        let result = not_null(Some("hello"), "param");
        assert_eq!(result, "hello");
    }

    #[test]
    #[should_panic(expected = "Parameter 'myParam' must not be null!")]
    fn not_null_panics_when_none() {
        not_null::<i32>(None, "myParam");
    }

    #[test]
    #[should_panic(expected = "Parameter 'foo' must not be null!")]
    fn not_null_panic_message_contains_parameter_name() {
        not_null::<String>(None, "foo");
    }
}
