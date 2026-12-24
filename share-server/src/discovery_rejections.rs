//! Bounded wire-safe rejection payloads and error classification.
use super::*;

pub(super) fn send_rejection(
    origin: &Writer,
    context: RejectionContext<'_>,
    classification: DiscoveryRejectionClass,
    retryable: bool,
    message: &str,
) {
    send(
        origin,
        &Out::DiscoveryRejected {
            operation: context.operation,
            offer_id: context
                .offer_id
                .and_then(|value| safe_correlation_id(value, MAX_OFFER_ID_BYTES)),
            discovery_id: context
                .discovery_id
                .and_then(|value| safe_correlation_id(value, MAX_OFFER_ID_BYTES)),
            exchange_id: context
                .exchange_id
                .and_then(|value| safe_correlation_id(value, MAX_EXCHANGE_ID_BYTES)),
            classification,
            retryable,
            msg: bounded_safe_message(message),
        },
    );
}

fn safe_correlation_id(value: &str, max_bytes: usize) -> Option<String> {
    valid_text(value, max_bytes, false).then(|| value.to_string())
}

fn bounded_safe_message(message: &str) -> String {
    let mut result = String::with_capacity(message.len().min(MAX_REJECTION_MESSAGE_BYTES));
    for character in message.chars().filter(|character| !character.is_control()) {
        if result.len().saturating_add(character.len_utf8()) > MAX_REJECTION_MESSAGE_BYTES {
            break;
        }
        result.push(character);
    }
    if result.is_empty() {
        "discovery operation rejected".to_string()
    } else {
        result
    }
}

pub(super) fn classify_publish_rejection(message: &str) -> (DiscoveryRejectionClass, bool) {
    match message {
        "offer id is already bound to different public metadata" => {
            (DiscoveryRejectionClass::Conflict, false)
        }
        "server discovery offer limit reached" | "client discovery offer limit reached" => {
            (DiscoveryRejectionClass::Capacity, true)
        }
        "server discovery id space exhausted" => (DiscoveryRejectionClass::Capacity, false),
        _ => (DiscoveryRejectionClass::Internal, true),
    }
}

pub(super) fn classify_start_rejection(message: &str) -> (DiscoveryRejectionClass, bool) {
    match message {
        "pairing exchange id is already active" => (DiscoveryRejectionClass::Conflict, false),
        "server pairing exchange limit reached"
        | "client pairing exchange limit reached"
        | "discovery offer pairing limit reached"
        | "connector already pairing with this offer" => (DiscoveryRejectionClass::Capacity, true),
        "discovery offer pairing attempt rate exceeded" => {
            (DiscoveryRejectionClass::RateLimited, true)
        }
        "cannot pair with own discovery offer" => (DiscoveryRejectionClass::Forbidden, false),
        "discovery offer is unavailable"
        | "pairing connector is offline"
        | "discovery publisher is offline"
        | "discovery publisher capability is unavailable"
        | "discovery offer disappeared before rate limiting" => {
            (DiscoveryRejectionClass::Unavailable, true)
        }
        _ => (DiscoveryRejectionClass::Internal, true),
    }
}

pub(super) fn classify_packet_rejection(message: &str) -> (DiscoveryRejectionClass, bool) {
    match message {
        "pairing exchange is unavailable"
        | "pairing peer is offline"
        | "pairing exchange disappeared during transition" => {
            (DiscoveryRejectionClass::Unavailable, true)
        }
        "pairing exchange does not belong to this client" => {
            (DiscoveryRejectionClass::Forbidden, false)
        }
        "pairing packet role or stage is invalid" => (DiscoveryRejectionClass::Protocol, false),
        "pairing packet count overflow"
        | "pairing payload size overflow"
        | "pairing exchange limits exceeded" => (DiscoveryRejectionClass::Capacity, false),
        _ => (DiscoveryRejectionClass::Internal, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_rejections_preserve_limits_and_retry_classes() {
        let cut = bounded_safe_message(&format!("{}\n🌍", "a".repeat(255)));
        assert_eq!(cut.len(), 255);
        assert_eq!(bounded_safe_message("\r\n"), "discovery operation rejected");
        assert_eq!(safe_correlation_id("abc", 3).as_deref(), Some("abc"));
        assert!(safe_correlation_id("abcd", 3).is_none());
        assert_eq!(
            classify_publish_rejection("client discovery offer limit reached"),
            (DiscoveryRejectionClass::Capacity, true),
        );
        assert_eq!(
            classify_start_rejection("cannot pair with own discovery offer"),
            (DiscoveryRejectionClass::Forbidden, false),
        );
        assert_eq!(
            classify_packet_rejection("pairing packet role or stage is invalid"),
            (DiscoveryRejectionClass::Protocol, false),
        );
    }
}
