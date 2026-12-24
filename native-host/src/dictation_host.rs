//! Offline dictation for the native host.
//!
//! The product passes one local folder, through `BRIGHTDESK_VOICE_DICTATION_DIRECTORY`, that
//! holds the Moonshine Voice runtime under `runtime/` and the English streaming model under
//! `model/`. Both are installed with the product. Nothing here downloads, uploads or logs
//! anything: audio stays in bounded memory and transcript text only leaves as protocol events.
//!
//! Every model file is checked against the size and SHA-256 pinned in
//! `data/moonshine-voice-v0.1.6-assets.json` before the runtime is asked to load it. The runtime
//! library is loaded only from inside that folder, by its exact name.

use crate::moonshine::{load_runtime_dependency, MoonshineRecognizer};
use crate::EventSink;
use brightdesk_voice_audio::capture::{CaptureStreamControl, CaptureStreamError};
use brightdesk_voice_audio::cpal_adapter::CpalDeviceSnapshot;
use brightdesk_voice_audio::device::{AudioDeviceId, DeviceSelection};
use brightdesk_voice_audio::dictation::{
    DictationFinalization, DictationSession, DictationSessionError,
};
use brightdesk_voice_audio::worker::RecognitionWorkerBatch;
use brightdesk_voice_core::{
    AudioFormat, Confidence, LanguageSelection, LanguageTag, LocalRecognizer, PcmSampleFormat,
    RecognitionMode, RecognitionRequest, SegmentFinality, TranscriptSegment,
};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const DICTATION_DIRECTORY_ENV: &str = "BRIGHTDESK_VOICE_DICTATION_DIRECTORY";
const ASSET_MANIFEST: &str = include_str!("../../data/moonshine-voice-v0.1.6-assets.json");
const RECOGNIZER_SAMPLE_RATE_HZ: u32 = 16_000;
/// Audio the capture ring can hold between two polls, in seconds of device input.
const RING_SECONDS: u32 = 2;
/// Largest block handed to the recogniser at once, in tenths of a second of device input.
const CHUNK_TENTHS: u32 = 1;
/// Blocks processed per poll, so a long backlog cannot hold up protocol requests.
const MAX_BLOCKS_PER_POLL: usize = 32;
const MAX_MODEL_FILE_BYTES: u64 = 512 * 1024 * 1024;

#[cfg(target_os = "linux")]
const RUNTIME_LIBRARY: Option<&str> = Some("libmoonshine.so");
// Moonshine v0.1.6 has no Intel macOS build, so only the Apple Silicon half of a macOS host
// offers dictation.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const RUNTIME_LIBRARY: Option<&str> = Some("libmoonshine.dylib");
#[cfg(all(windows, target_arch = "x86_64"))]
const RUNTIME_LIBRARY: Option<&str> = Some("moonshine.dll");
#[cfg(not(any(
    target_os = "linux",
    all(target_os = "macos", target_arch = "aarch64"),
    all(windows, target_arch = "x86_64")
)))]
const RUNTIME_LIBRARY: Option<&str> = None;

// Libraries the runtime needs, loaded first from the same folder so the system never searches
// elsewhere for them.
#[cfg(target_os = "linux")]
const COMPANION_LIBRARIES: &[&str] = &["libonnxruntime.so.1"];
// Microsoft's C++ runtime first, then ONNX Runtime, which needs it.
#[cfg(windows)]
const COMPANION_LIBRARIES: &[&str] = &[
    "vcruntime140.dll",
    "vcruntime140_1.dll",
    "msvcp140.dll",
    "msvcp140_1.dll",
    "onnxruntime.dll",
];
#[cfg(not(any(target_os = "linux", windows)))]
const COMPANION_LIBRARIES: &[&str] = &[];

/// One model file and the size and SHA-256 it must have.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PinnedFile {
    name: String,
    size_bytes: u64,
    sha256: [u8; 32],
}

fn parse_sha256(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (index, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(index * 2..index * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

fn pinned_model_files(manifest: &str) -> Result<Vec<PinnedFile>, &'static str> {
    let manifest: Value = serde_json::from_str(manifest).map_err(|_| "model-invalid")?;
    let files = manifest
        .get("model")
        .and_then(|model| model.get("files"))
        .and_then(Value::as_array)
        .ok_or("model-invalid")?;
    let mut pinned = Vec::with_capacity(files.len());
    for file in files {
        let name = file
            .get("name")
            .and_then(Value::as_str)
            .ok_or("model-invalid")?;
        // A pinned name is a single file in the model folder, never a path.
        if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
            return Err("model-invalid");
        }
        let size_bytes = file
            .get("sizeBytes")
            .and_then(Value::as_u64)
            .filter(|size| *size > 0 && *size <= MAX_MODEL_FILE_BYTES)
            .ok_or("model-invalid")?;
        let sha256 = file
            .get("sha256")
            .and_then(Value::as_str)
            .and_then(parse_sha256)
            .ok_or("model-invalid")?;
        pinned.push(PinnedFile {
            name: name.to_owned(),
            size_bytes,
            sha256,
        });
    }
    if pinned.is_empty() {
        return Err("model-invalid");
    }
    Ok(pinned)
}

/// Drops Windows' `\\?\` prefix from a plain drive path such as `\\?\C:\Program Files\...`.
/// `fs::canonicalize` adds it, and the Moonshine and ONNX Runtime file APIs cannot open it.
/// Other paths, including network shares, are returned unchanged.
fn plain_path(path: PathBuf) -> PathBuf {
    if cfg!(windows) {
        if let Some(text) = path.to_str() {
            if let Some(rest) = text.strip_prefix(r"\\?\") {
                let bytes = rest.as_bytes();
                if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == br":\" {
                    return PathBuf::from(rest);
                }
            }
        }
    }
    path
}

