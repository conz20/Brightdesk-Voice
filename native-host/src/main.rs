#![deny(unsafe_code)]

// Only the isolated C-ABI adapter may use unsafe calls. The rest of the host
// remains subject to the crate-level deny(unsafe_code) policy.
mod dictation_host;
#[allow(unsafe_code)]
pub mod moonshine;

use brightdesk_voice_audio::cpal_adapter::{CpalDeviceError, CpalDeviceSnapshot};
use brightdesk_voice_audio::device::{
    AudioDeviceCatalog, AudioDeviceDescriptor, AudioDeviceId, DeviceDiscoveryError,
    DeviceSelectionError,
};
use brightdesk_voice_core::LanguageTag;
use cpal::traits::{DeviceTrait, HostTrait};
use cpal::DeviceDirection;
use serde_json::{json, Value};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

type EventSink = Arc<dyn Fn(Value) + Send + Sync>;

use dictation_host::DictationHost;

#[cfg(feature = "rvc-cpu")]
mod rvc_conversion;
#[cfg(test)]
mod synthetic_model;
#[cfg(feature = "rvc-cpu")]
use rvc_conversion::ConversionHost;

#[cfg(not(feature = "rvc-cpu"))]
#[derive(Default)]
struct ConversionHost;

#[cfg(not(feature = "rvc-cpu"))]
impl ConversionHost {
    const AVAILABLE: bool = false;

    fn is_active(&self) -> bool {
        false
    }

    fn release_failed(&mut self) {}

    fn list_local_models(&mut self) -> Result<Value, &'static str> {
        Err("model-unavailable")
    }

    fn start(&mut self, _payload: &Value, _sink: &EventSink) -> Result<Value, &'static str> {
        Err("model-unavailable")
    }

    fn stop(&mut self, _session_id: &str, _event_type: &str) -> Result<Value, &'static str> {
        Err("invalid-session")
    }
}

#[cfg(feature = "rvc-cpu")]
fn new_conversion_host() -> ConversionHost {
    ConversionHost::default()
}

#[cfg(not(feature = "rvc-cpu"))]
fn new_conversion_host() -> ConversionHost {
    ConversionHost
}

const MAX_LINE_BYTES: usize = 64 * 1024;
const MAX_REQUEST_ID_BYTES: usize = 128;
const MAX_SESSION_ID_BYTES: usize = 128;
const MAX_DEVICE_ID_BYTES: usize = 256;
const MAX_DEVICE_LABEL_CHARS: usize = 160;
/// How soon a lost device or failed worker is noticed while a session is running.
const SESSION_CHECK_INTERVAL: Duration = Duration::from_millis(100);
/// How often queued microphone audio is handed to the recogniser during dictation.
const DICTATION_POLL_INTERVAL: Duration = Duration::from_millis(40);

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

/// ALSA always lists a `null` device that records silence and discards playback. Offering
/// it would make a computer with no microphone look as if it had one.
fn is_silent_placeholder(device_id: &str) -> bool {
    device_id == "alsa:null"
}

fn list_input_devices() -> Result<Value, &'static str> {
    let snapshot = CpalDeviceSnapshot::enumerate_default_host().map_err(map_device_error)?;
    Ok(input_devices_payload(snapshot.catalogue()))
}

