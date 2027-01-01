//! TinyASR (Telegram), the second engine in the worker: it loads the `.tzf.gz`
//! packs transcribe.cpp can't, and runs on the CPU. Numbers against our
//! Whisper models: research/uzbek-models.md.

use super::protocol::LoadedInfo;
use flate2::read::GzDecoder;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use transcribe_cpp::{Capabilities, TimestampKind, Transcript};

const EXTENSION: &str = ".tzf.gz";
/// The variant [`crate::model_profiles`] knows the Uzbek pack by.
pub const VARIANT: &str = "tinyasr-uz";
/// The pack's own code. Its text comes in the new Latin alphabet;
/// `uzbek_text::to_alphabet` writes it the way the user chose.
const LANGUAGE: &str = "uz-Latn";
/// Finds the speech; TinyASR needs it next to every pack.
const VAD: &[u8] = include_bytes!("../../vendor/tinyasr/silero_vad.onnx.gz");
/// Upstream's measured best on Apple silicon; more threads wait on slow cores.
const MAX_THREADS: usize = 4;

pub fn handles(path: &Path) -> bool {
    path.to_string_lossy().ends_with(EXTENSION)
}

pub fn load(path: &Path) -> Result<(tinyasr::Models, LoadedInfo), String> {
    let asr = File::open(path)
        .and_then(unpack)
        .map_err(|e| format!("Failed to read model: {e}"))?;
    let vad = unpack(VAD).map_err(|e| format!("Failed to read the speech detector: {e}"))?;
    let mut models = tinyasr::Models::load(tinyasr::Files {
        asr: &asr,
        vad: &vad,
    })
    .map_err(|e| format!("Failed to load model: {e}"))?;
    if !models.langs().contains(&LANGUAGE) {
        return Err(format!("Failed to load model: it has no {LANGUAGE}"));
    }
    models
        .set_threads(std::thread::available_parallelism().map_or(1, |n| n.get().min(MAX_THREADS)));
    let info = LoadedInfo {
        arch: "tinyasr".to_string(),
        variant: VARIANT.to_string(),
        backend: "cpu".to_string(),
        device: "CPU".to_string(),
        on_gpu: false,
        capabilities: Capabilities {
            native_sample_rate: tinyasr::SAMPLE_RATE as i32,
            languages: vec!["uz".to_string()],
            translate_target_languages: Vec::new(),
            max_timestamp_kind: TimestampKind::None,
            supports_language_detect: false,
            supports_translate: false,
            supports_streaming: false,
            supports_spec_decode: false,
            max_audio_ms: 0,
        },
        supports_initial_prompt: false,
        // It cuts long audio at pauses itself.
        supports_long_form: true,
        supports_vocabulary: false,
    };
    Ok((models, info))
}

pub fn run(models: &tinyasr::Models, pcm: &[f32]) -> Result<Transcript, String> {
    let mut transcription = tinyasr::Transcription::new(models, LANGUAGE, tinyasr::DEFAULT_BEAM)?;
    transcription.push(pcm);
    transcription.finish();
    let mut text = String::new();
    for word in transcription.flatten() {
        if !text.is_empty() && !word.join {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
    Ok(Transcript {
        raw_text: text.clone(),
        text,
        language: Some("uz".to_string()),
        ..Default::default()
    })
}

fn unpack(packed: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    GzDecoder::new(packed).read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_tinyasr_packs() {
        assert!(handles(Path::new("/cache/models/uz.tzf.gz")));
        assert!(!handles(Path::new("/cache/kotib-uzbek-stt-v1-Q8_0.gguf")));
    }

    #[test]
    fn a_damaged_pack_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("uz.tzf.gz");
        std::fs::write(&path, b"not a pack").unwrap();
        assert!(load(&path).is_err());
        assert!(load(&dir.path().join("missing.tzf.gz")).is_err());
    }

    /// Writes `<wav>\t<text>` for each clip as the engine gives it. By hand:
    /// SHIVIR_MODEL=<uz.tzf.gz> SHIVIR_CLIPS=<file listing wavs> SHIVIR_OUT=<tsv>
    /// cargo test --release --lib tiny::tests::replay -- --ignored
    #[test]
    #[ignore]
    fn replay() {
        let var = |name| std::env::var(name).expect(name);
        let (models, info) = load(Path::new(&var("SHIVIR_MODEL"))).unwrap();
        assert!(crate::model_profiles::for_variant(&info.variant).is_some());
        let mut out = String::new();
        for path in std::fs::read_to_string(var("SHIVIR_CLIPS"))
            .unwrap()
            .lines()
        {
            let mut wav = hound::WavReader::open(path).unwrap();
            let pcm: Vec<f32> = match wav.spec().sample_format {
                hound::SampleFormat::Float => wav.samples::<f32>().map(Result::unwrap).collect(),
                hound::SampleFormat::Int => wav
                    .samples::<i16>()
                    .map(|s| s.unwrap() as f32 / 32768.0)
                    .collect(),
            };
            let text = run(&models, &pcm).unwrap().text;
            let text =
                crate::uzbek_text::to_alphabet(&text, crate::settings::UzbekAlphabet::Official);
            out += &format!("{path}\t{text}\n");
        }
        std::fs::write(var("SHIVIR_OUT"), out).unwrap();
    }
}