/// Resolves `name` inside `folder` and requires a regular file, not a link to somewhere else.
fn regular_file_inside(folder: &Path, name: &str) -> Result<PathBuf, &'static str> {
    let path = folder.join(name);
    let metadata = fs::symlink_metadata(&path).map_err(|_| "model-unavailable")?;
    if !metadata.file_type().is_file() {
        return Err("model-invalid");
    }
    let canonical = fs::canonicalize(&path).map_err(|_| "model-unavailable")?;
    if !canonical.starts_with(folder) {
        return Err("model-invalid");
    }
    Ok(canonical)
}

fn verify_file(path: &Path, expected: &PinnedFile) -> Result<(), &'static str> {
    let mut file = fs::File::open(path).map_err(|_| "model-unavailable")?;
    if file.metadata().map_err(|_| "model-unavailable")?.len() != expected.size_bytes {
        return Err("model-invalid");
    }
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    let mut total = 0u64;
    loop {
        let count = file.read(&mut buffer).map_err(|_| "model-unavailable")?;
        if count == 0 {
            break;
        }
        total += count as u64;
        if total > expected.size_bytes {
            return Err("model-invalid");
        }
        hasher.update(&buffer[..count]);
    }
    if total != expected.size_bytes || hasher.finalize().as_slice() != expected.sha256 {
        return Err("model-invalid");
    }
    Ok(())
}

/// The runtime library and model folder that passed every check.
#[derive(Debug)]
struct AdmittedPack {
    runtime_library: PathBuf,
    companions: Vec<PathBuf>,
    model_directory: PathBuf,
}

fn admit_pack(root: &Path, pinned: &[PinnedFile]) -> Result<AdmittedPack, &'static str> {
    let root = fs::canonicalize(root).map_err(|_| "model-unavailable")?;
    if !root.is_dir() {
        return Err("model-unavailable");
    }
    let runtime_folder = fs::canonicalize(root.join("runtime")).map_err(|_| "model-unavailable")?;
    let model_directory = fs::canonicalize(root.join("model")).map_err(|_| "model-unavailable")?;
    if !runtime_folder.starts_with(&root) || !model_directory.starts_with(&root) {
        return Err("model-invalid");
    }
    let runtime_library =
        regular_file_inside(&runtime_folder, RUNTIME_LIBRARY.ok_or("model-unavailable")?)?;
    let companions = COMPANION_LIBRARIES
        .iter()
        .map(|name| regular_file_inside(&runtime_folder, name))
        .collect::<Result<Vec<_>, _>>()?;
    for expected in pinned {
        let path = regular_file_inside(&model_directory, &expected.name)?;
        verify_file(&path, expected)?;
    }
    Ok(AdmittedPack {
        runtime_library: plain_path(runtime_library),
        companions: companions.into_iter().map(plain_path).collect(),
        model_directory: plain_path(model_directory),
    })
}

/// A loaded recogniser and the libraries it depends on.
struct LoadedRuntime {
    // Fields drop in order: the recogniser releases its native handles before the libraries go.
    recognizer: MoonshineRecognizer,
    _companions: Vec<libloading::Library>,
}

fn load_runtime(pack: &AdmittedPack) -> Result<LoadedRuntime, &'static str> {
    let mut companions = Vec::with_capacity(pack.companions.len());
    for path in &pack.companions {
        companions.push(load_runtime_dependency(path).map_err(|_| "model-invalid")?);
    }
    let recognizer =
        MoonshineRecognizer::load_admitted(&pack.runtime_library, &pack.model_directory)
            .map_err(|_| "model-invalid")?;
    Ok(LoadedRuntime {
        recognizer,
        _companions: companions,
    })
}

/// Moonshine's model is English only; any English region is accepted and recognised as `en`.
fn recognition_language(language_tag: &str) -> Result<LanguageTag, &'static str> {
    let primary = language_tag.split('-').next().unwrap_or_default();
    if !primary.eq_ignore_ascii_case("en") {
        return Err("unsupported-language");
    }
    LanguageTag::parse("en").map_err(|_| "unsupported-language")
}

fn device_selection(device: &Value) -> Result<DeviceSelection, &'static str> {
    match device.get("kind").and_then(Value::as_str) {
        Some("system-default") => Ok(DeviceSelection::SystemDefault),
        Some("explicit") => {
            let id = device
                .get("deviceId")
                .and_then(Value::as_str)
                .ok_or("device-disappeared")?;
            AudioDeviceId::new(id)
                .map(DeviceSelection::Device)
                .map_err(|_| "device-disappeared")
        }
        _ => Err("capture-failed"),
    }
}

