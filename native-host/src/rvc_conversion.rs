use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::{
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use vocal_audio::{RealtimeBufferConfig, StreamConfig};
use vocal_runtime::{
    audio_host::{open_audio_stream, AudioStartFailure, AudioStream},
    DeviceConfig, RuntimeBackend, RuntimeConfig, RuntimeContext,
};
use vocal_session::{FailureCallback, ProcessingSession, SessionControls};
use vocal_types::AudioFormat;

use crate::EventSink;

const MODEL_DIRECTORY_ENV: &str = "BRIGHTDESK_VOICE_MODEL_DIRECTORY";
const WORKER_NAME: &str = "brightdesk-voice-conversion";
const DEFAULT_BLOCK_MILLIS: u32 = 10;
const MAX_MODEL_FILE_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_LISTED_MODELS: usize = 64;

#[derive(Default)]
struct EventState {
    sequence: u64,
    started: bool,
    terminal: bool,
    failure_before_start: bool,
}

#[derive(Clone)]
struct EventEmitter {
    session_id: String,
    state: Arc<Mutex<EventState>>,
    sink: EventSink,
}

impl EventEmitter {
    fn new(session_id: String, sink: EventSink) -> Self {
        Self {
            session_id,
            state: Arc::new(Mutex::new(EventState::default())),
            sink,
        }
    }

    fn next_event(&self, state: &mut EventState, event_type: &str, code: Option<&str>) -> Value {
        state.sequence = state.sequence.saturating_add(1);
        let mut event = json!({
            "version": 1,
            "sessionId": self.session_id,
            "eventSequence": state.sequence,
            "type": event_type
        });
        if let Some(code) = code {
            event["code"] = json!(code);
        }
        event
    }

    fn started(&self) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        if state.terminal || state.started {
            return false;
        }
        if state.failure_before_start {
            state.terminal = true;
            let event = self.next_event(&mut state, "failed", Some("conversion-failed"));
            (self.sink)(event);
            false
        } else {
            state.started = true;
            let event = self.next_event(&mut state, "started", None);
            (self.sink)(event);
            true
        }
    }

    fn failed(&self) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if state.terminal {
            return;
        }
        if !state.started {
            state.failure_before_start = true;
            return;
        }
        state.terminal = true;
        let event = self.next_event(&mut state, "failed", Some("conversion-failed"));
        (self.sink)(event);
    }

    fn terminal(&self, event_type: &str) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if state.terminal || !state.started {
            return;
        }
        state.terminal = true;
        let event = self.next_event(&mut state, event_type, None);
        (self.sink)(event);
    }
}

struct ActiveConversion {
    session_id: String,
    runtime: RuntimeContext,
    stream: Option<AudioStream>,
    session: Option<ProcessingSession>,
    events: EventEmitter,
}

#[derive(Default)]
pub struct ConversionHost {
    active: Option<ActiveConversion>,
}

impl ConversionHost {
    pub fn list_local_models(&mut self) -> Result<Value, &'static str> {
        self.reap_finished();
        if self.active.is_some() {
            return Err("session-already-active");
        }

        let model_root = local_model_directory()?;
        let config = RuntimeConfig {
            model_directory: Some(model_root.display().to_string()),
            ..RuntimeConfig::default()
        };
        let runtime = RuntimeContext::new(config).map_err(|_| "model-unavailable")?;
        let catalogue = runtime
            .scan_model_directory(model_root.display().to_string())
            .map_err(|_| "model-unavailable")?;
        drop(runtime);