fn output_devices_payload(catalogue: &AudioDeviceCatalog) -> Value {
    let default_id = catalogue
        .default_output_device()
        .map(|device| device.id().as_str());

    let devices = catalogue
        .output_devices()
        .filter_map(|device| {
            let device_id = device.id().as_str();
            let label = bounded_label(device.name());
            if !valid_opaque_id(device_id, MAX_DEVICE_ID_BYTES)
                || device_id.contains('/')
                || device_id.contains('\\')
                || label.is_empty()
                || is_silent_placeholder(device_id)
            {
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

fn list_output_devices() -> Result<Value, &'static str> {
    let host = cpal::default_host();
    let default_handle = host.default_output_device();
    let default_id = default_handle
        .as_ref()
        .and_then(|device| device.id().ok())
        .map(|id| id.to_string());

    let mut handles = host
        .devices()
        .map_err(|_| "no-output-device")?
        .collect::<Vec<_>>();
    if let Some(default) = default_handle {
        let default_handle_id = default.id().ok().map(|id| id.to_string());
        if let Some(default_handle_id) = default_handle_id {
            let already_present = handles.iter().any(|device| {
                device
                    .id()
                    .ok()
                    .is_some_and(|id| id.to_string() == default_handle_id)
            });
            if !already_present {
                handles.push(default);
            }
        }
    }

    let mut descriptors = Vec::new();
    for device in handles {
        let Ok(id) = device.id() else {
            continue;
        };
        let id = id.to_string();
        if !valid_opaque_id(&id, MAX_DEVICE_ID_BYTES)
            || id.contains('/')
            || id.contains('\\')
            || is_silent_placeholder(&id)
        {
            continue;
        }
        let Ok(description) = device.description() else {
            continue;
        };
        // Do not ask a known input-only device for an output configuration.
        // CPAL's ALSA backend can leak descriptors when probing an unsupported
        // direction; Unknown is still probed because virtual "default" devices
        // may not report direction until the requested output is queried.
        if description.direction() == DeviceDirection::Input {
            continue;
        }
        let label = bounded_label(description.name());
        if label.is_empty() || device.default_output_config().is_err() {
            continue;
        }
        let Ok(id) = AudioDeviceId::new(id) else {
            continue;
        };
        if let Ok(descriptor) = AudioDeviceDescriptor::new(id, label, false, true) {
            descriptors.push(descriptor);
        }
    }

    let default_output = default_id.and_then(|id| {
        descriptors
            .iter()
            .find(|device| device.id().as_str() == id)
            .map(|device| device.id().clone())
    });
    let catalogue = AudioDeviceCatalog::new(descriptors, None, default_output)
        .map_err(|_| "no-output-device")?;
    Ok(output_devices_payload(&catalogue))
}

fn valid_conversion_device_choice(value: &Value) -> Result<(), &'static str> {
    let Some(kind) = value.get("kind").and_then(Value::as_str) else {
        return Err("conversion-failed");
    };
    match kind {
        "system-default" if exact_keys(value, &["kind"]) => Ok(()),
        "explicit" if exact_keys(value, &["kind", "deviceId"]) => {
            let id = value
                .get("deviceId")
                .and_then(Value::as_str)
                .ok_or("device-disappeared")?;
            if valid_opaque_id(id, MAX_DEVICE_ID_BYTES) && !id.contains('/') && !id.contains('\\') {
                Ok(())
            } else {
                Err("device-disappeared")
            }
        }
        _ => Err("conversion-failed"),
    }
}

fn valid_conversion_audio_format(value: &Value) -> Result<(), &'static str> {
    if !exact_keys(value, &["sampleRateHz", "channelCount"]) {
        return Err("unsupported-device-format");
    }
    let sample_rate = value
        .get("sampleRateHz")
        .and_then(Value::as_u64)
        .ok_or("unsupported-device-format")?;
    let channels = value
        .get("channelCount")
        .and_then(Value::as_u64)
        .ok_or("unsupported-device-format")?;
    if !(8_000..=192_000).contains(&sample_rate) || !(1..=2).contains(&channels) {
        return Err("unsupported-device-format");
    }
    Ok(())
}

fn validate_voice_conversion_start_payload(payload: &Value) -> Result<(), &'static str> {
    if !exact_keys(
        payload,
        &[
            "sessionId",
            "modelId",
            "inputDevice",
            "outputDevice",
            "inputFormat",
            "outputFormat",
        ],
    ) {
        return Err("conversion-failed");
    }

    let session_id = payload
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or("invalid-session")?;
    if !valid_opaque_id(session_id, MAX_SESSION_ID_BYTES) {
        return Err("invalid-session");
    }

    let model_id = payload
        .get("modelId")
        .and_then(Value::as_str)
        .ok_or("model-unavailable")?;
    if !valid_opaque_id(model_id, 128) || model_id.contains('/') || model_id.contains('\\') {
        return Err("model-unavailable");
    }

    valid_conversion_device_choice(payload.get("inputDevice").ok_or("conversion-failed")?)?;
    valid_conversion_device_choice(payload.get("outputDevice").ok_or("conversion-failed")?)?;
    valid_conversion_audio_format(
        payload
            .get("inputFormat")
            .ok_or("unsupported-device-format")?,
    )?;
    valid_conversion_audio_format(
        payload
            .get("outputFormat")
            .ok_or("unsupported-device-format")?,
    )?;
    Ok(())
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

/// Describes this build without naming devices, models or paths.
fn capabilities_payload(dictation: bool) -> Value {
    json!({
        "adapterVersion": 1,
        "runtimeVersion": env!("CARGO_PKG_VERSION"),
        "platform": std::env::consts::OS,
        "architecture": std::env::consts::ARCH,
        // True when the installed product carries the dictation runtime and model.
        "dictation": dictation,
        "voiceConversion": ConversionHost::AVAILABLE,
        // Only the CPU runtime is compiled in.
        "hardwareAcceleration": false
    })
}

fn handle_request_with_runtime(
    method: &str,
    payload: &Value,
    conversion_host: &mut ConversionHost,
    dictation_host: &mut DictationHost,
    event_sink: &EventSink,
) -> Result<Value, &'static str> {
    match method {
        "getCapabilities" => {
            if !exact_keys(payload, &[]) {
                return Err("conversion-failed");
            }
            Ok(capabilities_payload(dictation_host.available()))
        }
        "listInputDevices" => {
            if !exact_keys(payload, &[]) {
                return Err("capture-failed");
            }
            list_input_devices()
        }
        "listOutputDevices" => {
            if !exact_keys(payload, &[]) {
                return Err("conversion-failed");
            }
            list_output_devices()
        }
        "listLocalModels" => {
            if !exact_keys(payload, &[]) {
                return Err("model-unavailable");
            }
            conversion_host.list_local_models()
        }
        "startVoiceConversion" => {
            validate_voice_conversion_start_payload(payload)?;
            if dictation_host.is_active() {
                return Err("session-already-active");
            }
            conversion_host.start(payload, event_sink)
        }
        "stopVoiceConversion" => {
            validate_session_payload(payload)?;
            let session_id = payload["sessionId"].as_str().ok_or("invalid-session")?;
            conversion_host.stop(session_id, "stopped")
        }
        "cancelVoiceConversion" => {
            validate_session_payload(payload)?;
            let session_id = payload["sessionId"].as_str().ok_or("invalid-session")?;
            conversion_host.stop(session_id, "cancelled")
        }
        "start" => {
            validate_start_payload(payload)?;
            if conversion_host.is_active() {
                return Err("session-already-active");
            }
            // The model is checked before the microphone opens, so a missing or altered
            // model never leaves capture running with nothing to transcribe it.
            dictation_host.start(payload)
        }
        "stop" | "cancel" => {
            validate_session_payload(payload)?;
            let session_id = payload["sessionId"].as_str().ok_or("invalid-session")?;
            dictation_host.stop(session_id, method == "cancel")
        }
        _ => Err("capture-failed"),
    }
}

