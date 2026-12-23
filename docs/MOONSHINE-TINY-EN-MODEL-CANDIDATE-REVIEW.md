# Moonshine Tiny English model candidate review

**Reviewed:** 18 December 2026  
**Status:** candidate for a first English utterance/quality baseline; **not admitted for Brightdesk distribution**.  
**Model:** `sherpa-onnx-moonshine-tiny-en-int8` (Moonshine v1 English).

## Why this candidate is relevant

Brightdesk Pages already has a local proof-of-concept path using this exact model family through the Node.js Sherpa-ONNX package. Reusing the same model lineage as an isolated Voice evaluation baseline may help compare the existing prototype with the shared Rust engine.

Sherpa's Moonshine v1 documentation explicitly says this model family supports **English only**. The archive therefore cannot satisfy Brightdesk's multilingual goal and must not be used to mark any other language or locale as supported.

The model path is an **offline/utterance recognizer**. It may be useful as a first final-result baseline after local phrase segmentation, but it is not Sherpa's native `OnlineRecognizer` streaming interface. Do not call it true streaming dictation or claim incremental word-level results.

## Source and integrity evidence recorded by Pages

Pages' current `src/speech-model.json` records the following candidate metadata:

- Archive: [sherpa-onnx-moonshine-tiny-en-int8.tar.bz2](https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-moonshine-tiny-en-int8.tar.bz2)
- Extracted folder: `sherpa-onnx-moonshine-tiny-en-int8`
- Archive SHA-256 recorded by Pages: `d5fe6ec4334fef36255b2a4010412cad4c007e33103fec62fb5d17cad88086f2`

| File | Bytes | SHA-256 recorded by Pages |
|---|---:|---|
| `preprocess.onnx` | 6,800,738 | `f33addce61a143460fe753b5ee5b7db255e5140b5b779c065b94f6c83ff0bf4e` |
| `encode.int8.onnx` | 18,249,187 | `8774dfba578de027ec6595c2c654a0836434489bc963a0db124a7f181f571acb` |
| `uncached_decode.int8.onnx` | 53,216,096 | `216737000dd5881a17aa043f6bbd286add33e4c3b0ae257153e2ec15438bdc41` |
| `cached_decode.int8.onnx` | 45,264,830 | `2aff28bba6a03d8dcf5c9feac45462629bae37317442299f28115ad09da773f6` |
| `tokens.txt` | 436,688 | `1165c2aeb9f72f457a83be2d459a09054f27490acd9b41bd43794dfd25e296ea` |
| `LICENSE` | 1,071 | `29f60769d1779eb7e196d96b8d2dd471d0263cf8200c79e55c0c00183971ee1b` |

**Important:** these are the digest values recorded in the Pages repository, not independent hash calculations performed by this review. No archive or model bytes were downloaded into Brightdesk-Voice or copied from Pages.

## Licence position

The official Moonshine project states that its English-language speech-to-text models are released under the MIT License. Its current licence page also lists specific legacy non-English, non-streaming models that remain under the separate Moonshine Community License; do not generalise the English model's terms to those multilingual assets.

Pages' model metadata identifies this exact English model as MIT and records a separate `LICENSE` file in the archive. Before any Brightdesk distribution, the exact archive must be obtained through controlled intake, its checksum independently recalculated, the embedded licence file checked against the official terms, and every artifact's provenance and notice requirements recorded.

The Sherpa-ONNX runtime licence is separate. Apache-2.0 for the runtime does not extend to model weights, tokenizer, or training data.

## Recommended first evaluation

Treat this as the first **English utterance baseline**, with Australian English (`en-AU`) as the initial quality target, not as an approved English or en-AU capability.

Evaluate only after the runtime and archive admission gates are satisfied:

1. Verify the archive SHA-256 and every extracted file hash independently.
2. Verify the exact model licence file and preserve required copyright/attribution notices.
3. Record the exact Sherpa-ONNX version and model configuration used.
4. Measure word error rate, character error rate, latency after phrase end, CPU/RAM use and model load time on supported desktop hardware.
5. Include Australian accents, varied speaking rates, names, numbers, punctuation, quiet speech, background noise and code-switching cases. Mark unsupported language switches honestly.
6. Compare against unprocessed audio and the current Pages proof-of-concept using the same authorised evaluation subset.
7. Test with networking disabled after all approved resources are installed.

Do not commit model weights or enable automatic third-party model downloads in the Voice runtime. Delivery, if later approved, must use the Brightdesk-controlled signed, hash-verified local model-pack process.

## Decision

Keep Moonshine Tiny English as an **evaluation candidate only** for the first English utterance baseline. It is not the final multilingual recognizer, not a native streaming model, not a verified en-AU model, and not cleared for Brightdesk distribution until the integrity and artifact-level rights checks above pass.

## Sources

- [Moonshine project licence](https://github.com/moonshine-ai/moonshine/blob/main/docs/license.md)
- [Sherpa-ONNX Moonshine v1 model documentation](https://k2-fsa.github.io/sherpa/onnx/moonshine/models.html)
- [Pages model metadata](https://github.com/conz20/Brightdesk-Pages/blob/main/src/speech-model.json)
- [Pages local recognition worker](https://github.com/conz20/Brightdesk-Pages/blob/main/src/speech-worker.js)