        let mut seen = HashSet::new();
        let mut models = Vec::new();
        for entry in catalogue.entries {
            if !entry.components.synth.present
                || !entry.components.hubert.present
                || !entry.components.rmvpe.present
                || !Path::new(&entry.path)
                    .extension()
                    .and_then(|value| value.to_str())
                    .is_some_and(|value| {
                        value.eq_ignore_ascii_case("vfr") || value.eq_ignore_ascii_case("vfrm")
                    })
            {
                continue;
            }
            let Ok(path) = canonical_model_path_within_root(&model_root, Path::new(&entry.path))
            else {
                continue;
            };
            let digest = model_file_digest(&path)?;
            let model_id = content_model_id(&entry.model.id, &digest);
            if !seen.insert(model_id.clone()) {
                continue;
            }
            // The upstream catalogue does not provide a verified licence or author record.
            // Do not infer rights from filenames or model contents.
            let author_claim = String::new();
            let license_claim = String::new();
            let size_bytes = fs::metadata(&path).map_err(|_| "model-unavailable")?.len();
            models.push(json!({
                "modelId": model_id,
                "displayName": safe_claim(&entry.model.display_name),
                "architecture": safe_claim(&entry.model.architecture),
                "version": safe_claim(&entry.model.version),
                "sampleRateHz": entry.model.sample_rate,
                "featureDims": entry.model.feature_dims,
                "usesF0": entry.model.uses_f0,
                "authorClaim": author_claim,
                "licenseClaim": license_claim,
                "sizeBytes": size_bytes
            }));
            if models.len() >= MAX_LISTED_MODELS {
                break;
            }
        }

        models.sort_by(|left, right| {
            left["displayName"]
                .as_str()
                .unwrap_or_default()
                .to_ascii_lowercase()
                .cmp(
                    &right["displayName"]
                        .as_str()
                        .unwrap_or_default()
                        .to_ascii_lowercase(),
                )
        });
        Ok(json!({ "models": models }))
    }

    pub fn start(&mut self, payload: &Value, sink: &EventSink) -> Result<Value, &'static str> {
        self.reap_finished();
        if self.active.is_some() {
            return Err("session-already-active");
        }

        let session_id = payload
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or("invalid-session")?
            .to_owned();
        let model_id = payload
            .get("modelId")
            .and_then(Value::as_str)
            .ok_or("model-unavailable")?;

        let model_root = local_model_directory()?;
        let input_format = parse_audio_format(payload.get("inputFormat"))?;
        let output_format = parse_audio_format(payload.get("outputFormat"))?;
        let input_device = parse_device_choice(payload.get("inputDevice"))?;
        let output_device = parse_device_choice(payload.get("outputDevice"))?;

        let config = RuntimeConfig {
            backend: RuntimeBackend::RvcCpu,
            backend_auto: false,
            input_format,
            output_format,
            model_directory: Some(model_root.display().to_string()),
            device: DeviceConfig {
                input_device,
                output_device,
                block_frames: (input_format.sample_rate / (1000 / DEFAULT_BLOCK_MILLIS))
                    .clamp(64, 8192) as usize,
                queue_blocks: 3,
            },
            ..RuntimeConfig::default()
        };

        let runtime = RuntimeContext::new(config.clone()).map_err(|_| "conversion-failed")?;
        let catalogue = runtime
            .scan_model_directory(model_root.display().to_string())
            .map_err(|_| "model-unavailable")?;
        let model_path = catalogue
            .entries
            .iter()
            .filter(|entry| {
                entry.components.synth.present
                    && entry.components.hubert.present
                    && entry.components.rmvpe.present
                    && Path::new(&entry.path)
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| {
                            ext.eq_ignore_ascii_case("vfr") || ext.eq_ignore_ascii_case("vfrm")
                        })
            })
            .find_map(|entry| {
                let path =
                    canonical_model_path_within_root(&model_root, Path::new(&entry.path)).ok()?;
                let digest = model_file_digest(&path).ok()?;
                (content_model_id(&entry.model.id, &digest) == model_id).then_some(path)
            })
            .ok_or("model-unavailable")?;
        let model_path = fs::canonicalize(model_path).map_err(|_| "model-unavailable")?;
        if !model_path.starts_with(&model_root) {
            return Err("model-unavailable");
        }

        runtime
            .load_model(model_path.display().to_string())
            .map_err(|_| "model-invalid")?;
        let batch_frames = runtime
            .processing_batch_frames()
            .map_err(|_| "model-invalid")?;
        let stream_config = StreamConfig {
            format: input_format,
            block_frames: config.device.block_frames,
            queue_blocks: config.device.queue_blocks,
        }
        .validate()
        .map_err(|_| "unsupported-device-format")?;
        let buffering = RealtimeBufferConfig::for_batch(stream_config, batch_frames)
            .map_err(|_| "resource-limit")?;

        runtime.start_processing().map_err(|_| "model-invalid")?;

        let opened = match open_audio_stream(
            &config,
            stream_config,
            buffering.queues,
            Arc::new(|_message| {}),
        ) {
            Ok(opened) => opened,
            Err(error) => {
                let code = map_audio_error(error.kind, error.context.direction.as_deref());
                let _ = runtime.abort_processing_start();
                let _ = runtime.unload_model();
                return Err(code);
            }
        };

        let events = EventEmitter::new(session_id.clone(), Arc::clone(sink));
        let failed_events = events.clone();
        let on_failure: FailureCallback = Arc::new(move |_message| failed_events.failed());

        let session = match ProcessingSession::start_with_worker_io(
            runtime.clone(),
            opened.worker,
            input_format,
            output_format,
            buffering,
            SessionControls::default(),
            WORKER_NAME.to_owned(),
            Some(on_failure),
            None,
        ) {
            Ok(session) => session,
            Err(_) => {
                drop(opened.stream);
                let _ = runtime.abort_processing_start();
                let _ = runtime.unload_model();
                return Err("conversion-failed");
            }
        };

        if !events.started() {
            let mut session = session;
            session.signal_stop();
            drop(opened.stream);
            session.stop();
            let _ = runtime.unload_model();
            return Err("conversion-failed");
        }

        self.active = Some(ActiveConversion {
            session_id,
            runtime,
            stream: Some(opened.stream),
            session: Some(session),
            events,
        });
        Ok(json!({ "accepted": true }))
    }

    pub fn stop(&mut self, session_id: &str, event_type: &str) -> Result<Value, &'static str> {
        let Some(mut active) = self.active.take() else {
            return Err("invalid-session");
        };
        if active.session_id != session_id {
            self.active = Some(active);
            return Err("invalid-session");
        }
        close_active(&mut active);
        active.events.terminal(event_type);
        Ok(if event_type == "cancelled" {
            json!({ "cancelled": true })
        } else {
            json!({ "stopped": true })
        })
    }

    fn reap_finished(&mut self) {
        let finished = self
            .active
            .as_ref()
            .and_then(|active| active.session.as_ref())
            .is_some_and(|session| !session.is_alive());
        if finished {
            if let Some(mut active) = self.active.take() {
                close_active(&mut active);
            }
        }
    }
}

