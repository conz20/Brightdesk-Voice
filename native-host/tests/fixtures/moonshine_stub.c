#include <stddef.h>
#include <stdint.h>

#ifdef _WIN32
#define MOONSHINE_EXPORT __declspec(dllexport)
#else
#define MOONSHINE_EXPORT __attribute__((visibility("default")))
#endif

typedef struct moonshine_option {
    const char *name;
    const char *value;
} moonshine_option_t;

typedef struct transcript_line {
    const char *text;
    const float *audio_data;
    size_t audio_data_count;
    float start_time;
    float duration;
    uint64_t id;
    int8_t is_complete;
    int8_t is_updated;
    int8_t is_new;
    int8_t has_text_changed;
    int8_t have_speakers_changed;
    const void *speaker_spans;
    uint64_t speaker_span_count;
    uint32_t last_transcription_latency_ms;
    const void *words;
    uint64_t word_count;
} transcript_line_t;

typedef struct transcript {
    transcript_line_t *lines;
    uint64_t line_count;
} transcript_t;

static int stream_stopped;
static int audio_was_added;
static uint32_t transcription_count;
static uint32_t free_stream_count;
static uint32_t free_transcriber_count;
static transcript_line_t line;
static transcript_t transcript;
static const char transcript_text[] = "G'day from the Moonshine ABI fixture.";

MOONSHINE_EXPORT int32_t moonshine_get_version(void) {
    return 30000;
}

MOONSHINE_EXPORT int32_t moonshine_load_transcriber_from_files(
    const char *model_directory,
    uint32_t model_arch,
    const moonshine_option_t *options,
    uint64_t options_count,
    int32_t header_version
) {
    if (model_directory == NULL || model_directory[0] == '\0' ||
        model_arch != 2 || options != NULL || options_count != 0 ||
        header_version != 30000) {
        return -1;
    }
    return 41;
}

MOONSHINE_EXPORT void moonshine_free_transcriber(int32_t transcriber) {
    if (transcriber == 41) {
        free_transcriber_count++;
    }
}

MOONSHINE_EXPORT int32_t moonshine_create_stream(int32_t transcriber, uint32_t flags) {
    return transcriber == 41 && flags == 0 ? 7 : -1;
}

MOONSHINE_EXPORT int32_t moonshine_free_stream(int32_t transcriber, int32_t stream) {
    if (transcriber != 41 || stream != 7) {
        return -1;
    }
    free_stream_count++;
    return 0;
}

MOONSHINE_EXPORT int32_t moonshine_start_stream(int32_t transcriber, int32_t stream) {
    if (transcriber != 41 || stream != 7) {
        return -1;
    }
    stream_stopped = 0;
    audio_was_added = 0;
    transcription_count = 0;
    return 0;
}

MOONSHINE_EXPORT int32_t moonshine_stop_stream(int32_t transcriber, int32_t stream) {
    if (transcriber != 41 || stream != 7) {
        return -1;
    }
    stream_stopped = 1;
    return 0;
}

MOONSHINE_EXPORT int32_t moonshine_transcribe_add_audio_to_stream(
    int32_t transcriber,
    int32_t stream,
    const float *samples,
    uint64_t sample_count,
    int32_t sample_rate_hz,
    uint32_t flags
) {
    if (transcriber != 41 || stream != 7 || samples == NULL ||
        sample_count == 0 || sample_rate_hz != 16000 || flags != 0) {
        return -1;
    }
    audio_was_added = 1;
    return 0;
}

MOONSHINE_EXPORT int32_t moonshine_transcribe_stream(
    int32_t transcriber,
    int32_t stream,
    uint32_t flags,
    transcript_t **output
) {
    if (transcriber != 41 || stream != 7 || flags != 0 ||
        output == NULL || !audio_was_added) {
        return -1;
    }

    line.text = transcript_text;
    line.audio_data = NULL;
    line.audio_data_count = 0;
    line.start_time = 0.25f;
    line.duration = 1.5f;
    line.id = 42;
    line.is_complete = stream_stopped ? 1 : 0;
    line.is_updated = transcription_count == 0 ? 1 : 0;
    line.is_new = transcription_count == 0 ? 1 : 0;
    line.has_text_changed = transcription_count == 0 ? 1 : 0;
    line.have_speakers_changed = 0;
    line.speaker_spans = NULL;
    line.speaker_span_count = 0;
    line.last_transcription_latency_ms = 1;
    line.words = NULL;
    line.word_count = 0;

    transcript.lines = &line;
    transcript.line_count = 1;
    *output = &transcript;
    transcription_count++;
    return 0;
}

MOONSHINE_EXPORT void moonshine_test_reset_counts(void) {
    stream_stopped = 0;
    audio_was_added = 0;
    transcription_count = 0;
    free_stream_count = 0;
    free_transcriber_count = 0;
}

MOONSHINE_EXPORT uint32_t moonshine_test_free_stream_count(void) {
    return free_stream_count;
}

MOONSHINE_EXPORT uint32_t moonshine_test_free_transcriber_count(void) {
    return free_transcriber_count;
}
