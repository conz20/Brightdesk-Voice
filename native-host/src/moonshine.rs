//! Isolated Moonshine Voice v0.1.6 streaming C-API adapter.
#![allow(dead_code)] // Keeps the complete pinned C ABI, including fields Brightdesk does not read.
//!
//! The dictation host loads this adapter only after it has checked every model
//! file against the sizes and SHA-256 hashes pinned in the asset manifest, and
//! only from the runtime folder installed with the product. No downloader,
//! network client, document context, or audio persistence exists here.
//!
//! ABI declarations are pinned to upstream revision
//! d8d8fa29d05ca67441a7719e70099f9f48917a93 (Moonshine Voice v0.1.6).

use brightdesk_voice_core::recognizer_backend::RecognizerBackend;
use brightdesk_voice_core::streaming_transcript::{
    StreamingLineUpdate, StreamingTranscriptMapper, MAX_STREAMING_LINE_TEXT_BYTES,
    MAX_STREAMING_TRANSCRIPT_LINES,
};
use brightdesk_voice_core::{
    AudioChunk, LanguageSelection, LanguageTag, LocalRecognitionSession, PcmSampleFormat,
    RecognitionError, RecognitionMode, RecognitionRequest, RecognizerCapabilities,
    TranscriptSegment,
};
use libloading::Library;
use std::ffi::{c_char, c_void, CString};
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use std::slice;
use std::sync::{Arc, Mutex};

const MOONSHINE_HEADER_VERSION: i32 = 30_000;
const MOONSHINE_MODEL_ARCH_TINY_STREAMING: u32 = 2;
const MOONSHINE_SAMPLE_RATE_HZ: i32 = 16_000;
const MAX_LIBRARY_PATH_BYTES: usize = 4_096;
const MAX_MODEL_PATH_BYTES: usize = 4_096;
const MAX_TRANSCRIPT_LINES: usize = MAX_STREAMING_TRANSCRIPT_LINES;
const MODEL_FILES: &[&str] = &[
    "encoder.ort",
    "adapter.ort",
    "cross_kv.ort",
    "decoder_kv.ort",
    "streaming_config.json",
    "tokenizer.bin",
];

type GetVersion = unsafe extern "C" fn() -> i32;
type LoadTranscriberFromFiles =
    unsafe extern "C" fn(*const c_char, u32, *const MoonshineOption, u64, i32) -> i32;
type FreeTranscriber = unsafe extern "C" fn(i32);
type CreateStream = unsafe extern "C" fn(i32, u32) -> i32;
type FreeStream = unsafe extern "C" fn(i32, i32) -> i32;
type StartStream = unsafe extern "C" fn(i32, i32) -> i32;
type StopStream = unsafe extern "C" fn(i32, i32) -> i32;
type AddAudioToStream = unsafe extern "C" fn(i32, i32, *const f32, u64, i32, u32) -> i32;
type TranscribeStream = unsafe extern "C" fn(i32, i32, u32, *mut *mut MoonshineTranscript) -> i32;

#[repr(C)]
#[allow(dead_code)] // Exact pinned C ABI layout; options are not enabled by Brightdesk.
struct MoonshineOption {
    name: *const c_char,
    value: *const c_char,
}

#[repr(C)]
#[allow(dead_code)] // Preserve the complete upstream C struct layout.
struct MoonshineTranscriptLine {
    text: *const c_char,
    audio_data: *const f32,
    audio_data_count: usize,
    start_time: f32,
    duration: f32,
    id: u64,
    is_complete: i8,
    is_updated: i8,
    is_new: i8,
    has_text_changed: i8,
    have_speakers_changed: i8,
    speaker_spans: *const c_void,
    speaker_span_count: u64,
    last_transcription_latency_ms: u32,
    words: *const c_void,
    word_count: u64,
}

#[repr(C)]
struct MoonshineTranscript {
    lines: *const MoonshineTranscriptLine,
    line_count: u64,
}

struct MoonshineApi {
    // Keep the library alive for every function pointer and native handle.
    _library: Library,
    load_transcriber_from_files: LoadTranscriberFromFiles,
    free_transcriber: FreeTranscriber,
    create_stream: CreateStream,
    free_stream: FreeStream,
    start_stream: StartStream,
    stop_stream: StopStream,
    add_audio_to_stream: AddAudioToStream,
    transcribe_stream: TranscribeStream,
}

