#![deny(unsafe_code)]

// Only the isolated C-ABI adapter may use unsafe calls. The rest of the host
// remains subject to the crate-level deny(unsafe_code) policy.
#[allow(unsafe_code)]
pub mod moonshine;

use brightdesk_voice_audio::cpal_adapter::{CpalDeviceError, CpalDeviceSnapshot};
use brightdesk_voice_audio::device::{
    AudioDeviceCatalog, DeviceDiscoveryError, DeviceSelectionError,
};
use brightdesk_voice_core::LanguageTag;
use serde_json::{json, Value};
use std::io::{self, BufRead, BufReader, Read, Write};

const MAX_LINE_BYTES: usize = 64 * 1024;
const MAX_REQUEST_ID_BYTES: usize = 128;
const MAX_SESSION_ID_BYTES: usize = 128;
const MAX_DEVICE_ID_BYTES: usize = 256;
const MAX_DEVICE_LABEL_CHARS: usize = 160;

fn exact_keys(value: &Value, expected: &[&str]) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    object.len() == expected.len() && expected.iter().all(|key| object.contains_key(*key))
}

fn valid_opaque_id(value: &str, max_bytes: usize) -> bool {
    !value.is_empty() && value.len() <= max_bytes && !value.chars().any(char::is_control)
}

fn response_ok(request_id: &str, payload: Value) -> Value {
    json!({
        "protocol": 1,
        "type": "response",
        "requestId": request_id,
        "ok": true,
        "payload": payload
    })
}

fn response_error(request_id: &str, code: &'static str) -> Value {
    json!({
        "protocol": 1,
        "type": "response",
        "requestId": request_id,
        "ok": false,
        "errorCode": code
    })
}

fn fatal(code: &'static str) -> Value {
    json!({ "protocol": 1, "type": "fatal", "code": code })
}

fn write_line<W: Write>(writer: &mut W, value: &Value) -> io::Result<()> {
    serde_json::to_writer(&mut *writer, value)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    writer.write_all(b"\n")?;
    writer.flush()
}

fn map_device_error(error: CpalDeviceError) -> &'static str {
    match error {
        CpalDeviceError::Discovery(DeviceDiscoveryError::PermissionDenied) => "permission-denied",
        CpalDeviceError::Discovery(DeviceDiscoveryError::DeviceNotAvailable)
        | CpalDeviceError::Selection(DeviceSelectionError::DeviceNotFound) => "device-disappeared",
        CpalDeviceError::Discovery(DeviceDiscoveryError::HostUnavailable)
        | CpalDeviceError::Selection(DeviceSelectionError::DefaultInputUnavailable) => {
            "no-input-device"
        }
        CpalDeviceError::Discovery(DeviceDiscoveryError::DeviceBusy) => "device-busy",
        CpalDeviceError::Discovery(DeviceDiscoveryError::UnsupportedConfiguration)
        | CpalDeviceError::InputConfiguration(_)
        | CpalDeviceError::Selection(DeviceSelectionError::DeviceDoesNotSupportInput) => {
            "unsupported-device-format"
        }
        CpalDeviceError::DeviceHandleUnavailable | CpalDeviceError::DefaultDeviceChanged => {
            "device-disappeared"
        }
        _ => "capture-failed",
    }
}

fn bounded_label(name: &str) -> String {
    name.chars()
        .filter(|character| !character.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_DEVICE_LABEL_CHARS)
        .collect()
}

fn input_devices_payload(catalogue: &AudioDeviceCatalog) -> Value {
    let default_id = catalogue
        .default_input_device()
        .map(|device| device.id().as_str());

    let devices = catalogue
        .input_devices()
        .filter_map(|device| {
            let device_id = device.id().as_str();
            let label = bounded_label(device.name());
            if !valid_opaque_id(device_id, MAX_DEVICE_ID_BYTES) || label.is_empty() {
                return None;
            }
            Some(json!({
                "deviceId": device_id,
                "label": label,
                "isSystemDefault": default_id == Some(device_id)
            }))
        })
        .collect::<Vec<_>>();

    json!({ "devices": devices })
}

fn list_input_devices() -> Result<Value, &'static str> {
    let snapshot = CpalDeviceSnapshot::enumerate_default_host().map_err(map_device_error)?;
    Ok(input_devices_payload(snapshot.catalogue()))
}