fn stream_error_code(error: CaptureStreamError) -> &'static str {
    match error {
        CaptureStreamError::HostUnavailable => "no-input-device",
        CaptureStreamError::DeviceNotAvailable | CaptureStreamError::StreamInvalidated => {
            "device-disappeared"
        }
        CaptureStreamError::PermissionDenied => "permission-denied",
        CaptureStreamError::DeviceBusy => "device-busy",
        CaptureStreamError::UnsupportedConfiguration => "unsupported-device-format",
        CaptureStreamError::ResourceExhausted => "resource-limit",
        // Backend faults and notifications that end a session have no more specific code.
        _ => "capture-failed",
    }
}

fn session_error_code(
    error: DictationSessionError,
    failure: Option<CaptureStreamError>,
) -> &'static str {
    use brightdesk_voice_audio::capture::{CaptureControlError, CaptureOpenError};
    if let Some(failure) = failure {
        return stream_error_code(failure);
    }
    match error {
        DictationSessionError::CaptureOpen(CaptureOpenError::Backend(stream))
        | DictationSessionError::CaptureControl(CaptureControlError::Stream(stream)) => {
            stream_error_code(stream)
        }
        DictationSessionError::Worker(_) => "recognition-failed",
        _ => "capture-failed",
    }
}

/// The parts of a running session the host drives, so tests can run one without a microphone.
trait RunningSession {
    fn process_next(&mut self) -> Result<RecognitionWorkerBatch, DictationSessionError>;
    fn finish(&mut self) -> Result<DictationFinalization, DictationSessionError>;
    fn cancel(&mut self);
    fn capture_failure(&self) -> Option<CaptureStreamError>;
}

impl<S: CaptureStreamControl> RunningSession for DictationSession<S> {
    fn process_next(&mut self) -> Result<RecognitionWorkerBatch, DictationSessionError> {
        DictationSession::process_next(self)
    }

    fn finish(&mut self) -> Result<DictationFinalization, DictationSessionError> {
        DictationSession::finish(self)
    }

    fn cancel(&mut self) {
        DictationSession::cancel(self);
    }

    fn capture_failure(&self) -> Option<CaptureStreamError> {
        self.capture_health().failure_error()
    }
}

struct ActiveDictation {
    session_id: String,
    sequence: u64,
    session: Box<dyn RunningSession>,
}

impl ActiveDictation {
    fn event(&mut self, kind: &str) -> Map<String, Value> {
        self.sequence += 1;
        let mut event = Map::new();
        event.insert("version".to_owned(), json!(1));
        event.insert("sessionId".to_owned(), json!(self.session_id));
        event.insert("eventSequence".to_owned(), json!(self.sequence));
        event.insert("type".to_owned(), json!(kind));
        event
    }

    fn segment_event(&mut self, segment: &TranscriptSegment) -> Value {
        let kind = match segment.finality() {
            SegmentFinality::Final => "final",
            SegmentFinality::Partial => "partial",
        };
        let mut event = self.event(kind);
        event.insert("segmentId".to_owned(), json!(segment.segment_id()));
        event.insert("revision".to_owned(), json!(segment.revision()));
        event.insert("text".to_owned(), json!(segment.text()));
        if let Some(language) = segment.language() {
            event.insert("languageTag".to_owned(), json!(language.as_str()));
        }
        if let Some(start) = segment.start_offset_ms() {
            event.insert("startMs".to_owned(), json!(start));
        }
        if let Some(end) = segment.end_offset_ms() {
            event.insert("endMs".to_owned(), json!(end));
        }
        Value::Object(event)
    }

    fn terminal_event(&mut self, kind: &str, code: Option<&str>) -> Value {
        let mut event = self.event(kind);
        if let Some(code) = code {
            event.insert("code".to_owned(), json!(code));
        }
        Value::Object(event)
    }
}

/// Owns the one dictation session the host allows at a time.
pub(crate) struct DictationHost {
    emit: EventSink,
    directory: Option<PathBuf>,
    runtime: Option<LoadedRuntime>,
    active: Option<ActiveDictation>,
}