fn close_active(active: &mut ActiveConversion) {
    let _ = active.runtime.stop_processing();
    if let Some(session) = active.session.as_ref() {
        session.signal_stop();
    }
    drop(active.stream.take());
    if let Some(mut session) = active.session.take() {
        session.stop();
    }
    let _ = active.runtime.unload_model();
}

const MAX_MODEL_CLAIM_CHARS: usize = 128;

/// Converts untrusted model-manifest labels into bounded, single-line display claims.
/// This is presentation hygiene only: it does not establish model authorship or licence.
fn safe_claim(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() || character.is_whitespace() {
                ' '
            } else {
                character
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_MODEL_CLAIM_CHARS)
        .collect()
}

fn canonical_model_path_within_root(
    model_root: &Path,
    candidate: &Path,
) -> Result<PathBuf, &'static str> {
    if !model_root.is_absolute() {
        return Err("model-unavailable");
    }
    let canonical = fs::canonicalize(candidate).map_err(|_| "model-unavailable")?;
    if !canonical.starts_with(model_root) {
        return Err("model-unavailable");
    }
    let metadata = fs::metadata(&canonical).map_err(|_| "model-unavailable")?;
    if !metadata.is_file() {
        return Err("model-unavailable");
    }
    Ok(canonical)
}

fn model_file_digest(path: &Path) -> Result<[u8; 32], &'static str> {
    let mut file = fs::File::open(path).map_err(|_| "model-unavailable")?;
    let size = file.metadata().map_err(|_| "model-unavailable")?.len();
    if size == 0 || size > MAX_MODEL_FILE_BYTES {
        return Err("resource-limit");
    }
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|_| "model-unavailable")?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(digest.finalize().into())
}