fn validate_start_payload(payload: &Value) -> Result<(), &'static str> {
    if !exact_keys(payload, &["sessionId", "languageTag", "device"]) {
        return Err("capture-failed");
    }
    let session_id = payload
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or("invalid-session")?;
    if !valid_opaque_id(session_id, MAX_SESSION_ID_BYTES) {
        return Err("invalid-session");
    }

    let language = payload
        .get("languageTag")
        .and_then(Value::as_str)
        .ok_or("unsupported-language")?;
    LanguageTag::parse(language).map_err(|_| "unsupported-language")?;

    let device = payload.get("device").ok_or("capture-failed")?;
    let Some(kind) = device.get("kind").and_then(Value::as_str) else {
        return Err("capture-failed");
    };
    match kind {
        "system-default" if exact_keys(device, &["kind"]) => Ok(()),
        "explicit" if exact_keys(device, &["kind", "deviceId"]) => {
            let id = device
                .get("deviceId")
                .and_then(Value::as_str)
                .ok_or("device-disappeared")?;
            if valid_opaque_id(id, MAX_DEVICE_ID_BYTES) {
                Ok(())
            } else {
                Err("device-disappeared")
            }
        }
        _ => Err("capture-failed"),
    }
}

fn validate_session_payload(payload: &Value) -> Result<(), &'static str> {
    if !exact_keys(payload, &["sessionId"]) {
        return Err("invalid-session");
    }
    let session_id = payload
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or("invalid-session")?;
    if valid_opaque_id(session_id, MAX_SESSION_ID_BYTES) {
        Ok(())
    } else {
        Err("invalid-session")
    }
}

fn handle_request(method: &str, payload: &Value) -> Result<Value, &'static str> {
    match method {
        "listInputDevices" => {
            if !exact_keys(payload, &[]) {
                return Err("capture-failed");
            }
            list_input_devices()
        }
        "start" => {
            validate_start_payload(payload)?;
            // Deliberately refuse capture until a reviewed, offline recognizer
            // and its exact model artifacts are admitted into this executable.
            // Never open a microphone stream when no transcription provider is
            // available: this avoids silent audio capture with no useful result.
            Err("model-unavailable")
        }
        "stop" | "cancel" => {
            validate_session_payload(payload)?;
            // V1 start never accepts a session in this build, so there is no
            // active native session to stop or cancel.
            Err("invalid-session")
        }
        _ => Err("capture-failed"),
    }
}

fn handle_message(value: Value) -> Result<Value, &'static str> {
    if !exact_keys(
        &value,
        &["protocol", "type", "requestId", "method", "payload"],
    ) || value.get("protocol").and_then(Value::as_u64) != Some(1)
        || value.get("type").and_then(Value::as_str) != Some("request")
    {
        return Err("capture-failed");
    }

    let request_id = value
        .get("requestId")
        .and_then(Value::as_str)
        .ok_or("capture-failed")?;
    if !valid_opaque_id(request_id, MAX_REQUEST_ID_BYTES) {
        return Err("capture-failed");
    }
    let method = value
        .get("method")
        .and_then(Value::as_str)
        .ok_or("capture-failed")?;
    let payload = value.get("payload").ok_or("capture-failed")?;

    Ok(match handle_request(method, payload) {
        Ok(payload) => response_ok(request_id, payload),
        Err(code) => response_error(request_id, code),
    })
}

fn read_bounded_line<R: BufRead>(reader: &mut R) -> io::Result<Option<Vec<u8>>> {
    let mut line = Vec::with_capacity(1024);
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if line.is_empty() {
                return Ok(None);
            }
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unterminated protocol line",
            ));
        }

        let newline_position = available.iter().position(|byte| *byte == b'\n');
        let take = newline_position.map_or(available.len(), |position| position + 1);
        if line.len().saturating_add(take) > MAX_LINE_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "protocol line exceeds the configured limit",
            ));
        }

        line.extend_from_slice(&available[..take]);
        reader.consume(take);
        if newline_position.is_some() {
            return Ok(Some(line));
        }
    }
}

fn run_protocol<R: Read, W: Write>(input: R, mut output: W) -> io::Result<()> {
    write_line(
        &mut output,
        &json!({
            "protocol": 1,
            "type": "ready",
            "runtimeVersion": env!("CARGO_PKG_VERSION")
        }),
    )?;

    let mut reader = BufReader::new(input);
    loop {
        let line = match read_bounded_line(&mut reader) {
            Ok(Some(line)) => line,
            Ok(None) => return Ok(()),
            Err(_) => {
                let _ = write_line(&mut output, &fatal("resource-limit"));
                return Ok(());
            }
        };

        let message = match serde_json::from_slice::<Value>(&line) {
            Ok(message) => message,
            Err(_) => {
                write_line(&mut output, &fatal("capture-failed"))?;
                return Ok(());
            }
        };

        match handle_message(message) {
            Ok(response) => write_line(&mut output, &response)?,
            Err(code) => {
                write_line(&mut output, &fatal(code))?;
                return Ok(());
            }
        }
    }
}