impl DictationHost {
    /// Uses the folder the product passed in the host's environment, if any.
    pub(crate) fn from_environment(emit: EventSink) -> Self {
        let directory = env::var_os(DICTATION_DIRECTORY_ENV)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute());
        Self::with_directory(emit, directory)
    }

    pub(crate) fn with_directory(emit: EventSink, directory: Option<PathBuf>) -> Self {
        Self {
            emit,
            directory,
            runtime: None,
            active: None,
        }
    }

    /// Whether this installation carries the dictation runtime and model. Checked without
    /// reading the files; Start checks every file before using it.
    pub(crate) fn available(&self) -> bool {
        let Some(root) = &self.directory else {
            return false;
        };
        let Some(library) = RUNTIME_LIBRARY else {
            return false;
        };
        root.join("runtime").join(library).is_file() && root.join("model").is_dir()
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active.is_some()
    }

    fn recognizer(&mut self) -> Result<&MoonshineRecognizer, &'static str> {
        if self.runtime.is_none() {
            let root = self.directory.as_deref().ok_or("model-unavailable")?;
            let pinned = pinned_model_files(ASSET_MANIFEST)?;
            let pack = admit_pack(root, &pinned)?;
            self.runtime = Some(load_runtime(&pack)?);
        }
        Ok(&self.runtime.as_ref().ok_or("model-unavailable")?.recognizer)
    }

    /// Starts dictation for an already validated V1 start payload.
    pub(crate) fn start(&mut self, payload: &Value) -> Result<Value, &'static str> {
        if self.active.is_some() {
            return Err("session-already-active");
        }
        let session_id = payload
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or("invalid-session")?
            .to_owned();
        let language = recognition_language(
            payload
                .get("languageTag")
                .and_then(Value::as_str)
                .ok_or("unsupported-language")?,
        )?;
        let selection = device_selection(payload.get("device").ok_or("capture-failed")?)?;
        let recognizer = self.recognizer()?;

        let snapshot =
            CpalDeviceSnapshot::enumerate_default_host().map_err(crate::map_device_error)?;
        let config = snapshot
            .input_capture_config(&selection)
            .map_err(crate::map_device_error)?;
        let backend = snapshot
            .capture_backend(&selection)
            .map_err(crate::map_device_error)?;
        let session = open_session(&backend, config, language, recognizer)?;
        Ok(self.begin(session_id, session))
    }

    fn begin(&mut self, session_id: String, session: Box<dyn RunningSession>) -> Value {
        let mut active = ActiveDictation {
            session_id,
            sequence: 0,
            session,
        };
        let mut started = active.event("started");
        started.insert("recognitionMode".to_owned(), json!("streaming"));
        (self.emit)(Value::Object(started));
        self.active = Some(active);
        json!({ "accepted": true })
    }

    /// Hands queued audio to the recogniser and sends any transcript it returns. A failed
    /// microphone or recogniser ends the session with one `failed` event.
    pub(crate) fn poll(&mut self) {
        let Some(active) = self.active.as_mut() else {
            return;
        };
        let mut failure = None;
        for _ in 0..MAX_BLOCKS_PER_POLL {
            match active.session.process_next() {
                Ok(batch) => {
                    for segment in batch.segments() {
                        let event = active.segment_event(segment);
                        (self.emit)(event);
                    }
                    if batch.input_samples() == 0 {
                        break;
                    }
                }
                Err(error) => {
                    failure = Some(session_error_code(error, active.session.capture_failure()));
                    break;
                }
            }
        }
        if let Some(code) = failure {
            active.session.cancel();
            let event = active.terminal_event("failed", Some(code));
            (self.emit)(event);
            self.active = None;
        }
    }

    /// Ends the session. Stop sends the remaining final text before `stopped`; cancel discards it.
    pub(crate) fn stop(&mut self, session_id: &str, cancel: bool) -> Result<Value, &'static str> {
        if self
            .active
            .as_ref()
            .map(|active| active.session_id.as_str())
            != Some(session_id)
        {
            return Err("invalid-session");
        }
        // Finishing drains the audio still queued at Stop, so none of it is lost.
        let Some(mut active) = self.active.take() else {
            return Err("invalid-session");
        };
        if cancel {
            active.session.cancel();
            let event = active.terminal_event("cancelled", None);
            (self.emit)(event);
            return Ok(json!({ "accepted": true }));
        }
        match active.session.finish() {
            Ok(finalization) => {
                for segment in finalization.segments() {
                    let event = active.segment_event(segment);
                    (self.emit)(event);
                }
                let event = active.terminal_event("stopped", None);
                (self.emit)(event);
                Ok(json!({ "accepted": true }))
            }
            Err(error) => {
                let code = session_error_code(error, active.session.capture_failure());
                active.session.cancel();
                let event = active.terminal_event("failed", Some(code));
                (self.emit)(event);
                Ok(json!({ "accepted": true }))
            }
        }
    }
}

fn open_session<B>(
    backend: &B,
    config: brightdesk_voice_audio::capture::CaptureConfig,
    language: LanguageTag,
    recognizer: &(impl LocalRecognizer + ?Sized),
) -> Result<Box<dyn RunningSession>, &'static str>
where
    B: brightdesk_voice_audio::capture::CaptureBackend,
    B::Stream: 'static,
{
    let format = AudioFormat::new(RECOGNIZER_SAMPLE_RATE_HZ, 1, PcmSampleFormat::F32)
        .map_err(|_| "recognition-failed")?;
    let request = RecognitionRequest::new(
        format,
        RecognitionMode::Streaming,
        LanguageSelection::Selected(language),
        Confidence::ZERO,
        false,
    );
    let rate = config.sample_rate_hz.max(1);
    let ring = (rate * RING_SECONDS) as usize;
    let chunk = ((rate * CHUNK_TENTHS) / 10).max(1) as usize;
    let mut session = DictationSession::open(backend, config, ring, request, recognizer, chunk)
        .map_err(|error| session_error_code(error, None))?;
    session
        .start()
        .map_err(|error| session_error_code(error, None))?;
    Ok(Box::new(session))
}

#[cfg(test)]
mod tests {
    use super::*;
    use brightdesk_voice_audio::capture::{
        CaptureBackend, CaptureConfig, CaptureHealth, InputSampleFormat,
    };
    use brightdesk_voice_audio::spsc::SpscProducer;
    use brightdesk_voice_core::recognizer_backend::RecognizerBackend;
    use brightdesk_voice_core::{
        AudioChunk, LocalRecognitionSession, RecognitionError, RecognizerCapabilities,
    };
    use std::sync::{Arc, Mutex};

    struct FixtureStream;