fn content_model_id(manifest_id: &str, digest: &[u8; 32]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"brightdesk-voice-rvc-model-v1\0");
    hasher.update(manifest_id.as_bytes());
    hasher.update([0]);
    hasher.update(digest);
    format!("{:x}", hasher.finalize())
}

fn local_model_directory() -> Result<PathBuf, &'static str> {
    let raw = env::var(MODEL_DIRECTORY_ENV).map_err(|_| "model-unavailable")?;
    let path = PathBuf::from(raw);
    if !path.is_absolute() {
        return Err("model-unavailable");
    }
    let root = fs::canonicalize(path).map_err(|_| "model-unavailable")?;
    if !root.is_dir() {
        return Err("model-unavailable");
    }
    Ok(root)
}

fn parse_audio_format(value: Option<&Value>) -> Result<AudioFormat, &'static str> {
    let value = value.ok_or("unsupported-device-format")?;
    let sample_rate = value
        .get("sampleRateHz")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or("unsupported-device-format")?;
    let channels = value
        .get("channelCount")
        .and_then(Value::as_u64)
        .and_then(|value| u16::try_from(value).ok())
        .ok_or("unsupported-device-format")?;
    if !(8_000..=192_000).contains(&sample_rate) || !(1..=2).contains(&channels) {
        return Err("unsupported-device-format");
    }
    AudioFormat {
        sample_rate,
        channels,
    }
    .validate()
    .map_err(|_| "unsupported-device-format")?;
    Ok(AudioFormat {
        sample_rate,
        channels,
    })
}

fn parse_device_choice(value: Option<&Value>) -> Result<Option<String>, &'static str> {
    let value = value.ok_or("conversion-failed")?;
    match value.get("kind").and_then(Value::as_str) {
        Some("system-default") => Ok(None),
        Some("explicit") => value
            .get("deviceId")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .map(Some)
            .ok_or("device-disappeared"),
        _ => Err("conversion-failed"),
    }
}

