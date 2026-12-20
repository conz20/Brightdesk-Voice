use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::{
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc, Mutex,
    },
};

#[cfg(windows)]
use vocal_audio::StreamLifecycle;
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

/// The first fatal audio-stream fault of a session, shared with device callbacks.
///
/// Callbacks may run on a real-time thread, so they only store a number here. The
/// protocol thread reads it, closes the devices and then reports the failure.
#[derive(Clone, Default)]
struct StreamFault(Arc<AtomicU8>);

impl StreamFault {
    const NONE: u8 = 0;
    const DEVICE_LOST: u8 = 1;
    const STREAM_BROKEN: u8 = 2;

    fn record(&self, message: &str) {
        let fault = classify_stream_error(message);
        if fault != Self::NONE {
            let _ = self
                .0
                .compare_exchange(Self::NONE, fault, Ordering::AcqRel, Ordering::Acquire);
        }
    }

    fn code(&self) -> Option<&'static str> {
        match self.0.load(Ordering::Acquire) {
            Self::NONE => None,
            Self::DEVICE_LOST => Some("device-disappeared"),
            _ => Some("capture-failed"),
        }
    }
}

/// Separates lost devices from glitches that CPAL 0.18.2 recovers from by itself.
///
/// The audio runtime forwards only the error text. These strings belong to the exactly
/// pinned CPAL release, and the tests build the standard ones from `cpal::ErrorKind`.
fn classify_stream_error(message: &str) -> u8 {
    use cpal::ErrorKind;

    let is = |kind: ErrorKind| message == kind.to_string();
    let recoverable = is(ErrorKind::Xrun)
        || is(ErrorKind::DeviceChanged)
        || is(ErrorKind::RealtimeDenied)
        || message == "default output device changed"
        || message == "Device does not support suspend/resume"
        || message.starts_with("Failed to promote audio thread to real-time priority");
    if recoverable {
        StreamFault::NONE
    } else if is(ErrorKind::DeviceNotAvailable)
        || message == "Device disconnected"
        || message == "no default output device"
    {
        StreamFault::DEVICE_LOST
    } else {
        StreamFault::STREAM_BROKEN
    }
}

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

    fn failed(&self, code: &str) {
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
        let event = self.next_event(&mut state, "failed", Some(code));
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
    fault: StreamFault,
}

impl ActiveConversion {
    /// The reason this session can no longer run, if any.
    fn failure(&self) -> Option<&'static str> {
        // Native WASAPI records faults on the stream instead of calling back.
        #[cfg(windows)]
        if let Some(AudioStream::Wasapi(stream)) = self.stream.as_ref() {
            if stream.status().lifecycle == StreamLifecycle::Failed {
                return Some("device-disappeared");
            }
        }
        if let Some(code) = self.fault.code() {
            return Some(code);
        }
        let worker_ended = self
            .session
            .as_ref()
            .is_some_and(|session| !session.is_alive());
        worker_ended.then_some("conversion-failed")
    }
}

#[derive(Default)]
pub struct ConversionHost {
    active: Option<ActiveConversion>,
}

impl ConversionHost {
    pub const AVAILABLE: bool = true;

    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Closes the microphone and speaker of a session that can no longer run, then
    /// reports why. Devices are released before the app is told the session ended.
    pub fn release_failed(&mut self) {
        let Some(code) = self.active.as_ref().and_then(ActiveConversion::failure) else {
            return;
        };
        if let Some(mut active) = self.active.take() {
            close_active(&mut active);
            active.events.failed(code);
        }
    }

    pub fn list_local_models(&mut self) -> Result<Value, &'static str> {
        self.release_failed();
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
        self.release_failed();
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