#[cfg(test)]
fn handle_request(method: &str, payload: &Value) -> Result<Value, &'static str> {
    let mut conversion_host = new_conversion_host();
    let event_sink: EventSink = Arc::new(|_event| {});
    let mut dictation_host = DictationHost::with_directory(Arc::clone(&event_sink), None);
    handle_request_with_runtime(
        method,
        payload,
        &mut conversion_host,
        &mut dictation_host,
        &event_sink,
    )
}

fn handle_message_with_runtime(
    value: Value,
    conversion_host: &mut ConversionHost,
    dictation_host: &mut DictationHost,
    event_sink: &EventSink,
) -> Result<Value, &'static str> {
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

    Ok(
        match handle_request_with_runtime(
            method,
            payload,
            conversion_host,
            dictation_host,
            event_sink,
        ) {
            Ok(payload) => response_ok(request_id, payload),
            Err(code) => response_error(request_id, code),
        },
    )
}

#[cfg(test)]
fn handle_message(value: Value) -> Result<Value, &'static str> {
    let mut conversion_host = new_conversion_host();
    let event_sink: EventSink = Arc::new(|_event| {});
    let mut dictation_host = DictationHost::with_directory(Arc::clone(&event_sink), None);
    handle_message_with_runtime(
        value,
        &mut conversion_host,
        &mut dictation_host,
        &event_sink,
    )
}