impl MoonshineApi {
    fn load(path: &Path) -> Result<Self, RecognitionError> {
        if !path.is_absolute() || path.as_os_str().len() > MAX_LIBRARY_PATH_BYTES {
            return Err(RecognitionError::ModelResourceMissing);
        }
        let path_metadata =
            fs::symlink_metadata(path).map_err(|_| RecognitionError::ModelResourceMissing)?;
        if !path_metadata.file_type().is_file() || path_metadata.len() == 0 {
            return Err(RecognitionError::ModelResourceCorrupt);
        }
        let canonical =
            fs::canonicalize(path).map_err(|_| RecognitionError::ModelResourceMissing)?;
        let canonical_text = canonical
            .to_str()
            .ok_or(RecognitionError::ModelResourceCorrupt)?;
        let _ = CString::new(canonical_text).map_err(|_| RecognitionError::ModelResourceCorrupt)?;

        // SAFETY: the caller supplies an app-managed absolute library path.
        // The Library is retained in this struct for at least as long as every
        // copied function pointer and native transcriber/stream handle.
        let library =
            unsafe { Library::new(&canonical) }.map_err(|_| RecognitionError::ModelLoadFailed)?;

        // SAFETY: each requested symbol name and signature is copied from the
        // pinned v0.1.6 C header. Symbols are copied as function pointers while
        // the Library remains owned by this struct.
        unsafe fn symbol<T: Copy>(
            library: &Library,
            name: &'static [u8],
        ) -> Result<T, RecognitionError> {
            // SAFETY: caller supplies a NUL-terminated symbol name and a C ABI
            // function-pointer type matching the pinned upstream header.
            let symbol =
                unsafe { library.get::<T>(name) }.map_err(|_| RecognitionError::ModelLoadFailed)?;
            Ok(*symbol)
        }

        // SAFETY: exact symbol declarations are pinned to the upstream header.
        let get_version = unsafe { symbol::<GetVersion>(&library, b"moonshine_get_version\0")? };
        // The header documents this version as MAJOR * 10000 + MINOR * 100 + PATCH.
        // Older runtimes must not be loaded against the v3.0.0 ABI contract.
        // Newer runtimes are asked to emulate the pinned header version below.
        // SAFETY: the resolved symbol is the zero-argument i32 function declared by the header.
        if !is_compatible_library_version(unsafe { get_version() }) {
            return Err(RecognitionError::ModelLoadFailed);
        }

        let load_transcriber_from_files = unsafe {
            symbol::<LoadTranscriberFromFiles>(
                &library,
                b"moonshine_load_transcriber_from_files\0",
            )?
        };
        let free_transcriber =
            unsafe { symbol::<FreeTranscriber>(&library, b"moonshine_free_transcriber\0")? };
        let create_stream =
            unsafe { symbol::<CreateStream>(&library, b"moonshine_create_stream\0")? };
        let free_stream = unsafe { symbol::<FreeStream>(&library, b"moonshine_free_stream\0")? };
        let start_stream = unsafe { symbol::<StartStream>(&library, b"moonshine_start_stream\0")? };
        let stop_stream = unsafe { symbol::<StopStream>(&library, b"moonshine_stop_stream\0")? };
        let add_audio_to_stream = unsafe {
            symbol::<AddAudioToStream>(&library, b"moonshine_transcribe_add_audio_to_stream\0")?
        };
        let transcribe_stream =
            unsafe { symbol::<TranscribeStream>(&library, b"moonshine_transcribe_stream\0")? };

        Ok(Self {
            _library: library,
            load_transcriber_from_files,
            free_transcriber,
            create_stream,
            free_stream,
            start_stream,
            stop_stream,
            add_audio_to_stream,
            transcribe_stream,
        })
    }
}

fn is_compatible_library_version(version: i32) -> bool {
    version >= MOONSHINE_HEADER_VERSION
}

struct SharedTranscriber {
    api: MoonshineApi,
    handle: i32,
    stream_active: bool,
}

impl Drop for SharedTranscriber {
    fn drop(&mut self) {
        // SAFETY: this handle was returned by this API instance and is freed
        // exactly once. Every live stream is released by its owning session.
        unsafe { (self.api.free_transcriber)(self.handle) };
    }
}

/// Loads a library the runtime depends on from the checked runtime folder, before the
/// runtime itself, so the system never searches anywhere else for it.
pub(crate) fn load_runtime_dependency(path: &Path) -> Result<Library, RecognitionError> {
    // SAFETY: the caller passes a regular file inside the product's own runtime folder. Loading
    // it runs only its initialisers; no symbol from it is called here.
    unsafe { Library::new(path) }.map_err(|_| RecognitionError::ModelLoadFailed)
}

/// Test-only: the operating system's own words when `path` cannot be loaded as a library.
#[cfg(test)]
pub(crate) fn describe_library_load(path: &Path) -> String {
    // SAFETY: a diagnostic in tests only, on a file the test has already checked; no symbol is called.
    match unsafe { Library::new(path) } {
        Ok(_) => "loads".to_owned(),
        Err(error) => error.to_string(),
    }
}

/// One reusable local Moonshine model. It permits one active stream at a time.
pub(crate) struct MoonshineRecognizer {
    shared: Arc<Mutex<SharedTranscriber>>,
    capabilities: RecognizerCapabilities,
}