        let fault = StreamFault::default();
        let reported_fault = fault.clone();
        let opened = match open_audio_stream(
            &config,
            stream_config,
            buffering.queues,
            Arc::new(move |message: String| reported_fault.record(&message)),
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
        let on_failure: FailureCallback =
            Arc::new(move |_message| failed_events.failed("conversion-failed"));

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
            fault,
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
}

impl Drop for ConversionHost {
    fn drop(&mut self) {
        if let Some(mut active) = self.active.take() {
            close_active(&mut active);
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
        events.failed("device-disappeared");
        events.terminal("stopped");

        let received = received.lock().unwrap();
        assert_eq!(received.len(), 2);
        assert_eq!(received[0]["type"], "started");
        assert_eq!(received[0]["eventSequence"], 1);
        assert_eq!(received[1]["type"], "failed");
        assert_eq!(received[1]["eventSequence"], 2);
        assert_eq!(received[1]["code"], "device-disappeared");
    }

    #[test]
    fn early_worker_failure_never_emits_started_after_failed() {
        let (sink, received) = event_capture();
        let events = EventEmitter::new("session-b".into(), sink);
        events.failed("conversion-failed");
        assert!(!events.started());

        let received = received.lock().unwrap();
        assert_eq!(received.len(), 1);
        assert_eq!(received[0]["type"], "failed");
        assert_eq!(received[0]["eventSequence"], 1);
    }

    #[test]
    fn audio_glitches_and_rerouting_do_not_end_a_session() {
        let fault = StreamFault::default();
        for kind in [
            cpal::ErrorKind::Xrun,
            cpal::ErrorKind::DeviceChanged,
            cpal::ErrorKind::RealtimeDenied,
        ] {
            fault.record(&cpal::Error::new(kind).to_string());
        }
        fault.record("default output device changed");
        fault.record("Device does not support suspend/resume");
        fault.record("Failed to promote audio thread to real-time priority: denied");
        assert_eq!(fault.code(), None);
    }

    #[test]
    fn a_lost_device_is_reported_even_after_glitches_and_stays_the_first_fault() {
        let fault = StreamFault::default();
        fault.record(&cpal::ErrorKind::Xrun.to_string());
        fault.record("Device disconnected");
        fault.record("something else broke");
        assert_eq!(fault.code(), Some("device-disappeared"));

        let standard = StreamFault::default();
        standard.record(&cpal::ErrorKind::DeviceNotAvailable.to_string());
        assert_eq!(standard.code(), Some("device-disappeared"));
    }

    #[test]
    fn an_unrecognised_stream_error_fails_closed() {
        let fault = StreamFault::default();
        fault.record("Device sample rate changed");
        assert_eq!(fault.code(), Some("capture-failed"));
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

    /// Runs the real engine, without audio devices, on a model made of fixed random numbers.
    #[test]
    fn the_real_engine_loads_a_model_and_converts_audio() {
        let suffix = MODEL_TEST_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "brightdesk-voice-synthetic-{}-{suffix}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        let model = crate::synthetic_model::write_synthetic_model(&root);

        let format = AudioFormat {
            sample_rate: 48_000,
            channels: 1,
        };
        let runtime = RuntimeContext::new(RuntimeConfig {
            backend: RuntimeBackend::RvcCpu,
            backend_auto: false,
            input_format: format,
            output_format: format,
            model_directory: Some(root.display().to_string()),
            ..RuntimeConfig::default()
        })
        .unwrap();
        runtime.load_model(model.display().to_string()).unwrap();
        let frames = runtime.processing_batch_frames().unwrap();
        runtime.start_processing().unwrap();

        let mut spoken = Vec::new();
        let mut converted = Vec::new();
        for sequence in 0..4 {
            let start = sequence as usize * frames;
            let samples: Vec<f32> = (start..start + frames)
                .map(|index| (index as f32 * std::f32::consts::TAU * 220.0 / 48_000.0).sin() * 0.5)
                .collect();
            spoken.extend_from_slice(&samples);
            let output = runtime
                .process(&vocal_types::AudioChunk {
                    format,
                    samples,
                    sequence,
                })
                .unwrap();
            output.validate().unwrap(); // Also rejects samples that are not finite.
            assert_eq!(output.format, format);
            assert_eq!(output.frames(), frames);
            converted.extend(output.samples);
        }
        assert!(converted.iter().any(|sample| sample.abs() > 1e-4));
        assert_ne!(converted, spoken);

        runtime.stop_processing().unwrap();
        runtime.unload_model().unwrap();
        assert!(runtime.processing_batch_frames().is_err());
        fs::remove_dir_all(root).unwrap();
    }

    /// The product's own Start and Stop, with ALSA's virtual devices instead of hardware.
    ///
    /// `scripts/check-virtual-audio.sh` prepares the devices and the model folder.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs the virtual devices from scripts/check-virtual-audio.sh"]
    fn a_session_converts_from_a_virtual_microphone_to_a_virtual_speaker() {
        let root = local_model_directory().expect("the script sets the model folder");
        crate::synthetic_model::write_synthetic_model(&root);
        let speaker = PathBuf::from(env::var("VIRTUAL_SPEAKER_FILE").unwrap());

        let mut host = ConversionHost::default();
        let models = host.list_local_models().unwrap();
        let model_id = models["models"][0]["modelId"].as_str().unwrap();
        let request = |session: &str| {
            json!({
                "sessionId": session,
                "modelId": model_id,
                "inputFormat": { "sampleRateHz": 48_000, "channelCount": 1 },
                "outputFormat": { "sampleRateHz": 48_000, "channelCount": 2 },
                "inputDevice": { "kind": "system-default" },
                "outputDevice": { "kind": "system-default" }
            })
        };
        let heard = || {
            fs::read(&speaker)
                .unwrap_or_default()
                .iter()
                .any(|byte| *byte != 0)
        };

        // The second round proves that the first one released the devices and the model.
        for session in ["first", "second"] {
            let _ = fs::remove_file(&speaker);
            let (sink, events) = event_capture();
            host.start(&request(session), &sink).unwrap();
            assert_eq!(
                host.start(&request("other"), &sink),
                Err("session-already-active")
            );
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
            while !heard() && std::time::Instant::now() < deadline {
                host.release_failed();
                assert!(host.is_active(), "{:?}", events.lock().unwrap());
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            assert!(heard(), "the virtual speaker received only silence");
            host.stop(session, "stopped").unwrap();
            assert!(!host.is_active());
            let types: Vec<_> = events
                .lock()
                .unwrap()
                .iter()
                .map(|event| event["type"].clone())
                .collect();
            assert_eq!(types, ["started", "stopped"]);
        }
    }
}
