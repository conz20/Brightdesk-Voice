use serde_json::{json, Value};
use std::{
    env, fs,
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
        let mut matching = catalogue.entries.iter().filter(|entry| {
            entry.model.id == model_id
                && entry.components.synth.present
                && entry.components.hubert.present
                && entry.components.rmvpe.present
                && Path::new(&entry.path)
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("vfr") || ext.eq_ignore_ascii_case("vfrm")
                    })
        });

        let model_path = matching
            .next()
            .map(|entry| entry.path.clone())
            .ok_or("model-unavailable")?;
        if matching.next().is_some() {
            return Err("model-unavailable");
        }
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