impl MoonshineRecognizer {
    /// Loads a locally admitted Moonshine streaming pack.
    ///
    /// This is deliberately crate-private: only the native host's future
    /// signed-manifest admission path may call it. The current research
    /// candidate manifest is unsigned and contains no model artifacts, so
    /// there is no production caller yet.
    pub(crate) fn load_admitted(
        library_path: &Path,
        model_directory: &Path,
    ) -> Result<Self, RecognitionError> {
        let model_directory = validate_streaming_model_directory(model_directory)?;
        let model_text = model_directory
            .to_str()
            .ok_or(RecognitionError::ModelResourceCorrupt)?;
        if model_text.len() > MAX_MODEL_PATH_BYTES {
            return Err(RecognitionError::ModelResourceCorrupt);
        }
        let model_path =
            CString::new(model_text).map_err(|_| RecognitionError::ModelResourceCorrupt)?;

        let language = LanguageTag::parse("en").map_err(|_| RecognitionError::ModelLoadFailed)?;
        let capabilities = RecognizerCapabilities::new(
            "moonshine-voice-streaming-tiny",
            "0.1.6+d8d8fa29d05ca67441a7719e70099f9f48917a93",
            vec![language],
            vec![RecognitionMode::Streaming],
            vec![PcmSampleFormat::F32],
            vec![MOONSHINE_SAMPLE_RATE_HZ as u32],
            vec![1],
            false,
            false,
            true,
        )?;

        let api = MoonshineApi::load(library_path)?;
        // SAFETY: the model directory has been canonicalized and checked for
        // required regular files. The runtime owns the returned handle; the
        // shared state below keeps the dynamic library loaded until it is freed.
        let handle = unsafe {
            (api.load_transcriber_from_files)(
                model_path.as_ptr(),
                MOONSHINE_MODEL_ARCH_TINY_STREAMING,
                ptr::null(),
                0,
                MOONSHINE_HEADER_VERSION,
            )
        };
        if handle < 0 {
            return Err(RecognitionError::ModelLoadFailed);
        }

        Ok(Self {
            shared: Arc::new(Mutex::new(SharedTranscriber {
                api,
                handle,
                stream_active: false,
            })),
            capabilities,
        })
    }
}

impl RecognizerBackend for MoonshineRecognizer {
    fn capabilities(&self) -> &RecognizerCapabilities {
        &self.capabilities
    }

    fn create_session(
        &self,
        request: RecognitionRequest,
    ) -> Result<Box<dyn LocalRecognitionSession>, RecognitionError> {
        self.capabilities.validate_request(&request)?;
        if request.mode() != RecognitionMode::Streaming
            || request.audio_format().sample_rate_hz() != MOONSHINE_SAMPLE_RATE_HZ as u32
            || request.audio_format().channel_count() != 1
            || request.audio_format().sample_format() != PcmSampleFormat::F32
            || !matches!(request.language(), LanguageSelection::Selected(tag) if tag.as_str() == "en")
        {
            return Err(RecognitionError::UnsupportedMode);
        }

        let language = LanguageTag::parse("en").map_err(|_| RecognitionError::ModelLoadFailed)?;
        let mut shared = self
            .shared
            .lock()
            .map_err(|_| RecognitionError::ModelLoadFailed)?;
        if shared.stream_active {
            return Err(RecognitionError::ResourceLimitExceeded);
        }

        // SAFETY: transcriber handle is live and protected by the mutex.
        let stream = unsafe { (shared.api.create_stream)(shared.handle, 0) };
        if stream < 0 {
            return Err(RecognitionError::ModelLoadFailed);
        }

        // SAFETY: the stream was just created by this transcriber.
        let start_result = unsafe { (shared.api.start_stream)(shared.handle, stream) };
        if start_result != 0 {
            // SAFETY: release the stream handle created immediately above.
            unsafe { (shared.api.free_stream)(shared.handle, stream) };
            return Err(RecognitionError::ModelLoadFailed);
        }
        shared.stream_active = true;

        Ok(Box::new(MoonshineSession {
            shared: Arc::clone(&self.shared),
            stream,
            mapper: StreamingTranscriptMapper::new(),
            language,
            closed: false,
        }))
    }
}

struct MoonshineSession {
    shared: Arc<Mutex<SharedTranscriber>>,
    stream: i32,
    mapper: StreamingTranscriptMapper,
    language: LanguageTag,
    closed: bool,
}

impl MoonshineSession {
    fn close_locked(
        shared: &mut SharedTranscriber,
        stream: i32,
        closed: &mut bool,
        stop_first: bool,
    ) {
        if *closed {
            return;
        }
        if shared.stream_active {
            if stop_first {
                // SAFETY: this session owns the active stream for this handle.
                let _ = unsafe { (shared.api.stop_stream)(shared.handle, stream) };
            }
            // SAFETY: this session owns the stream and frees it exactly once.
            let _ = unsafe { (shared.api.free_stream)(shared.handle, stream) };
            shared.stream_active = false;
        }
        *closed = true;
    }