fn map_audio_error(kind: AudioStartFailure, direction: Option<&str>) -> &'static str {
    match kind {
        AudioStartFailure::DeviceBusy => "device-busy",
        AudioStartFailure::DeviceUnavailable => match direction {
            Some("capture") => "no-input-device",
            Some("render") => "no-output-device",
            _ => "device-disappeared",
        },
        AudioStartFailure::PermissionDenied => "permission-denied",
        AudioStartFailure::UnsupportedFormat => "unsupported-device-format",
        AudioStartFailure::ServiceUnavailable | AudioStartFailure::Initialization => {
            "capture-failed"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    static MODEL_TEST_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    #[test]
    fn model_manifest_claims_are_single_line_trimmed_and_bounded() {
        assert_eq!(safe_claim("  Voice\n Model\t v1  "), "Voice Model v1");
        assert_eq!(safe_claim(""), "");
        assert_eq!(safe_claim("日本語モデル"), "日本語モデル");

        let long_claim = "x".repeat(MAX_MODEL_CLAIM_CHARS + 20);
        let sanitized = safe_claim(&long_claim);
        assert_eq!(sanitized.chars().count(), MAX_MODEL_CLAIM_CHARS);
        assert!(sanitized.chars().all(|character| !character.is_control()));
    }

    fn event_capture() -> (EventSink, Arc<Mutex<Vec<Value>>>) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let captured = Arc::clone(&events);
        let sink: EventSink = Arc::new(move |event| {
            if let Ok(mut events) = captured.lock() {
                events.push(event);
            }
        });
        (sink, events)
    }

    #[cfg(unix)]
    #[test]
    fn model_catalogue_rejects_symlinks_outside_trusted_root() {
        let suffix = MODEL_TEST_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "brightdesk-voice-model-root-{}-{suffix}",
            std::process::id()
        ));
        let outside = std::env::temp_dir().join(format!(
            "brightdesk-voice-model-outside-{}-{suffix}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();

        let outside_model = outside.join("outside.vfrm");
        fs::write(&outside_model, b"outside model bytes").unwrap();
        let link = root.join("escape.vfrm");
        std::os::unix::fs::symlink(&outside_model, &link).unwrap();

        let canonical_root = fs::canonicalize(&root).unwrap();
        assert_eq!(
            canonical_model_path_within_root(&canonical_root, &link),
            Err("model-unavailable")
        );

        let inside_model = root.join("inside.vfrm");
        fs::write(&inside_model, b"inside model bytes").unwrap();
        assert_eq!(
            canonical_model_path_within_root(&canonical_root, &inside_model),
            Ok(fs::canonicalize(&inside_model).unwrap())
        );

        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }

    #[test]
    fn model_id_changes_when_the_local_model_file_changes() {
        let path = std::env::temp_dir().join(format!(
            "brightdesk-voice-model-{}-{}.vfrm",
            std::process::id(),
            MODEL_TEST_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::write(&path, b"first model bytes").unwrap();
        let first_digest = model_file_digest(&path).unwrap();
        let first_id = content_model_id("local-model", &first_digest);
        fs::write(&path, b"replacement model bytes").unwrap();
        let second_digest = model_file_digest(&path).unwrap();
        let second_id = content_model_id("local-model", &second_digest);
        let _ = fs::remove_file(&path);
        assert_ne!(first_id, second_id);
        assert_eq!(first_id.len(), 64);
    }

    #[test]
    fn conversion_lifecycle_events_have_monotonic_sequences() {
        let (sink, received) = event_capture();
        let events = EventEmitter::new("session-a".into(), sink);
        assert!(events.started());
        events.failed();
        events.terminal("stopped");

        let received = received.lock().unwrap();
        assert_eq!(received.len(), 2);
        assert_eq!(received[0]["type"], "started");
        assert_eq!(received[0]["eventSequence"], 1);
        assert_eq!(received[1]["type"], "failed");
        assert_eq!(received[1]["eventSequence"], 2);
        assert_eq!(received[1]["code"], "conversion-failed");
    }

    #[test]
    fn early_worker_failure_never_emits_started_after_failed() {
        let (sink, received) = event_capture();
        let events = EventEmitter::new("session-b".into(), sink);
        events.failed();
        assert!(!events.started());

        let received = received.lock().unwrap();
        assert_eq!(received.len(), 1);
        assert_eq!(received[0]["type"], "failed");
        assert_eq!(received[0]["eventSequence"], 1);
    }

    #[test]
    fn conversion_audio_formats_are_bounded_before_runtime_use() {
        let valid = json!({ "sampleRateHz": 48_000, "channelCount": 1 });
        let parsed = parse_audio_format(Some(&valid)).unwrap();
        assert_eq!(parsed.sample_rate, 48_000);
        assert_eq!(parsed.channels, 1);

        let invalid = json!({ "sampleRateHz": 384_000, "channelCount": 1 });
        assert_eq!(
            parse_audio_format(Some(&invalid)),
            Err("unsupported-device-format")
        );
    }

    #[test]
    fn native_device_selection_preserves_system_default_or_opaque_id() {
        assert_eq!(
            parse_device_choice(Some(&json!({ "kind": "system-default" }))),
            Ok(None)
        );
        assert_eq!(
            parse_device_choice(Some(&json!({
                "kind": "explicit",
                "deviceId": "opaque-device"
            }))),
            Ok(Some("opaque-device".into()))
        );
    }
}
