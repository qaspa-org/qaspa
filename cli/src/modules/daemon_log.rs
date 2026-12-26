/// Extract the time, level, and message from a daemon log line with the expected prefix.
pub(super) fn fields(line: &str) -> Option<(&str, &str, &str)> {
    if line.get(30..31) != Some("[") {
        return None;
    }

    Some((line.get(11..23)?, line.get(31..36)?, line.get(38..)?))
}

#[cfg(test)]
mod tests {
    use super::fields;

    #[test]
    fn reads_daemon_fields_with_a_unicode_message() {
        let line = "2026-12-26 07:55:00.123+00:00 [WARN ] Résumé";
        assert_eq!(fields(line), Some(("07:55:00.123", "WARN ", "Résumé")));
    }

    #[test]
    fn falls_back_when_log_fields_cannot_be_read() {
        let continuation = "界".repeat(15);
        for line in ["plain output", continuation.as_str(), "2026-12-26 07:55:00.123+00:00 [WARN ]é"] {
            assert_eq!(fields(line), None);
        }
    }
}