    fn transcribe(
        shared: &mut SharedTranscriber,
        stream: i32,
        mapper: &mut StreamingTranscriptMapper,
        language: &LanguageTag,
        final_pass: bool,
    ) -> Result<Vec<TranscriptSegment>, RecognitionError> {
        let mut transcript = ptr::null_mut();
        // SAFETY: transcriber and stream are live under the session mutex.
        // The result pointer is borrowed from the transcriber and is copied
        // before any subsequent Moonshine C-API call is made.
        let result =
            unsafe { (shared.api.transcribe_stream)(shared.handle, stream, 0, &mut transcript) };
        if result != 0 {
            return Err(RecognitionError::ModelLoadFailed);
        }

        // SAFETY: successful C-API output points to a transcript owned by the
        // transcriber. It is read and copied before the next C-API call.
        let updates = unsafe { copy_transcript_updates(transcript, language)? };
        mapper.ingest(&updates, final_pass)
    }
}

impl LocalRecognitionSession for MoonshineSession {
    fn push_audio(
        &mut self,
        chunk: AudioChunk<'_>,
    ) -> Result<Vec<TranscriptSegment>, RecognitionError> {
        if self.closed {
            return Err(RecognitionError::SessionClosed);
        }
        let format = chunk.format();
        if format.sample_rate_hz() != MOONSHINE_SAMPLE_RATE_HZ as u32
            || format.channel_count() != 1
            || format.sample_format() != PcmSampleFormat::F32
        {
            return Err(RecognitionError::AudioFormatMismatch);
        }
        let samples = match chunk.samples() {
            brightdesk_voice_core::PcmSamples::F32(samples) => samples,
            brightdesk_voice_core::PcmSamples::I16(_) => {
                return Err(RecognitionError::SampleFormatMismatch);
            }
        };
        let sample_count =
            u64::try_from(samples.len()).map_err(|_| RecognitionError::AudioChunkTooLarge)?;

        let mut shared = self
            .shared
            .lock()
            .map_err(|_| RecognitionError::ModelLoadFailed)?;
        if !shared.stream_active {
            return Err(RecognitionError::SessionClosed);
        }

        // SAFETY: samples are a borrowed, validated f32 slice that remains
        // alive for this synchronous call. The C API copies the audio into its
        // stream buffer; no pointer is retained by Brightdesk.
        let add_result = unsafe {
            (shared.api.add_audio_to_stream)(
                shared.handle,
                self.stream,
                samples.as_ptr(),
                sample_count,
                MOONSHINE_SAMPLE_RATE_HZ,
                0,
            )
        };
        if add_result != 0 {
            Self::close_locked(&mut shared, self.stream, &mut self.closed, true);
            return Err(RecognitionError::ModelLoadFailed);
        }

        match Self::transcribe(
            &mut shared,
            self.stream,
            &mut self.mapper,
            &self.language,
            false,
        ) {
            Ok(segments) => Ok(segments),
            Err(error) => {
                Self::close_locked(&mut shared, self.stream, &mut self.closed, true);
                Err(error)
            }
        }
    }

    fn finish(&mut self) -> Result<Vec<TranscriptSegment>, RecognitionError> {
        if self.closed {
            return Err(RecognitionError::SessionClosed);
        }
        let mut shared = self
            .shared
            .lock()
            .map_err(|_| RecognitionError::ModelLoadFailed)?;
        if !shared.stream_active {
            self.closed = true;
            return Err(RecognitionError::SessionClosed);
        }

        // Stop preserves queued audio; the following transcribe call drains
        // pending frames and returns the final revisions before stream release.
        // SAFETY: this session owns the active stream.
        let stop_result = unsafe { (shared.api.stop_stream)(shared.handle, self.stream) };
        if stop_result != 0 {
            Self::close_locked(&mut shared, self.stream, &mut self.closed, false);
            return Err(RecognitionError::ModelLoadFailed);
        }

        let result = Self::transcribe(
            &mut shared,
            self.stream,
            &mut self.mapper,
            &self.language,
            true,
        );
        Self::close_locked(&mut shared, self.stream, &mut self.closed, false);
        result
    }

    fn cancel(&mut self) {
        if self.closed {
            return;
        }
        if let Ok(mut shared) = self.shared.lock() {
            Self::close_locked(&mut shared, self.stream, &mut self.closed, true);
        } else {
            self.closed = true;
        }
    }
}