    impl CaptureStreamControl for FixtureStream {
        fn play(&self) -> Result<(), CaptureStreamError> {
            Ok(())
        }

        fn pause(&self) -> Result<(), CaptureStreamError> {
            Ok(())
        }
    }

    #[derive(Default, Clone)]
    struct FixtureBackend {
        producer: Arc<Mutex<Option<SpscProducer>>>,
        health: Arc<Mutex<Option<Arc<CaptureHealth>>>>,
    }

    impl FixtureBackend {
        fn push(&self, samples: &[f32]) {
            self.producer
                .lock()
                .unwrap()
                .as_mut()
                .expect("the stream is open")
                .try_push(samples)
                .unwrap();
        }
    }

    impl CaptureBackend for FixtureBackend {
        type Stream = FixtureStream;

        fn build_input_stream(
            &self,
            _config: CaptureConfig,
            producer: SpscProducer,
            health: Arc<CaptureHealth>,
        ) -> Result<Self::Stream, CaptureStreamError> {
            *self.producer.lock().unwrap() = Some(producer);
            *self.health.lock().unwrap() = Some(health);
            Ok(FixtureStream)
        }
    }

    /// Says "hello" as a revisable partial for each block, and commits it on finish.
    struct ScriptedRecognizer {
        capabilities: RecognizerCapabilities,
    }

    impl ScriptedRecognizer {
        fn new() -> Self {
            Self {
                capabilities: RecognizerCapabilities::new(
                    "scripted",
                    "1",
                    vec![LanguageTag::parse("en").unwrap()],
                    vec![RecognitionMode::Streaming],
                    vec![PcmSampleFormat::F32],
                    vec![RECOGNIZER_SAMPLE_RATE_HZ],
                    vec![1],
                    false,
                    false,
                    true,
                )
                .unwrap(),
            }
        }
    }

    struct ScriptedSession {
        revision: u32,
    }

    impl LocalRecognitionSession for ScriptedSession {
        fn push_audio(
            &mut self,
            _chunk: AudioChunk<'_>,
        ) -> Result<Vec<TranscriptSegment>, RecognitionError> {
            self.revision += 1;
            Ok(vec![TranscriptSegment::try_new_with_identity(
                u64::from(self.revision),
                "line-1",
                self.revision,
                "hello",
                Some(LanguageTag::parse("en").unwrap()),
                SegmentFinality::Partial,
                Some(0),
                Some(500),
            )?])
        }

        fn finish(&mut self) -> Result<Vec<TranscriptSegment>, RecognitionError> {
            Ok(vec![TranscriptSegment::try_new_with_identity(
                u64::from(self.revision + 1),
                "line-1",
                self.revision + 1,
                "hello there",
                Some(LanguageTag::parse("en").unwrap()),
                SegmentFinality::Final,
                Some(0),
                Some(900),
            )?])
        }

        fn cancel(&mut self) {}
    }

    impl RecognizerBackend for ScriptedRecognizer {
        fn capabilities(&self) -> &RecognizerCapabilities {
            &self.capabilities
        }

        fn create_session(
            &self,
            _request: RecognitionRequest,
        ) -> Result<Box<dyn LocalRecognitionSession>, RecognitionError> {
            Ok(Box::new(ScriptedSession { revision: 0 }))
        }
    }