fn write_shared<W: Write>(output: &Arc<Mutex<W>>, message: &Value) -> io::Result<()> {
    let mut writer = output
        .lock()
        .map_err(|_| io::Error::other("native host stdout lock poisoned"))?;
    write_line(&mut *writer, message)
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

fn run_protocol<R, W>(input: R, output: W) -> io::Result<()>
where
    R: Read + Send + 'static,
    W: Write + Send + 'static,
{
    let output = Arc::new(Mutex::new(output));
    write_shared(
        &output,
        &json!({
            "protocol": 1,
            "type": "ready",
            "runtimeVersion": env!("CARGO_PKG_VERSION")
        }),
    )?;

    let event_output = Arc::clone(&output);
    let event_sink: EventSink = Arc::new(move |event| {
        let _ = write_shared(
            &event_output,
            &json!({ "protocol": 1, "type": "conversion-event", "event": event }),
        );
    });
    let dictation_output = Arc::clone(&output);
    let dictation_sink: EventSink = Arc::new(move |event| {
        let _ = write_shared(
            &dictation_output,
            &json!({ "protocol": 1, "type": "event", "event": event }),
        );
    });
    let mut dictation_host = DictationHost::from_environment(dictation_sink);
    let mut conversion_host = new_conversion_host();
    // Requests are read on their own thread so that a running session is still checked
    // while no request arrives. Audio devices stay owned by this thread.
    let (line_sender, lines) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("brightdesk-voice-requests".to_owned())
        .spawn(move || {
            let mut reader = BufReader::new(input);
            loop {
                let line = read_bounded_line(&mut reader);
                let finished = !matches!(line, Ok(Some(_)));
                if line_sender.send(line).is_err() || finished {
                    return;
                }
            }
        })?;

    loop {
        let received = if dictation_host.is_active() {
            lines.recv_timeout(DICTATION_POLL_INTERVAL)
        } else if conversion_host.is_active() {
            lines.recv_timeout(SESSION_CHECK_INTERVAL)
        } else {
            lines.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        conversion_host.release_failed();
        dictation_host.poll();
        let line = match received {
            Ok(Ok(Some(line))) => line,
            Ok(Ok(None)) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => continue,
            Ok(Err(_)) => {
                let _ = write_shared(&output, &fatal("resource-limit"));
                return Ok(());
            }
        };

        let message = match serde_json::from_slice::<Value>(&line) {
            Ok(message) => message,
            Err(_) => {
                write_shared(&output, &fatal("capture-failed"))?;
                return Ok(());
            }
        };

        match handle_message_with_runtime(
            message,
            &mut conversion_host,
            &mut dictation_host,
            &event_sink,
        ) {
            Ok(response) => write_shared(&output, &response)?,
            Err(code) => {
                write_shared(&output, &fatal(code))?;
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

    if let Err(_error) = run_protocol(io::stdin(), io::stdout()) {
        // Do not write audio, text, device labels or raw operating-system errors
        // to logs. The trusted Electron host maps process failure to a safe code.
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_silent_alsa_placeholder_is_not_offered_as_a_device() {
        assert!(is_silent_placeholder("alsa:null"));
        assert!(!is_silent_placeholder("alsa:default"));
    }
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

    #[derive(Clone)]
    struct SharedTestOutput(Arc<Mutex<Vec<u8>>>);

    impl Write for SharedTestOutput {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let mut output = self
                .0
                .lock()
                .map_err(|_| io::Error::other("test output poisoned"))?;
            output.extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn protocol_emits_ready_before_processing_requests() {
        let input = b"{\"protocol\":1,\"type\":\"request\",\"requestId\":\"r1\",\"method\":\"start\",\"payload\":{\"sessionId\":\"s1\",\"languageTag\":\"en-AU\",\"device\":{\"kind\":\"system-default\"}}}\n";
        let output = Arc::new(Mutex::new(Vec::new()));
        run_protocol(&input[..], SharedTestOutput(Arc::clone(&output))).unwrap();
        let captured = output.lock().unwrap();
        let lines = std::str::from_utf8(&captured)
            .unwrap()
            .lines()
            .collect::<Vec<_>>();
        assert_eq!(lines.len(), 2);
        let ready: Value = serde_json::from_str(lines[0]).unwrap();
        let response: Value = serde_json::from_str(lines[1]).unwrap();
        assert_eq!(ready["type"], "ready");
        assert_eq!(response["errorCode"], "model-unavailable");
    }

    #[test]
    fn capabilities_describe_the_build_without_device_or_path_details() {
        let capabilities = handle_request("getCapabilities", &json!({})).unwrap();
        assert_eq!(capabilities["adapterVersion"], 1);
        assert_eq!(capabilities["platform"], std::env::consts::OS);
        assert_eq!(capabilities["voiceConversion"], cfg!(feature = "rvc-cpu"));
        // These tests run without the installed dictation folder.
        assert_eq!(capabilities["dictation"], false);
        assert_eq!(capabilities.as_object().unwrap().len(), 7);
        assert_eq!(
            handle_request("getCapabilities", &json!({ "verbose": true })),
            Err("conversion-failed")
        );
    }

    fn valid_conversion_payload() -> Value {
        json!({
            "sessionId": "conversion-session-1",
            "modelId": "locally-approved-model",
            "inputDevice": { "kind": "system-default" },
            "outputDevice": { "kind": "explicit", "deviceId": "opaque-speaker" },
            "inputFormat": { "sampleRateHz": 48_000, "channelCount": 1 },
            "outputFormat": { "sampleRateHz": 48_000, "channelCount": 2 }
        })
    }

    #[test]
    fn valid_voice_conversion_request_is_refused_until_a_local_rvc_provider_is_admitted() {
        let payload = valid_conversion_payload();
        assert_eq!(validate_voice_conversion_start_payload(&payload), Ok(()));
        assert_eq!(
            handle_request("startVoiceConversion", &payload),
            Err("model-unavailable")
        );
    }

    #[test]
    fn conversion_request_rejects_filesystem_paths_and_raw_audio_fields() {
        let mut payload = valid_conversion_payload();
        payload["modelId"] = json!("../models/voice.vfrm");
        assert_eq!(
            validate_voice_conversion_start_payload(&payload),
            Err("model-unavailable")
        );

        let mut payload = valid_conversion_payload();
        payload["pcm"] = json!([0.0, 0.1, -0.1]);
        assert_eq!(
            validate_voice_conversion_start_payload(&payload),
            Err("conversion-failed")
        );
    }

    #[test]
    fn conversion_request_rejects_invalid_device_and_audio_formats() {
        let mut payload = valid_conversion_payload();
        payload["outputDevice"] = json!({ "kind": "explicit", "deviceId": "../../speaker" });
        assert_eq!(
            validate_voice_conversion_start_payload(&payload),
            Err("device-disappeared")
        );

        let mut payload = valid_conversion_payload();
        payload["inputFormat"] = json!({ "sampleRateHz": 1, "channelCount": 2 });
        assert_eq!(
            validate_voice_conversion_start_payload(&payload),
            Err("unsupported-device-format")
        );
    }

    #[test]
    fn conversion_stop_and_cancel_are_refused_without_an_accepted_session() {
        let payload = json!({ "sessionId": "conversion-session-1" });
        assert_eq!(
            handle_request("stopVoiceConversion", &payload),
            Err("invalid-session")
        );
        assert_eq!(
            handle_request("cancelVoiceConversion", &payload),
            Err("invalid-session")
        );
    }

    #[test]
    fn output_device_payload_filters_capture_only_devices_and_marks_default_output() {
        let microphone_id = AudioDeviceId::new("mic-1").unwrap();
        let speaker_id = AudioDeviceId::new("speaker-1").unwrap();
        let microphone =
            AudioDeviceDescriptor::new(microphone_id, "Built-in Microphone", true, false).unwrap();
        let speaker =
            AudioDeviceDescriptor::new(speaker_id.clone(), "Built-in Speakers", false, true)
                .unwrap();
        let catalogue =
            AudioDeviceCatalog::new(vec![microphone, speaker], None, Some(speaker_id)).unwrap();

        let payload = output_devices_payload(&catalogue);
        let devices = payload["devices"].as_array().unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0]["deviceId"], "speaker-1");
        assert_eq!(devices[0]["label"], "Built-in Speakers");
        assert_eq!(devices[0]["isSystemDefault"], true);
    }
}