impl Drop for MoonshineSession {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Drops Windows' `\\?\` prefix from a plain drive path such as `\\?\C:\Program Files\...`.
/// `fs::canonicalize` adds it, and the Moonshine and ONNX Runtime file APIs cannot open it.
/// Other paths, including network shares, are returned unchanged.
pub(crate) fn plain_path(path: PathBuf) -> PathBuf {
    if cfg!(windows) {
        if let Some(plain) = path.to_str().and_then(strip_verbatim_drive) {
            return PathBuf::from(plain);
        }
    }
    path
}

/// The plain form of a verbatim drive path (`\\?\C:\...` gives `C:\...`), or `None` for any other path.
fn strip_verbatim_drive(text: &str) -> Option<&str> {
    let rest = text.strip_prefix(r"\\?\")?;
    let bytes = rest.as_bytes();
    (bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == br":\").then_some(rest)
}

fn validate_streaming_model_directory(path: &Path) -> Result<PathBuf, RecognitionError> {
    if !path.is_absolute() || path.as_os_str().len() > MAX_MODEL_PATH_BYTES {
        return Err(RecognitionError::ModelResourceMissing);
    }
    let metadata =
        fs::symlink_metadata(path).map_err(|_| RecognitionError::ModelResourceMissing)?;
    if !metadata.file_type().is_dir() {
        return Err(RecognitionError::ModelResourceCorrupt);
    }
    // Moonshine opens the model files itself, and cannot open a `\\?\` path on Windows.
    let canonical =
        plain_path(fs::canonicalize(path).map_err(|_| RecognitionError::ModelResourceMissing)?);
    let canonical_text = canonical
        .to_str()
        .ok_or(RecognitionError::ModelResourceCorrupt)?;
    if canonical_text.len() > MAX_MODEL_PATH_BYTES {
        return Err(RecognitionError::ModelResourceCorrupt);
    }

    for name in MODEL_FILES {
        validate_regular_model_file(&canonical.join(name))?;
    }
    let combined_frontend = canonical.join("frontend.ort");
    let split_frontend = canonical.join("frontend.model.ort");
    let split_weights = canonical.join("frontend.weights.ort");
    let has_combined = is_regular_nonempty_file(&combined_frontend);
    let has_split =
        is_regular_nonempty_file(&split_frontend) && is_regular_nonempty_file(&split_weights);
    if !has_combined && !has_split {
        return Err(RecognitionError::ModelResourceMissing);
    }

    Ok(canonical)
}

fn validate_regular_model_file(path: &Path) -> Result<(), RecognitionError> {
    if is_regular_nonempty_file(path) {
        Ok(())
    } else {
        Err(RecognitionError::ModelResourceMissing)
    }
}

fn is_regular_nonempty_file(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|metadata| metadata.file_type().is_file() && metadata.len() > 0)
        .unwrap_or(false)
}

fn seconds_to_milliseconds(seconds: f32) -> Option<u64> {
    if !seconds.is_finite() || seconds < 0.0 {
        return None;
    }
    let milliseconds = f64::from(seconds) * 1_000.0;
    if !milliseconds.is_finite() || milliseconds > u64::MAX as f64 {
        return None;
    }
    Some(milliseconds.round() as u64)
}

unsafe fn copy_bounded_c_string(
    pointer: *const c_char,
    maximum_bytes: usize,
) -> Result<String, RecognitionError> {
    if pointer.is_null() {
        return Err(RecognitionError::ModelResourceCorrupt);
    }
    let mut bytes = Vec::with_capacity(128);
    for offset in 0..=maximum_bytes {
        // SAFETY: Moonshine owns this NUL-terminated UTF-8 text for the
        // duration of the current transcript. Reading proceeds byte-by-byte
        // and never scans beyond the configured content bound.
        let byte = unsafe { pointer.add(offset).read() as u8 };
        if byte == 0 {
            return String::from_utf8(bytes).map_err(|_| RecognitionError::ModelResourceCorrupt);
        }
        if offset == maximum_bytes {
            return Err(RecognitionError::TranscriptTooLarge);
        }
        bytes.push(byte);
    }
    Err(RecognitionError::TranscriptTooLarge)
}

unsafe fn copy_transcript_updates(
    transcript_pointer: *const MoonshineTranscript,
    language: &LanguageTag,
) -> Result<Vec<StreamingLineUpdate>, RecognitionError> {
    if transcript_pointer.is_null() {
        return Ok(Vec::new());
    }
    // SAFETY: caller passes a transcript pointer returned by the loaded
    // Moonshine transcriber and calls this before the next native API call.
    let transcript = unsafe { &*transcript_pointer };
    let line_count = usize::try_from(transcript.line_count)
        .map_err(|_| RecognitionError::ResourceLimitExceeded)?;
    if line_count > MAX_TRANSCRIPT_LINES {
        return Err(RecognitionError::ResourceLimitExceeded);
    }
    if line_count == 0 {
        return Ok(Vec::new());
    }
    if transcript.lines.is_null() {
        return Err(RecognitionError::ModelResourceCorrupt);
    }

    // SAFETY: the C API supplies an array of line_count transcript_line_t
    // entries owned by the transcriber. The count is checked and the array is
    // copied before any subsequent Moonshine API call.
    let lines = unsafe { slice::from_raw_parts(transcript.lines, line_count) };
    let mut updates = Vec::with_capacity(line_count);
    for line in lines {
        // SAFETY: text is a C-API-owned UTF-8 string valid until the next call.
        let text = unsafe { copy_bounded_c_string(line.text, MAX_STREAMING_LINE_TEXT_BYTES)? };
        let start = seconds_to_milliseconds(line.start_time);
        let duration = seconds_to_milliseconds(line.duration);
        let end = start
            .zip(duration)
            .map(|(start, duration)| start.saturating_add(duration));
        updates.push(StreamingLineUpdate::new(
            line.id,
            text,
            line.is_new != 0,
            line.is_updated != 0,
            line.is_complete != 0,
            Some(language.clone()),
            start,
            end,
        ));
    }
    Ok(updates)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(any(unix, windows))]
    use brightdesk_voice_audio::capture::{
        CaptureBackend, CaptureConfig, CaptureHealth, CaptureStreamControl, CaptureStreamError,
        InputSampleFormat,
    };
    #[cfg(any(unix, windows))]
    use brightdesk_voice_audio::dictation::DictationSession;
    #[cfg(any(unix, windows))]
    use brightdesk_voice_audio::spsc::SpscProducer;
    use brightdesk_voice_core::SegmentFinality;
    #[cfg(any(unix, windows))]
    use brightdesk_voice_core::{
        AudioChunk, AudioFormat, Confidence, LanguageSelection, PcmSampleFormat, PcmSamples,
        RecognitionMode, RecognitionRequest,
    };
    use std::ffi::CString;
    use std::sync::atomic::{AtomicU64, Ordering};
    #[cfg(any(unix, windows))]
    use std::sync::Mutex;

    #[cfg(any(unix, windows))]
    struct FixtureCaptureStream;

    #[cfg(any(unix, windows))]
    impl CaptureStreamControl for FixtureCaptureStream {
        fn play(&self) -> Result<(), CaptureStreamError> {
            Ok(())
        }

        fn pause(&self) -> Result<(), CaptureStreamError> {
            Ok(())
        }
    }

    #[cfg(any(unix, windows))]
    #[derive(Default)]
    struct FixtureCaptureBackend {
        producer: Mutex<Option<SpscProducer>>,
    }

    #[cfg(any(unix, windows))]
    impl FixtureCaptureBackend {
        fn push_samples(&self, samples: &[f32]) {
            self.producer
                .lock()
                .unwrap()
                .as_mut()
                .expect("capture producer is installed before start")
                .try_push(samples)
                .unwrap();
        }
    }

    #[cfg(any(unix, windows))]
    impl CaptureBackend for FixtureCaptureBackend {
        type Stream = FixtureCaptureStream;

        fn build_input_stream(
            &self,
            _config: CaptureConfig,
            producer: SpscProducer,
            _health: Arc<CaptureHealth>,
        ) -> Result<Self::Stream, CaptureStreamError> {
            *self.producer.lock().unwrap() = Some(producer);
            Ok(FixtureCaptureStream)
        }
    }

    static NEXT_TEMP_DIRECTORY: AtomicU64 = AtomicU64::new(1);

    fn temporary_directory() -> PathBuf {
        let id = NEXT_TEMP_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "brightdesk-moonshine-adapter-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn write_model_files(path: &Path, split_frontend: bool) {
        for name in MODEL_FILES {
            fs::write(path.join(name), b"test").unwrap();
        }
        if split_frontend {
            fs::write(path.join("frontend.model.ort"), b"test").unwrap();
            fs::write(path.join("frontend.weights.ort"), b"test").unwrap();
        } else {
            fs::write(path.join("frontend.ort"), b"test").unwrap();
        }
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn only_verbatim_drive_paths_lose_their_prefix() {
        assert_eq!(
            strip_verbatim_drive(r"\\?\C:\Program Files\Brightdesk\dictation"),
            Some(r"C:\Program Files\Brightdesk\dictation")
        );
        assert_eq!(strip_verbatim_drive(r"\\?\D:\"), Some(r"D:\"));
        // Network shares and device paths keep their verbatim form.
        assert_eq!(strip_verbatim_drive(r"\\?\UNC\server\share\model"), None);
        assert_eq!(strip_verbatim_drive(r"\\?\Volume{0}\model"), None);
        assert_eq!(strip_verbatim_drive(r"\\?\C:"), None);
        assert_eq!(strip_verbatim_drive(r"C:\already\plain"), None);
        assert_eq!(strip_verbatim_drive("/opt/brightdesk/dictation"), None);
    }

    #[test]
    fn exercises_the_pinned_c_abi_stream_lifecycle_with_a_native_fixture() {
        let Some(library_path) = std::env::var_os("BRIGHTDESK_MOONSHINE_TEST_LIBRARY") else {
            // Local cargo test runs may omit the CI-built ABI fixture.
            return;
        };
        let library_path = PathBuf::from(library_path);
        assert!(library_path.is_absolute());

        // Keep a second reference to the shared object so its fixture counters
        // remain readable after the recognizer itself is dropped.
        let probe = unsafe { Library::new(&library_path) }.unwrap();
        let reset = unsafe {
            *probe
                .get::<unsafe extern "C" fn()>(b"moonshine_test_reset_counts\0")
                .unwrap()
        };
        let free_stream_count = unsafe {
            *probe
                .get::<unsafe extern "C" fn() -> u32>(b"moonshine_test_free_stream_count\0")
                .unwrap()
        };
        let free_transcriber_count = unsafe {
            *probe
                .get::<unsafe extern "C" fn() -> u32>(b"moonshine_test_free_transcriber_count\0")
                .unwrap()
        };
        unsafe { reset() };

        let temporary = temporary_directory();
        let model_directory = temporary.join("model");
        fs::create_dir_all(&model_directory).unwrap();
        write_model_files(&model_directory, false);

        let recognizer =
            MoonshineRecognizer::load_admitted(&library_path, &model_directory).unwrap();
        let format =
            AudioFormat::new(MOONSHINE_SAMPLE_RATE_HZ as u32, 1, PcmSampleFormat::F32).unwrap();
        let request = RecognitionRequest::new(
            format,
            RecognitionMode::Streaming,
            LanguageSelection::Selected(LanguageTag::parse("en").unwrap()),
            Confidence::ZERO,
            false,
        );
        let mut session = recognizer.create_session(request).unwrap();
        let samples = [0.0_f32, 0.1, -0.1, 0.2];
        let chunk = AudioChunk::new(format, PcmSamples::F32(&samples)).unwrap();

        let partial = session.push_audio(chunk).unwrap();
        assert_eq!(partial.len(), 1);
        assert_eq!(partial[0].text(), "G'day from the Moonshine ABI fixture.");
        assert_eq!(partial[0].finality(), SegmentFinality::Partial);
        assert_eq!(partial[0].revision(), 1);
        assert_eq!(partial[0].start_offset_ms(), Some(250));
        assert_eq!(partial[0].end_offset_ms(), Some(1_750));

        let final_segments = session.finish().unwrap();
        assert_eq!(final_segments.len(), 1);
        assert_eq!(final_segments[0].text(), partial[0].text());
        assert_eq!(final_segments[0].segment_id(), partial[0].segment_id());
        assert_eq!(final_segments[0].revision(), 2);
        assert_eq!(final_segments[0].finality(), SegmentFinality::Final);
        assert_eq!(unsafe { free_stream_count() }, 1);

        drop(session);
        assert_eq!(unsafe { free_stream_count() }, 1);

        // Exercise the full capture-buffer -> resampling worker -> recognizer
        // -> finalisation pipeline with a deterministic backend. The backend
        // writes only into the same bounded SPSC producer used by CPAL.
        let backend = FixtureCaptureBackend::default();
        let capture_config = CaptureConfig {
            sample_rate_hz: MOONSHINE_SAMPLE_RATE_HZ as u32,
            channel_count: 1,
            sample_format: InputSampleFormat::F32,
        };
        let request = RecognitionRequest::new(
            format,
            RecognitionMode::Streaming,
            LanguageSelection::Selected(LanguageTag::parse("en").unwrap()),
            Confidence::ZERO,
            false,
        );
        let mut dictation =
            DictationSession::open(&backend, capture_config, 8_192, request, &recognizer, 1_024)
                .unwrap();
        dictation.start().unwrap();
        backend.push_samples(&samples);
        let partial_batch = dictation.process_next().unwrap();
        assert_eq!(partial_batch.segments().len(), 1);
        assert_eq!(
            partial_batch.segments()[0].text(),
            "G'day from the Moonshine ABI fixture."
        );
        assert_eq!(
            partial_batch.segments()[0].finality(),
            SegmentFinality::Partial
        );
        let finalization = dictation.finish().unwrap();
        assert_eq!(finalization.segments().len(), 1);
        assert_eq!(finalization.segments()[0].revision(), 2);
        assert_eq!(
            finalization.segments()[0].finality(),
            SegmentFinality::Final
        );
        assert_eq!(unsafe { free_stream_count() }, 2);

        drop(dictation);
        assert_eq!(unsafe { free_stream_count() }, 2);

        // Exercise explicit cancellation while capture is active. The
        // DictationSession shuts the producer first, then the worker drops the
        // recognizer stream without emitting a transcript or finalising it.
        let cancel_backend = FixtureCaptureBackend::default();
        let cancel_request = RecognitionRequest::new(
            format,
            RecognitionMode::Streaming,
            LanguageSelection::Selected(LanguageTag::parse("en").unwrap()),
            Confidence::ZERO,
            false,
        );
        let mut cancelled = DictationSession::open(
            &cancel_backend,
            capture_config,
            8_192,
            cancel_request,
            &recognizer,
            1_024,
        )
        .unwrap();
        cancelled.start().unwrap();
        cancelled.cancel();
        assert!(cancelled.worker_is_closed());
        assert_eq!(unsafe { free_stream_count() }, 3);
        drop(cancelled);

        drop(recognizer);
        assert_eq!(unsafe { free_stream_count() }, 3);
        assert_eq!(unsafe { free_transcriber_count() }, 1);
        drop(probe);
        fs::remove_dir_all(temporary).unwrap();
    }

    #[test]
    fn rejects_moonshine_runtimes_older_than_the_pinned_header() {
        assert!(!is_compatible_library_version(MOONSHINE_HEADER_VERSION - 1));
        assert!(is_compatible_library_version(MOONSHINE_HEADER_VERSION));
        assert!(is_compatible_library_version(MOONSHINE_HEADER_VERSION + 1));
    }

    #[test]
    fn accepts_the_combined_frontend_streaming_model_layout() {
        let path = temporary_directory();
        write_model_files(&path, false);
        assert_eq!(
            validate_streaming_model_directory(&path).unwrap(),
            plain_path(fs::canonicalize(&path).unwrap())
        );
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn accepts_the_split_frontend_streaming_model_layout() {
        let path = temporary_directory();
        write_model_files(&path, true);
        assert!(validate_streaming_model_directory(&path).is_ok());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_a_missing_or_empty_model_asset() {
        let path = temporary_directory();
        write_model_files(&path, false);
        fs::remove_file(path.join("decoder_kv.ort")).unwrap();
        assert_eq!(
            validate_streaming_model_directory(&path),
            Err(RecognitionError::ModelResourceMissing)
        );
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn timestamp_conversion_rejects_non_finite_and_negative_values() {
        assert_eq!(seconds_to_milliseconds(1.234), Some(1_234));
        assert_eq!(seconds_to_milliseconds(-0.1), None);
        assert_eq!(seconds_to_milliseconds(f32::NAN), None);
        assert_eq!(seconds_to_milliseconds(f32::INFINITY), None);
    }

    #[test]
    fn transcript_memory_is_copied_into_stable_brightdesk_segments() {
        let text = CString::new("G'day, Brightdesk.").unwrap();
        let line = MoonshineTranscriptLine {
            text: text.as_ptr(),
            audio_data: ptr::null(),
            audio_data_count: 0,
            start_time: 0.25,
            duration: 1.5,
            id: 42,
            is_complete: 1,
            is_updated: 1,
            is_new: 1,
            has_text_changed: 1,
            have_speakers_changed: 0,
            speaker_spans: ptr::null(),
            speaker_span_count: 0,
            last_transcription_latency_ms: 0,
            words: ptr::null(),
            word_count: 0,
        };
        let transcript = MoonshineTranscript {
            lines: &line,
            line_count: 1,
        };
        let language = LanguageTag::parse("en").unwrap();

        // SAFETY: the local fixture owns the line and CString for this call.
        let updates = unsafe { copy_transcript_updates(&transcript, &language) }.unwrap();
        let mut mapper = StreamingTranscriptMapper::new();
        let segments = mapper.ingest(&updates, false).unwrap();
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text(), "G'day, Brightdesk.");
        assert_eq!(segments[0].segment_id(), "line-000000000000002a");
        assert_eq!(segments[0].revision(), 1);
        assert_eq!(segments[0].start_offset_ms(), Some(250));
        assert_eq!(segments[0].end_offset_ms(), Some(1_750));
        assert_eq!(segments[0].finality(), SegmentFinality::Final);
    }

    #[test]
    fn accepts_a_null_transcript_as_no_updates() {
        let language = LanguageTag::parse("en").unwrap();
        // SAFETY: a null transcript is explicitly handled before dereferencing.
        let updates = unsafe { copy_transcript_updates(ptr::null(), &language) }.unwrap();
        assert!(updates.is_empty());
    }

    #[test]
    fn rejects_oversized_transcript_line_count_before_reading_lines() {
        let language = LanguageTag::parse("en").unwrap();
        let transcript = MoonshineTranscript {
            lines: ptr::null(),
            line_count: MAX_TRANSCRIPT_LINES as u64 + 1,
        };
        // SAFETY: the count is rejected before the null line pointer is inspected.
        let result = unsafe { copy_transcript_updates(&transcript, &language) };
        assert_eq!(result, Err(RecognitionError::ResourceLimitExceeded));
    }

    #[test]
    fn rejects_nonzero_line_count_with_a_null_line_array() {
        let language = LanguageTag::parse("en").unwrap();
        let transcript = MoonshineTranscript {
            lines: ptr::null(),
            line_count: 1,
        };
        // SAFETY: the adapter checks the null line pointer before constructing a slice.
        let result = unsafe { copy_transcript_updates(&transcript, &language) };
        assert_eq!(result, Err(RecognitionError::ModelResourceCorrupt));
    }

    #[test]
    fn bounded_text_copy_rejects_missing_terminator_and_invalid_utf8() {
        let bytes = [b'a' as c_char, b'b' as c_char, b'c' as c_char];
        // SAFETY: bytes is a valid three-byte array, but intentionally has no
        // NUL terminator within the two-byte limit.
        let too_long = unsafe { copy_bounded_c_string(bytes.as_ptr(), 2) };
        assert_eq!(too_long, Err(RecognitionError::TranscriptTooLarge));

        let invalid = [0xffu8 as c_char, 0];
        // SAFETY: invalid is a valid two-byte NUL-terminated C buffer.
        let bad_utf8 = unsafe { copy_bounded_c_string(invalid.as_ptr(), 1) };
        assert_eq!(bad_utf8, Err(RecognitionError::ModelResourceCorrupt));
    }
}