    fn recording_host() -> (DictationHost, Arc<Mutex<Vec<Value>>>) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink_events = Arc::clone(&events);
        let sink: EventSink = Arc::new(move |event| sink_events.lock().unwrap().push(event));
        (DictationHost::with_directory(sink, None), events)
    }

    fn config(sample_rate_hz: u32) -> CaptureConfig {
        CaptureConfig {
            sample_rate_hz,
            channel_count: 1,
            sample_format: InputSampleFormat::F32,
        }
    }

    fn running(host: &mut DictationHost, backend: &FixtureBackend, rate: u32) {
        let session = open_session(
            backend,
            config(rate),
            LanguageTag::parse("en").unwrap(),
            &ScriptedRecognizer::new(),
        )
        .unwrap();
        host.begin("session-1".to_owned(), session);
    }

    /// Keeps every sample the session hands to the recogniser.
    struct CapturingRecognizer {
        capabilities: RecognizerCapabilities,
        received: Arc<Mutex<Vec<f32>>>,
    }

    struct CapturingSession {
        received: Arc<Mutex<Vec<f32>>>,
    }

    impl LocalRecognitionSession for CapturingSession {
        fn push_audio(
            &mut self,
            chunk: AudioChunk<'_>,
        ) -> Result<Vec<TranscriptSegment>, RecognitionError> {
            if let brightdesk_voice_core::PcmSamples::F32(samples) = chunk.samples() {
                self.received.lock().unwrap().extend_from_slice(samples);
            }
            Ok(Vec::new())
        }

        fn finish(&mut self) -> Result<Vec<TranscriptSegment>, RecognitionError> {
            Ok(Vec::new())
        }

        fn cancel(&mut self) {}
    }

    impl RecognizerBackend for CapturingRecognizer {
        fn capabilities(&self) -> &RecognizerCapabilities {
            &self.capabilities
        }

        fn create_session(
            &self,
            _request: RecognitionRequest,
        ) -> Result<Box<dyn LocalRecognitionSession>, RecognitionError> {
            Ok(Box::new(CapturingSession {
                received: Arc::clone(&self.received),
            }))
        }
    }

    #[test]
    fn a_22050_hz_source_reaches_the_recogniser_as_16_khz_audio_at_the_same_level() {
        let received = Arc::new(Mutex::new(Vec::new()));
        let recognizer = CapturingRecognizer {
            capabilities: ScriptedRecognizer::new().capabilities,
            received: Arc::clone(&received),
        };
        let (mut host, _events) = recording_host();
        let backend = FixtureBackend::default();
        let rate = 22_050;
        let session = open_session(
            &backend,
            config(rate),
            LanguageTag::parse("en").unwrap(),
            &recognizer,
        )
        .unwrap();
        host.begin("session-1".to_owned(), session);
        let tone: Vec<f32> = (0..rate * 2)
            .map(|index| 0.5 * (std::f32::consts::TAU * 440.0 * index as f32 / rate as f32).sin())
            .collect();
        for chunk in tone.chunks(rate as usize / 10) {
            backend.push(chunk);
            host.poll();
        }
        host.stop("session-1", false).unwrap();

        let received = received.lock().unwrap();
        println!(
            "received {} samples for 2 s of 22,050 Hz audio",
            received.len()
        );
        assert!(
            (31_000..=33_000).contains(&received.len()),
            "about 32,000 samples, got {}",
            received.len()
        );
        // Skip the resampler's settling time, then compare the level with the 0.5 sine's.
        let steady = &received[1_000..received.len() - 1_000];
        let rms =
            (steady.iter().map(|sample| sample * sample).sum::<f32>() / steady.len() as f32).sqrt();
        println!("steady RMS {rms:.3} (0.354 expected)");
        assert!((0.32..=0.39).contains(&rms), "RMS {rms}");
    }

    #[test]
    fn stop_sends_partials_then_the_final_text_then_stopped() {
        let (mut host, events) = recording_host();
        let backend = FixtureBackend::default();
        running(&mut host, &backend, 48_000);
        backend.push(&vec![0.0; 4_800]);
        host.poll();
        assert_eq!(
            host.stop("session-1", false).unwrap(),
            json!({ "accepted": true })
        );
        assert!(!host.is_active());

        let events = events.lock().unwrap();
        let kinds: Vec<_> = events
            .iter()
            .map(|event| event["type"].as_str().unwrap())
            .collect();
        assert_eq!(kinds.first(), Some(&"started"));
        assert_eq!(kinds.last(), Some(&"stopped"));
        assert!(kinds.contains(&"partial"));
        assert_eq!(kinds.iter().filter(|kind| **kind == "final").count(), 1);
        assert_eq!(events[0]["recognitionMode"], "streaming");
        let sequences: Vec<_> = events
            .iter()
            .map(|event| event["eventSequence"].as_u64().unwrap())
            .collect();
        assert!(
            sequences.windows(2).all(|pair| pair[1] > pair[0]),
            "{sequences:?}"
        );
        let final_event = events
            .iter()
            .find(|event| event["type"] == "final")
            .unwrap();
        assert_eq!(final_event["text"], "hello there");
        assert_eq!(final_event["segmentId"], "line-1");
        assert_eq!(final_event["languageTag"], "en");
        assert_eq!(final_event["endMs"], 900);
        let last_partial = events
            .iter()
            .rfind(|event| event["type"] == "partial")
            .unwrap();
        assert!(final_event["revision"].as_u64() > last_partial["revision"].as_u64());
    }

    #[test]
    fn audio_still_queued_at_stop_is_recognised_before_the_final_text() {
        let (mut host, events) = recording_host();
        let backend = FixtureBackend::default();
        running(&mut host, &backend, 16_000);
        backend.push(&vec![0.0; 1_600]);
        host.stop("session-1", false).unwrap();
        let events = events.lock().unwrap();
        let kinds: Vec<_> = events
            .iter()
            .map(|event| event["type"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["started", "partial", "final", "stopped"]);
    }

    #[test]
    fn cancel_discards_the_transcript() {
        let (mut host, events) = recording_host();
        let backend = FixtureBackend::default();
        running(&mut host, &backend, 16_000);
        backend.push(&vec![0.0; 1_600]);
        host.stop("session-1", true).unwrap();
        let events = events.lock().unwrap();
        let kinds: Vec<_> = events
            .iter()
            .map(|event| event["type"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["started", "cancelled"]);
    }

    #[test]
    fn one_session_at_a_time_and_only_the_running_one_can_be_stopped() {
        let (mut host, _events) = recording_host();
        let backend = FixtureBackend::default();
        running(&mut host, &backend, 16_000);
        let payload = json!({"sessionId": "session-2", "languageTag": "en-AU", "device": {"kind": "system-default"}});
        assert_eq!(host.start(&payload), Err("session-already-active"));
        assert_eq!(host.stop("session-2", false), Err("invalid-session"));
        assert!(host.is_active());
        host.stop("session-1", true).unwrap();
        assert_eq!(host.stop("session-1", true), Err("invalid-session"));
    }

    #[test]
    fn a_lost_microphone_ends_the_session_with_one_failed_event() {
        let (mut host, events) = recording_host();
        let backend = FixtureBackend::default();
        running(&mut host, &backend, 16_000);
        let health = backend.health.lock().unwrap().clone().unwrap();
        health.report_stream_error(CaptureStreamError::DeviceNotAvailable);
        host.poll();
        assert!(!host.is_active());
        let events = events.lock().unwrap();
        let last = events.last().unwrap();
        assert_eq!(last["type"], "failed");
        assert_eq!(last["code"], "device-disappeared");
        assert_eq!(
            events
                .iter()
                .filter(|event| event["type"] == "failed")
                .count(),
            1
        );
    }

    #[test]
    fn without_the_installed_folder_start_reports_the_model_unavailable() {
        let (mut host, events) = recording_host();
        assert!(!host.available());
        let payload = json!({"sessionId": "session-1", "languageTag": "en-AU", "device": {"kind": "system-default"}});
        assert_eq!(host.start(&payload), Err("model-unavailable"));
        assert!(events.lock().unwrap().is_empty());
    }

    #[test]
    fn only_english_is_offered_by_this_model() {
        assert!(recognition_language("en-AU").is_ok());
        assert!(recognition_language("EN").is_ok());
        assert_eq!(recognition_language("fr-FR"), Err("unsupported-language"));
        assert_eq!(recognition_language("eng"), Err("unsupported-language"));
        let (mut host, _events) = recording_host();
        let payload = json!({"sessionId": "session-1", "languageTag": "de", "device": {"kind": "system-default"}});
        assert_eq!(host.start(&payload), Err("unsupported-language"));
    }

    #[test]
    fn the_shipped_manifest_pins_all_eight_model_files() {
        let pinned = pinned_model_files(ASSET_MANIFEST).unwrap();
        assert_eq!(pinned.len(), 8);
        let total: u64 = pinned.iter().map(|file| file.size_bytes).sum();
        assert_eq!(total, 45_398_523);
        assert!(pinned.iter().any(|file| file.name == "encoder.ort"));
    }

    fn scratch(name: &str) -> PathBuf {
        let path = env::temp_dir().join(format!("bd-dictation-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("model")).unwrap();
        fs::create_dir_all(path.join("runtime")).unwrap();
        if let Some(library) = RUNTIME_LIBRARY {
            fs::write(
                path.join("runtime").join(library),
                b"not loaded by this test",
            )
            .unwrap();
        }
        for companion in COMPANION_LIBRARIES {
            fs::write(
                path.join("runtime").join(companion),
                b"not loaded by this test",
            )
            .unwrap();
        }
        path
    }

    fn pin(name: &str, bytes: &[u8]) -> PinnedFile {
        PinnedFile {
            name: name.to_owned(),
            size_bytes: bytes.len() as u64,
            sha256: Sha256::digest(bytes).into(),
        }
    }

    #[test]
    fn a_model_file_that_differs_from_its_pinned_hash_is_refused() {
        let root = scratch("hash");
        fs::write(root.join("model").join("encoder.ort"), b"genuine").unwrap();
        assert!(admit_pack(&root, &[pin("encoder.ort", b"genuine")]).is_ok());
        fs::write(root.join("model").join("encoder.ort"), b"altered").unwrap();
        assert_eq!(
            admit_pack(&root, &[pin("encoder.ort", b"genuine")]).unwrap_err(),
            "model-invalid"
        );
        fs::write(root.join("model").join("encoder.ort"), b"genuine plus").unwrap();
        assert_eq!(
            admit_pack(&root, &[pin("encoder.ort", b"genuine")]).unwrap_err(),
            "model-invalid"
        );
        fs::remove_file(root.join("model").join("encoder.ort")).unwrap();
        assert_eq!(
            admit_pack(&root, &[pin("encoder.ort", b"genuine")]).unwrap_err(),
            "model-unavailable"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_model_file_linked_from_outside_the_folder_is_refused() {
        let root = scratch("link");
        let outside = root.with_extension("outside");
        fs::write(&outside, b"genuine").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("model").join("encoder.ort")).unwrap();
        assert_eq!(
            admit_pack(&root, &[pin("encoder.ort", b"genuine")]).unwrap_err(),
            "model-invalid"
        );
        fs::remove_dir_all(&root).unwrap();
        fs::remove_file(&outside).unwrap();
    }

    #[test]
    fn capabilities_report_dictation_only_when_the_folder_is_installed() {
        let root = scratch("available");
        let sink: EventSink = Arc::new(|_event| {});
        assert_eq!(
            DictationHost::with_directory(Arc::clone(&sink), Some(root.clone())).available(),
            RUNTIME_LIBRARY.is_some()
        );
        assert!(!DictationHost::with_directory(sink, Some(root.join("missing"))).available());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn manifest_entries_with_paths_or_bad_hashes_are_rejected() {
        let entry = |name: &str, sha: &str| {
            format!(
                r#"{{"model":{{"files":[{{"name":"{name}","sizeBytes":7,"sha256":"{sha}"}}]}}}}"#
            )
        };
        let good = "ab".repeat(32);
        assert!(pinned_model_files(&entry("encoder.ort", &good)).is_ok());
        assert_eq!(
            pinned_model_files(&entry("../encoder.ort", &good)),
            Err("model-invalid")
        );
        assert_eq!(
            pinned_model_files(&entry("encoder.ort", "abc")),
            Err("model-invalid")
        );
        assert_eq!(
            pinned_model_files(r#"{"model":{"files":[]}}"#),
            Err("model-invalid")
        );
    }

    /// Reads a PCM WAV file (16-bit integer or 32-bit float, any channel count) as mono samples.
    fn read_wav(path: &Path) -> (u32, Vec<f32>) {
        let bytes = fs::read(path).expect("the speech file can be read");
        assert!(
            bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
            "a WAV file"
        );
        let (mut format, mut channels, mut rate, mut bits, mut data) =
            (0u16, 0u16, 0u32, 0u16, None);
        let mut at = 12;
        while at + 8 <= bytes.len() {
            let id = &bytes[at..at + 4];
            let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
            let body = &bytes[at + 8..(at + 8 + size).min(bytes.len())];
            match id {
                b"fmt " => {
                    format = u16::from_le_bytes([body[0], body[1]]);
                    channels = u16::from_le_bytes([body[2], body[3]]);
                    rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
                    bits = u16::from_le_bytes([body[14], body[15]]);
                    if format == 0xFFFE {
                        // WAVE_FORMAT_EXTENSIBLE carries the real format in its sub-format GUID.
                        format = u16::from_le_bytes([body[24], body[25]]);
                    }
                }
                b"data" => data = Some(body),
                _ => {}
            }
            at += 8 + size + (size & 1);
        }
        let data = data.expect("a data chunk");
        let channels = usize::from(channels.max(1));
        let frames: Vec<f32> = match (format, bits) {
            (1, 16) => data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32_768.0)
                .collect(),
            (3, 32) => data
                .as_chunks::<4>()
                .0
                .iter()
                .map(|quad| f32::from_le_bytes(*quad))
                .collect(),
            other => panic!("unsupported WAV format {other:?}"),
        };
        let mono = frames
            .chunks_exact(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect();
        (rate, mono)
    }

    fn words(text: &str) -> Vec<String> {
        text.to_lowercase()
            .split(|c: char| !(c.is_ascii_alphabetic() || c == '\''))
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// Runs only when CI points it at a staged dictation pack and a synthetic speech file; it
    /// loads the real runtime and model through the same checks as Start.
    #[test]
    fn the_installed_model_writes_down_synthetic_speech() {
        let Some(pack) = env::var_os("BRIGHTDESK_DICTATION_SPEECH_PACK") else {
            eprintln!("skipped: BRIGHTDESK_DICTATION_SPEECH_PACK is not set");
            return;
        };
        let speech =
            env::var_os("BRIGHTDESK_DICTATION_SPEECH_WAV").expect("the speech file is named");
        let expected =
            env::var("BRIGHTDESK_DICTATION_SPEECH_TEXT").expect("the spoken sentence is named");

        let pinned = pinned_model_files(ASSET_MANIFEST).unwrap();
        let admitted =
            admit_pack(Path::new(&pack), &pinned).expect("the staged pack passes its checks");
        for library in admitted
            .companions
            .iter()
            .chain([&admitted.runtime_library])
        {
            println!(
                "Library {}: {}",
                library.display(),
                crate::moonshine::describe_library_load(library)
            );
        }
        let runtime = load_runtime(&admitted).expect("the staged runtime loads");
        let (rate, samples) = read_wav(Path::new(&speech));

        let (mut host, events) = recording_host();
        let backend = FixtureBackend::default();
        let session = open_session(
            &backend,
            config(rate),
            LanguageTag::parse("en").unwrap(),
            &runtime.recognizer,
        )
        .unwrap();
        host.begin("speech-1".to_owned(), session);
        let block = (rate / 10).max(1) as usize;
        // A second of quiet either side, as a microphone would hear before and after speech.
        let silence = vec![0.0; rate as usize];
        println!(
            "Speech: {} samples at {rate} Hz, peak {:.2}",
            samples.len(),
            samples
                .iter()
                .fold(0.0f32, |peak, sample| peak.max(sample.abs()))
        );
        for chunk in silence
            .chunks(block)
            .chain(samples.chunks(block))
            .chain(silence.chunks(block))
        {
            // Delivered at the pace a microphone would deliver it.
            std::thread::sleep(std::time::Duration::from_millis(100));
            backend.push(chunk);
            host.poll();
        }
        host.stop("speech-1", false).unwrap();

        let events = events.lock().unwrap();
        for event in events.iter() {
            println!(
                "Event: {} {}",
                event["type"],
                event.get("text").unwrap_or(&Value::Null)
            );
        }
        let partials = events
            .iter()
            .filter(|event| event["type"] == "partial")
            .count();
        let transcript = events
            .iter()
            .filter(|event| event["type"] == "final")
            .map(|event| event["text"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(events.last().unwrap()["type"], "stopped");

        let mut heard = words(&transcript);
        let wanted = words(&expected);
        let found = wanted
            .iter()
            .filter(|word| {
                heard
                    .iter()
                    .position(|candidate| candidate == *word)
                    .map(|index| heard.remove(index))
                    .is_some()
            })
            .count();
        let share = found as f64 / wanted.len() as f64;
        println!("Partial updates: {partials}");
        println!("Expected:   {expected}");
        println!("Transcript: {transcript}");
        println!("Word match: {:.0}%", share * 100.0);
        assert!(
            share >= 0.6,
            "only {:.0}% of the spoken words were written down",
            share * 100.0
        );
    }
}