fn main() {
    let mut arguments = std::env::args();
    let _executable = arguments.next();
    if arguments.next().as_deref() != Some("--protocol=v1") || arguments.next().is_some() {
        eprintln!("Brightdesk Voice native host requires --protocol=v1");
        std::process::exit(64);
    }

    if let Err(_error) = run_protocol(io::stdin().lock(), io::stdout().lock()) {
        // Do not write audio, text, device labels or raw operating-system errors
        // to logs. The trusted Electron host maps process failure to a safe code.
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use brightdesk_voice_audio::device::{AudioDeviceDescriptor, AudioDeviceId};
    use std::io::Cursor;

    #[test]
    fn input_device_payload_filters_playback_and_marks_only_default_input() {
        let default_id = AudioDeviceId::new("mic-default").unwrap();
        let input = AudioDeviceDescriptor::new(
            default_id.clone(),
            "Built-in\u{0001} Microphone",
            true,
            false,
        )
        .unwrap();
        let playback = AudioDeviceDescriptor::new(
            AudioDeviceId::new("speakers").unwrap(),
            "Speakers",
            false,
            true,
        )
        .unwrap();
        let catalogue =
            AudioDeviceCatalog::new(vec![input, playback], Some(default_id), None).unwrap();

        let payload = input_devices_payload(&catalogue);
        let devices = payload["devices"].as_array().unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0]["deviceId"], "mic-default");
        assert_eq!(devices[0]["label"], "Built-in Microphone");
        assert_eq!(devices[0]["isSystemDefault"], true);
    }

    #[test]
    fn input_device_payload_does_not_invent_a_default() {
        let input = AudioDeviceDescriptor::new(
            AudioDeviceId::new("mic-1").unwrap(),
            "External microphone",
            true,
            false,
        )
        .unwrap();
        let catalogue = AudioDeviceCatalog::new(vec![input], None, None).unwrap();

        let payload = input_devices_payload(&catalogue);
        let devices = payload["devices"].as_array().unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0]["isSystemDefault"], false);
    }

    #[test]
    fn start_is_refused_until_a_local_model_is_admitted() {
        let request = json!({
            "sessionId": "session-1",
            "languageTag": "en-AU",
            "device": { "kind": "system-default" }
        });
        assert_eq!(handle_request("start", &request), Err("model-unavailable"));
    }

    #[test]
    fn rejects_unknown_and_extra_payload_fields() {
        let request = json!({
            "sessionId": "session-1",
            "languageTag": "en-AU",
            "device": { "kind": "system-default" },
            "documentText": "must never be forwarded"
        });
        assert_eq!(validate_start_payload(&request), Err("capture-failed"));
    }

    #[test]
    fn validates_bcp47_and_explicit_device_choice() {
        let valid = json!({
            "sessionId": "session-2",
            "languageTag": "en-AU",
            "device": { "kind": "explicit", "deviceId": "opaque-device" }
        });
        assert_eq!(validate_start_payload(&valid), Ok(()));

        let invalid = json!({
            "sessionId": "session-2",
            "languageTag": "not_a_tag",
            "device": { "kind": "system-default" }
        });
        assert_eq!(
            validate_start_payload(&invalid),
            Err("unsupported-language")
        );
    }

    #[test]
    fn rejects_stop_for_a_session_that_was_never_accepted() {
        let payload = json!({ "sessionId": "session-3" });
        assert_eq!(handle_request("stop", &payload), Err("invalid-session"));
        assert_eq!(handle_request("cancel", &payload), Err("invalid-session"));
    }

    #[test]
    fn responds_to_a_valid_start_request_with_content_free_model_error() {
        let message = json!({
            "protocol": 1,
            "type": "request",
            "requestId": "request-1",
            "method": "start",
            "payload": {
                "sessionId": "session-1",
                "languageTag": "en-AU",
                "device": { "kind": "system-default" }
            }
        });
        let response = handle_message(message).unwrap();
        assert_eq!(response["ok"], false);
        assert_eq!(response["errorCode"], "model-unavailable");
        assert_eq!(response["requestId"], "request-1");
    }

    #[test]
    fn read_bounded_line_requires_newline_and_obeys_limit() {
        let mut cursor = Cursor::new(b"{\"ok\":true}\n".to_vec());
        assert_eq!(
            read_bounded_line(&mut cursor).unwrap().unwrap(),
            b"{\"ok\":true}\n"
        );

        let mut unterminated = Cursor::new(b"{\"ok\":true}".to_vec());
        assert_eq!(
            read_bounded_line(&mut unterminated).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn protocol_emits_ready_before_processing_requests() {
        let input = b"{\"protocol\":1,\"type\":\"request\",\"requestId\":\"r1\",\"method\":\"start\",\"payload\":{\"sessionId\":\"s1\",\"languageTag\":\"en-AU\",\"device\":{\"kind\":\"system-default\"}}}\n";
        let mut output = Vec::new();
        run_protocol(&input[..], &mut output).unwrap();
        let lines = std::str::from_utf8(&output)
            .unwrap()
            .lines()
            .collect::<Vec<_>>();
        assert_eq!(lines.len(), 2);
        let ready: Value = serde_json::from_str(lines[0]).unwrap();
        let response: Value = serde_json::from_str(lines[1]).unwrap();
        assert_eq!(ready["type"], "ready");
        assert_eq!(response["errorCode"], "model-unavailable");
    }
}
