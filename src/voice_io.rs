use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::{AddonConfig, SttProvider, TtsProvider};

/// An installed Windows local TTS voice (either classic SAPI or Windows 10/11 OneCore).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalTtsVoice {
    /// Persisted identifier (`Microsoft Huihui Desktop` for SAPI, or `onecore:<DisplayName>` for WinRT OneCore).
    pub id: String,
    /// Human-readable dropdown label (e.g. `Microsoft Kangkang (zh-CN · Male · OneCore)`).
    pub label: String,
    pub culture: String,
    pub gender: String,
    pub engine: String,
}

/// Parse tab-separated local voice discovery output (`engine\tid\tdisplay\tculture\tgender`).
pub fn parse_local_tts_voices_output(raw: &str) -> Vec<LocalTtsVoice> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cols: Vec<&str> = trimmed.split('\t').collect();
        if cols.len() < 3 {
            continue;
        }
        let engine = cols[0].trim().to_ascii_lowercase();
        let id = cols[1].trim();
        let display = cols[2].trim();
        let culture = cols.get(3).map(|s| s.trim()).unwrap_or_default();
        let gender = cols.get(4).map(|s| s.trim()).unwrap_or_default();
        if id.is_empty() || display.is_empty() || !seen.insert(id.to_string()) {
            continue;
        }
        let engine_tag = if engine == "onecore" {
            "OneCore"
        } else {
            "SAPI"
        };
        let mut meta = Vec::new();
        if !culture.is_empty() {
            meta.push(culture);
        }
        if !gender.is_empty() && !gender.eq_ignore_ascii_case("NotSet") {
            meta.push(gender);
        }
        meta.push(engine_tag);
        let label = format!("{display} ({})", meta.join(" · "));
        out.push(LocalTtsVoice {
            id: id.to_string(),
            label,
            culture: culture.to_string(),
            gender: gender.to_string(),
            engine,
        });
    }
    out
}

/// Enumerate installed local Windows TTS voices (SAPI + Windows 10/11 OneCore).
/// Returns an empty list on non-Windows platforms.
#[cfg(windows)]
pub fn list_local_tts_voices() -> Result<Vec<LocalTtsVoice>, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let script = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
try {
  Add-Type -AssemblyName System.Speech
  $s = New-Object System.Speech.Synthesis.SpeechSynthesizer
  foreach ($v in $s.GetInstalledVoices()) {
    if ($v.Enabled) {
      $i = $v.VoiceInfo
      Write-Output ("sapi`t{0}`t{1}`t{2}`t{3}" -f $i.Name, $i.Name, $i.Culture.Name, $i.Gender)
    }
  }
  $s.Dispose()
} catch {}
try {
  [Windows.Media.SpeechSynthesis.SpeechSynthesizer, Windows.Media.SpeechSynthesis, ContentType = WindowsRuntime] | Out-Null
  foreach ($v in [Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices) {
    $id = "onecore:" + $v.DisplayName
    Write-Output ("onecore`t{0}`t{1}`t{2}`t{3}" -f $id, $v.DisplayName, $v.Language, $v.Gender)
  }
} catch {}
"#;

    let output = std::process::Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ])
        .output()
        .map_err(|e| format!("Failed to query Windows TTS voices: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Windows voice enumeration exited with {}", output.status)
        } else {
            format!("Windows voice enumeration failed: {stderr}")
        });
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_local_tts_voices_output(&stdout))
}

/// Enumerate installed local Windows TTS voices (no-op on non-Windows).
#[cfg(not(windows))]
pub fn list_local_tts_voices() -> Result<Vec<LocalTtsVoice>, String> {
    Ok(Vec::new())
}

/// Maximum UTF-8 bytes accepted by Swofty `vc::heard` (strictly under `SWOFTY_VOICE_TEXT_BYTES = 240`).
const MAX_VOICE_HEARD_BYTES: usize = 236;

/// Result of stopping a mic capture window and running STT.
#[derive(Debug, Clone, PartialEq)]
pub struct MicTranscribeResult {
    pub heard_text: String,
    pub capture_summary: String,
    pub speech_detected: bool,
    pub speech_peak_rms: f64,
    pub noise_floor_rms: f64,
}

/// Raw captured 16 kHz / 16-bit mono WAV clip plus local energy metrics for native multimodal audio mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicAudioClip {
    pub wav_bytes: Vec<u8>,
    pub duration_ms: u64,
    pub peak_abs: u16,
    pub rms: u16,
    pub is_speech_like: bool,
    pub capture_summary: String,
}

/// Standard RFC 4648 Base64 encoder (zero extra dependencies).
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let (chunks, rem) = input.as_chunks::<3>();
    for &c in chunks {
        let n = (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]);
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        out.push(TABLE[(n & 0x3F) as usize] as char);
    }
    match rem.len() {
        1 => {
            let n = u32::from(rem[0]) << 16;
            out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let n = (u32::from(rem[0]) << 16) | (u32::from(rem[1]) << 8);
            out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}

/// Compute `(peak_abs, rms)` amplitude (0..=32767) over little-endian 16-bit signed PCM samples.
pub fn compute_pcm16_energy(pcm_bytes: &[u8]) -> (u16, u16) {
    let (chunks, _) = pcm_bytes.as_chunks::<2>();
    if chunks.is_empty() {
        return (0, 0);
    }
    let mut peak_abs: u16 = 0;
    let mut sum_sq: u128 = 0;
    for &c in chunks {
        let sample = i16::from_le_bytes(c);
        let mag = sample.unsigned_abs().min(32767);
        if mag > peak_abs {
            peak_abs = mag;
        }
        sum_sq += u128::from(mag) * u128::from(mag);
    }
    let mean_sq = (sum_sq / (chunks.len() as u128)) as f64;
    let rms = mean_sq.sqrt().round().clamp(0.0, 32767.0) as u16;
    (peak_abs, rms)
}

/// Local silence/accidental-tap filter before sending raw WAV audio to a multimodal LLM API.
pub fn is_audio_clip_speech_like(duration_ms: u64, peak_abs: u16, rms: u16) -> bool {
    duration_ms >= 200 && (peak_abs >= 350 || rms >= 120)
}

/// Build a standard 44-byte RIFF/WAVE header + 16-bit mono PCM payload.
pub fn build_pcm16_mono_wav(sample_rate: u32, pcm_bytes: &[u8]) -> Vec<u8> {
    let data_len = u32::try_from(pcm_bytes.len()).unwrap_or(u32::MAX - 36);
    let riff_len = 36u32.saturating_add(data_len);
    let channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let block_align: u16 = channels * (bits_per_sample / 8);
    let byte_rate: u32 = sample_rate * u32::from(block_align);

    let mut out = Vec::with_capacity(44 + pcm_bytes.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // WAVE_FORMAT_PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&pcm_bytes[..data_len as usize]);
    out
}

fn is_standalone_non_speech_marker(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() {
        return true;
    }
    let wrapped = (t.starts_with('[') && t.ends_with(']'))
        || (t.starts_with('(') && t.ends_with(')'))
        || (t.starts_with('（') && t.ends_with('）'));
    if !wrapped {
        return false;
    }
    // Strip only standalone single-tag lines such as `[BLANK_AUDIO]`, `(music)`, `[静音]`.
    let inner = t
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .or_else(|| t.strip_prefix('(').and_then(|s| s.strip_suffix(')')))
        .or_else(|| t.strip_prefix('（').and_then(|s| s.strip_suffix('）')))
        .unwrap_or("");
    !inner.contains('[') && !inner.contains(']') && !inner.contains('(') && !inner.contains(')')
}

/// Clean STT transcript for Swofty `vc::heard`: drop whisper non-speech markers,
/// flatten whitespace/control characters, and clamp to a valid UTF-8 boundary `<= 236` bytes.
pub fn sanitize_stt_transcript(raw: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || is_standalone_non_speech_marker(trimmed) {
            continue;
        }
        let cleaned: String = trimmed
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        for tok in cleaned.split_whitespace() {
            parts.push(tok.to_string());
        }
    }
    let joined = parts.join(" ");
    if joined.len() <= MAX_VOICE_HEARD_BYTES {
        return joined;
    }
    let mut end = MAX_VOICE_HEARD_BYTES;
    while end > 0 && !joined.is_char_boundary(end) {
        end -= 1;
    }
    joined[..end].trim_end().to_string()
}

/// Real-time end-of-speech Voice Activity Detector (VAD) run on live 16 kHz / 16-bit mono PCM chunks
/// during `VoiceTriggerMode::GameTalkVad`. Once the driver speaks for at least `MIN_SPEECH_MS` and then
/// pauses quietly for `silence_limit_ms`, `observe_chunk` returns `true` so capture finishes early
/// instead of waiting for F1 25's 10-second timeout.
#[derive(Debug, Clone)]
pub struct LiveVadState {
    silence_limit_ms: u32,
    total_ms: u32,
    speech_ms: u32,
    trailing_silence_ms: u32,
    speech_detected: bool,
    triggered: bool,
}

impl LiveVadState {
    const SPEECH_RMS_THRESHOLD: u16 = 260;
    const SPEECH_PEAK_THRESHOLD: u16 = 1_300;
    const QUIET_RMS_THRESHOLD: u16 = 190;
    const QUIET_PEAK_THRESHOLD: u16 = 950;
    const MIN_SPEECH_MS: u32 = 160;
    const MIN_TOTAL_MS: u32 = 550;

    pub fn new(silence_limit_ms: u16) -> Self {
        Self {
            silence_limit_ms: u32::from(silence_limit_ms.clamp(400, 3000)),
            total_ms: 0,
            speech_ms: 0,
            trailing_silence_ms: 0,
            speech_detected: false,
            triggered: false,
        }
    }

    pub fn speech_detected(&self) -> bool {
        self.speech_detected
    }

    pub fn triggered(&self) -> bool {
        self.triggered
    }

    /// Observe one raw 16-bit PCM chunk of `chunk_ms` duration.
    /// Returns `true` on the chunk that completes end-of-speech detection.
    pub fn observe_chunk(&mut self, pcm_chunk: &[u8], chunk_ms: u32) -> bool {
        if self.triggered || pcm_chunk.len() < 2 || chunk_ms == 0 {
            return false;
        }
        self.total_ms = self.total_ms.saturating_add(chunk_ms);
        let (peak, rms) = compute_pcm16_energy(pcm_chunk);
        let is_loud = rms >= Self::SPEECH_RMS_THRESHOLD || peak >= Self::SPEECH_PEAK_THRESHOLD;
        let is_quiet = rms < Self::QUIET_RMS_THRESHOLD && peak < Self::QUIET_PEAK_THRESHOLD;

        if is_loud {
            self.speech_ms = self.speech_ms.saturating_add(chunk_ms);
            if self.speech_ms >= Self::MIN_SPEECH_MS {
                self.speech_detected = true;
            }
            self.trailing_silence_ms = 0;
        } else if self.speech_detected {
            if is_quiet {
                self.trailing_silence_ms = self.trailing_silence_ms.saturating_add(chunk_ms);
                if self.trailing_silence_ms >= self.silence_limit_ms
                    && self.total_ms >= Self::MIN_TOTAL_MS
                {
                    self.triggered = true;
                    return true;
                }
            } else {
                // Mid-energy tail syllable — slow down silence accumulation instead of cutting off.
                self.trailing_silence_ms = 0;
            }
        }
        false
    }
}

/// Callback invoked on a detached thread if `LiveVadState` ends microphone capture early.
pub type VadAutoStopCallback = Box<dyn FnOnce(Result<u64, String>) + Send + 'static>;

/// Start capturing microphone audio when F1 25 opens its voice listening window (or PTT hold begins).
pub fn start_mic_recording(cache_dir: &Path) -> Result<(), String> {
    start_mic_recording_with_vad(cache_dir, None, None)
}

/// Start capturing microphone audio with optional real-time VAD end-of-speech auto-stop.
/// When `vad_silence_ms` and `on_vad_stop` are supplied, the capture thread automatically writes
/// `<cache_dir>/voice_capture.wav` and invokes `on_vad_stop(Ok(duration_ms))` as soon as the driver
/// finishes speaking and pauses for `vad_silence_ms` ms.
pub fn start_mic_recording_with_vad(
    cache_dir: &Path,
    vad_silence_ms: Option<u16>,
    on_vad_stop: Option<VadAutoStopCallback>,
) -> Result<(), String> {
    std::fs::create_dir_all(cache_dir).map_err(|e| format!("failed to create cache dir: {e}"))?;
    #[cfg(windows)]
    {
        let wav_path = cache_dir.join("voice_capture.wav");
        win_audio::wavein_start_recording(wav_path, vad_silence_ms, on_vad_stop)
    }
    #[cfg(not(windows))]
    {
        let _ = (cache_dir, vad_silence_ms, on_vad_stop);
        Ok(())
    }
}

/// Load a previously saved `voice_capture.wav` into `MicAudioClip` with energy metrics.
pub fn load_captured_wav_clip(wav_path: &Path) -> Result<MicAudioClip, String> {
    if !wav_path.exists() {
        return Err("No captured microphone WAV file found.".to_string());
    }
    let wav_bytes = std::fs::read(wav_path)
        .map_err(|e| format!("failed to read {}: {e}", wav_path.display()))?;
    if wav_bytes.len() <= 44 {
        return Err("Captured WAV clip is empty (<= 44 bytes).".to_string());
    }
    let pcm = &wav_bytes[44..];
    let (peak_abs, rms) = compute_pcm16_energy(pcm);
    let duration_ms = ((pcm.len() as u64) * 1000) / 32_000;
    let is_speech_like = is_audio_clip_speech_like(duration_ms, peak_abs, rms);
    let secs = duration_ms as f64 / 1000.0;
    let peak_pct = ((u32::from(peak_abs) * 100) / 32767).min(100);
    let rms_pct = ((u32::from(rms) * 100) / 32767).min(100);
    let capture_summary = if !is_speech_like {
        format!(
            "{secs:.1}s · too quiet/short (peak {peak_pct}% · rms {rms_pct}%) · native_multimodal_audio"
        )
    } else {
        format!("{secs:.1}s · peak {peak_pct}% · rms {rms_pct}% · native_multimodal_audio")
    };
    Ok(MicAudioClip {
        wav_bytes,
        duration_ms,
        peak_abs,
        rms,
        is_speech_like,
        capture_summary,
    })
}

/// Stop capturing microphone audio and return the raw 16 kHz PCM WAV + energy metrics
/// (used by `SttProvider::NativeMultimodalAudio` to skip STT and send audio directly to the LLM).
pub fn stop_mic_capture_wav(cache_dir: &Path) -> Result<MicAudioClip, String> {
    let wav_path = cache_dir.join("voice_capture.wav");
    #[cfg(windows)]
    let _info = win_audio::wavein_stop_and_save(&wav_path)?;
    load_captured_wav_clip(&wav_path)
}

/// Transcribe an already-saved `voice_capture.wav` (used by real-time VAD auto-stop).
pub fn transcribe_saved_wav_detailed(
    config: &AddonConfig,
    wav_path: &Path,
) -> Result<MicTranscribeResult, String> {
    if config.stt_provider == SttProvider::NativeMultimodalAudio {
        let clip = load_captured_wav_clip(wav_path)?;
        return Ok(MicTranscribeResult {
            heard_text: if clip.is_speech_like {
                "[Audio captured for native multimodal API]".to_string()
            } else {
                String::new()
            },
            capture_summary: clip.capture_summary,
            speech_detected: clip.is_speech_like,
            speech_peak_rms: f64::from(clip.peak_abs),
            noise_floor_rms: f64::from(clip.rms),
        });
    }

    if !wav_path.exists() {
        return Ok(MicTranscribeResult {
            heard_text: String::new(),
            capture_summary: format!("no capture wav · {}", config.stt_provider.as_str()),
            speech_detected: false,
            speech_peak_rms: 0.0,
            noise_floor_rms: 0.0,
        });
    }
    let wav_bytes = std::fs::read(wav_path)
        .map_err(|e| format!("failed to read {}: {e}", wav_path.display()))?;
    let pcm = if wav_bytes.len() > 44 {
        &wav_bytes[44..]
    } else {
        &[]
    };
    let (peak_abs, _) = compute_pcm16_energy(pcm);
    let samples: Vec<i16> = pcm
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect();
    let activity = analyze_speech(&samples, 16_000);
    eprintln!(
        "voice listen audio: speech_detected={} peak_frame_rms={:.0} noise_floor_rms={:.0} active_frames={} threshold={:.0}",
        activity.detected,
        activity.peak_frame_rms,
        activity.noise_floor_rms,
        activity.active_frames,
        activity.threshold
    );

    let duration_ms = ((pcm.len() as u64) * 1000) / 32_000;
    let secs = duration_ms as f64 / 1000.0;
    let peak_pct = ((u32::from(peak_abs) * 100) / 32767).min(100);
    let base_summary = if peak_abs == 0 {
        format!(
            "{secs:.1}s · silent (peak 0% — check Windows mic privacy/default input) · {}",
            config.stt_provider.as_str()
        )
    } else {
        format!(
            "{secs:.1}s · peak {peak_pct}% · {}",
            config.stt_provider.as_str()
        )
    };

    let (heard_text, capture_summary) = if !activity.detected {
        (
            String::new(),
            format!("{base_summary} · quiet (VAD skipped STT)"),
        )
    } else {
        let raw = match config.stt_provider {
            SttProvider::OpenaiCompatible => transcribe_openai_compatible(config, wav_path),
            SttProvider::WhisperCli => transcribe_whisper_cli(config, wav_path),
            SttProvider::WindowsNative => transcribe_windows_native(config, wav_path),
            SttProvider::NativeMultimodalAudio => unreachable!(),
        }
        .map_err(|err| format!("{err} [mic: {base_summary}]"))?;
        let cleaned = sanitize_stt_transcript(&raw);
        let normalized = if config.engineer_language.eq_ignore_ascii_case("en") {
            cleaned
        } else {
            to_simplified_chinese(&cleaned)
        };
        (normalized, base_summary)
    };
    Ok(MicTranscribeResult {
        heard_text,
        capture_summary,
        speech_detected: activity.detected,
        speech_peak_rms: activity.peak_frame_rms,
        noise_floor_rms: activity.noise_floor_rms,
    })
}

/// Stop capturing microphone audio and transcribe it according to `config.stt_provider`.
pub fn stop_mic_and_transcribe(config: &AddonConfig, cache_dir: &Path) -> Result<String, String> {
    stop_mic_and_transcribe_detailed(config, cache_dir).map(|res| res.heard_text)
}

/// Stop capturing microphone audio, transcribe it, and return diagnostic capture metadata.
pub fn stop_mic_and_transcribe_detailed(
    config: &AddonConfig,
    cache_dir: &Path,
) -> Result<MicTranscribeResult, String> {
    if config.stt_provider == SttProvider::NativeMultimodalAudio {
        let clip = stop_mic_capture_wav(cache_dir)?;
        return Ok(MicTranscribeResult {
            heard_text: if clip.is_speech_like {
                "[Audio captured for native multimodal API]".to_string()
            } else {
                String::new()
            },
            capture_summary: clip.capture_summary,
            speech_detected: clip.is_speech_like,
            speech_peak_rms: f64::from(clip.peak_abs),
            noise_floor_rms: f64::from(clip.rms),
        });
    }

    let wav_path = cache_dir.join("voice_capture.wav");
    #[cfg(windows)]
    let _info = win_audio::wavein_stop_and_save(&wav_path)?;
    transcribe_saved_wav_detailed(config, &wav_path)
}

/// Synthesize a 16-bit PCM WAV clip for `swofty::radio::post`.
pub fn synthesize_radio_wav(
    config: &AddonConfig,
    cache_dir: &Path,
    text: &str,
) -> Result<Option<Vec<u8>>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    std::fs::create_dir_all(cache_dir).map_err(|e| format!("failed to create cache dir: {e}"))?;

    match config.tts_provider {
        TtsProvider::TextOnly => Ok(None),
        TtsProvider::OpenaiCompatible => synthesize_openai_tts(config, text).map(Some),
        TtsProvider::WindowsSapi => synthesize_windows_sapi(
            cache_dir,
            text,
            &config.engineer_language,
            config.tts_rate,
            &config.tts_local_voice,
        ),
    }
}

fn transcribe_openai_compatible(config: &AddonConfig, wav_path: &Path) -> Result<String, String> {
    if config.stt_base_url.is_empty() || config.stt_api_key.is_empty() {
        return Err("STT base URL or API key is empty.".to_string());
    }
    let wav_bytes = std::fs::read(wav_path)
        .map_err(|e| format!("failed to read captured wav {}: {e}", wav_path.display()))?;
    if wav_bytes.len() <= 44 {
        return Ok(String::new());
    }

    let boundary = "----F1AiEngineerAudioBoundary98765";
    let mut body = Vec::with_capacity(wav_bytes.len() + 512);
    let model = if config.stt_model.is_empty() {
        "whisper-1"
    } else {
        &config.stt_model
    };
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\n{model}\r\n"
        )
        .as_bytes(),
    );
    if !config.engineer_language.is_empty() {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"language\"\r\n\r\n{}\r\n",
                config.engineer_language
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"radio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(&wav_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let url = format!(
        "{}/audio/transcriptions",
        config.stt_base_url.trim_end_matches('/')
    );
    let resp = ureq::post(&url)
        .timeout(std::time::Duration::from_secs(15))
        .set("Authorization", &format!("Bearer {}", config.stt_api_key))
        .set(
            "Content-Type",
            &format!("multipart/form-data; boundary={boundary}"),
        )
        .send_bytes(&body)
        .map_err(|e| format!("STT HTTP error: {e}"))?;

    let val: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("STT JSON parse error: {e}"))?;
    Ok(val["text"].as_str().unwrap_or_default().trim().to_string())
}

fn transcribe_whisper_cli(config: &AddonConfig, wav_path: &Path) -> Result<String, String> {
    if config.whisper_cli_cmd.is_empty() {
        return Err(
            "whisper_cli_cmd is not configured (expected `whisper-cli.exe|model.bin`).".to_string(),
        );
    }
    let (exe, model) = config.whisper_cli_cmd.split_once('|').ok_or_else(|| {
        "whisper_cli_cmd must be formatted as `<exe_path>|<model_path>`".to_string()
    })?;
    let mut cmd = std::process::Command::new(exe.trim());
    cmd.args([
        "-m",
        model.trim(),
        "-f",
        &wav_path.display().to_string(),
        "-l",
        &config.engineer_language,
        "--no-timestamps",
    ])
    .stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW so whisper-cli.exe never flashes a console or steals focus from F1 25.
        cmd.creation_flags(0x0800_0000);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("failed to run whisper CLI: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "whisper CLI failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(windows)]
fn transcribe_windows_native(config: &AddonConfig, wav_path: &Path) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let culture = if config.engineer_language == "en" {
        "en-US"
    } else {
        "zh-CN"
    };
    let wav_str = wav_path.display().to_string().replace('\'', "''");
    let script = format!(
        r#"
Add-Type -AssemblyName System.Speech
$ci = [System.Globalization.CultureInfo]::GetCultureInfo('{culture}')
try {{
  $rec = New-Object System.Speech.Recognition.SpeechRecognitionEngine($ci)
}} catch {{
  $rec = New-Object System.Speech.Recognition.SpeechRecognitionEngine
}}
$rec.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar))
$rec.SetInputToWaveFile('{wav_str}')
$res = $rec.Recognize()
if ($res -ne $null) {{ [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Write-Output $res.Text }}
$rec.Dispose()
"#
    );
    let output = std::process::Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .output()
        .map_err(|e| format!("Windows STT failed to start: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "Windows STT failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(not(windows))]
fn transcribe_windows_native(_config: &AddonConfig, _wav_path: &Path) -> Result<String, String> {
    Ok(String::new())
}

fn synthesize_openai_tts(config: &AddonConfig, text: &str) -> Result<Vec<u8>, String> {
    if config.tts_base_url.is_empty() || config.tts_api_key.is_empty() {
        return Err("TTS base URL or API key is empty.".to_string());
    }
    let url = format!("{}/audio/speech", config.tts_base_url.trim_end_matches('/'));
    let model = if config.tts_model.is_empty() {
        "tts-1"
    } else {
        &config.tts_model
    };
    let voice = if config.tts_voice.is_empty() {
        "alloy"
    } else {
        &config.tts_voice
    };
    let resp = ureq::post(&url)
        .timeout(std::time::Duration::from_secs(15))
        .set("Authorization", &format!("Bearer {}", config.tts_api_key))
        .send_json(serde_json::json!({
            "model": model,
            "voice": voice,
            "input": text,
            "response_format": "wav"
        }))
        .map_err(|e| format!("TTS HTTP error: {e}"))?;

    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut resp.into_reader(), &mut bytes)
        .map_err(|e| format!("TTS read error: {e}"))?;
    Ok(bytes)
}

#[cfg(windows)]
fn synthesize_windows_sapi(
    cache_dir: &Path,
    text: &str,
    language: &str,
    tts_rate: i8,
    local_voice: &str,
) -> Result<Option<Vec<u8>>, String> {
    use std::os::windows::process::CommandExt;
    use std::sync::atomic::{AtomicU64, Ordering};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    static TTS_TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

    let seq = TTS_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let out_wav = cache_dir.join(format!("tts_reply_{pid}_{seq}.wav"));
    let txt_file = cache_dir.join(format!("tts_input_{pid}_{seq}.txt"));
    std::fs::write(&txt_file, text.as_bytes())
        .map_err(|e| format!("failed to write tts input: {e}"))?;

    let rate = tts_rate.clamp(-10, 10);
    let voice_prefix = if language == "en" { "en-" } else { "zh-" };
    let wav_str = out_wav.display().to_string().replace('\'', "''");
    let txt_str = txt_file.display().to_string().replace('\'', "''");
    let trimmed_voice = local_voice.trim();

    // If the user picked a Windows 10/11 OneCore voice (`onecore:<DisplayName>`),
    // synthesize via WinRT SpeechSynthesizer and fall back to SAPI if unavailable.
    if let Some(onecore_name) = trimmed_voice.strip_prefix("onecore:") {
        let speaking_rate = (1.0 + f64::from(rate) * 0.12).clamp(0.5, 2.0);
        let escaped_name = onecore_name.trim().replace('\'', "''");
        let onecore_script = format!(
            r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {{
  $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
}})[0]
function Await-WinRT($op, $resultType) {{
  $asTask = $asTaskGeneric.MakeGenericMethod($resultType)
  $netTask = $asTask.Invoke($null, @($op))
  $netTask.Wait(-1) | Out-Null
  $netTask.Result
}}
[Windows.Media.SpeechSynthesis.SpeechSynthesizer, Windows.Media.SpeechSynthesis, ContentType = WindowsRuntime] | Out-Null
$synth = New-Object Windows.Media.SpeechSynthesis.SpeechSynthesizer
$v = [Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices | Where-Object {{ $_.DisplayName -eq '{escaped_name}' }} | Select-Object -First 1
if ($v -eq $null) {{
  $v = [Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices | Where-Object {{ $_.DisplayName -like '*{escaped_name}*' }} | Select-Object -First 1
}}
if ($v -ne $null) {{ $synth.Voice = $v }}
try {{ $synth.Options.SpeakingRate = {speaking_rate:.2} }} catch {{}}
$text = [System.IO.File]::ReadAllText('{txt_str}', [System.Text.Encoding]::UTF8)
$stream = Await-WinRT ($synth.SynthesizeTextToStreamAsync($text)) ([Windows.Media.SpeechSynthesis.SpeechSynthesisStream])
$inStream = [System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($stream)
$outStream = [System.IO.File]::Create('{wav_str}')
try {{ $inStream.CopyTo($outStream) }} finally {{
  $outStream.Dispose()
  $inStream.Dispose()
  $stream.Dispose()
  $synth.Dispose()
}}
"#
        );
        if let Ok(output) = std::process::Command::new("powershell.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &onecore_script,
            ])
            .output()
            && output.status.success()
            && let Ok(bytes) = std::fs::read(&out_wav)
            && bytes.len() > 44
        {
            let _ = std::fs::remove_file(&txt_file);
            let _ = std::fs::remove_file(&out_wav);
            return Ok(Some(bytes));
        }
        let _ = std::fs::remove_file(&out_wav);
    }

    let escaped_sapi_voice = trimmed_voice
        .strip_prefix("onecore:")
        .unwrap_or(trimmed_voice)
        .replace('\'', "''");
    let script = format!(
        r#"
Add-Type -AssemblyName System.Speech
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
$voices = $s.GetInstalledVoices() | Where-Object {{ $_.Enabled }}
$match = $null
$wanted = '{escaped_sapi_voice}'
if ($wanted -ne '') {{
  $match = $voices | Where-Object {{ $_.VoiceInfo.Name -eq $wanted }} | Select-Object -First 1
  if ($match -eq $null) {{
    $match = $voices | Where-Object {{ $_.VoiceInfo.Name -like "*$wanted*" }} | Select-Object -First 1
  }}
}}
if ($match -eq $null) {{
  $match = $voices | Where-Object {{ $_.VoiceInfo.Culture.Name.StartsWith('{voice_prefix}', [System.StringComparison]::OrdinalIgnoreCase) }} | Select-Object -First 1
}}
if ($match -ne $null) {{ $s.SelectVoice($match.VoiceInfo.Name) }}
$fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(24000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
$s.SetOutputToWaveFile('{wav_str}', $fmt)
$s.Rate = {rate}
$text = [System.IO.File]::ReadAllText('{txt_str}', [System.Text.Encoding]::UTF8)
$s.Speak($text)
$s.Dispose()
"#
    );
    let output = std::process::Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .output()
        .map_err(|e| {
            let _ = std::fs::remove_file(&txt_file);
            let _ = std::fs::remove_file(&out_wav);
            format!("Windows SAPI TTS failed: {e}")
        })?;
    let bytes = if output.status.success() {
        std::fs::read(&out_wav).ok()
    } else {
        None
    };
    let _ = std::fs::remove_file(&txt_file);
    let _ = std::fs::remove_file(&out_wav);
    Ok(bytes.filter(|b| b.len() > 44))
}

#[cfg(not(windows))]
fn synthesize_windows_sapi(
    _cache_dir: &Path,
    _text: &str,
    _language: &str,
    _tts_rate: i8,
    _local_voice: &str,
) -> Result<Option<Vec<u8>>, String> {
    Ok(None)
}

#[cfg(windows)]
mod win_audio {
    use std::path::{Path, PathBuf};
    use std::sync::{OnceLock, mpsc};
    use std::time::Duration;

    use super::build_pcm16_mono_wav;

    const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
    const WAVE_FORMAT_PCM: u16 = 1;
    const CALLBACK_NULL: u32 = 0;
    const WHDR_DONE: u32 = 0x0000_0001;
    const SAMPLE_RATE: u32 = 16_000;
    const BYTES_PER_SEC: usize = 32_000;
    const BUF_COUNT: usize = 4;
    const BUF_BYTES: usize = 3_200; // 100 ms @ 16 kHz, 16-bit mono
    const MAX_PCM_BYTES: usize = BYTES_PER_SEC * 60;

    #[repr(C, packed)]
    struct WaveFormatEx {
        w_format_tag: u16,
        n_channels: u16,
        n_samples_per_sec: u32,
        n_avg_bytes_per_sec: u32,
        n_block_align: u16,
        w_bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct WaveHdr {
        lp_data: *mut u8,
        dw_buffer_length: u32,
        dw_bytes_recorded: u32,
        dw_user: usize,
        dw_flags: u32,
        dw_loops: u32,
        lp_next: *mut WaveHdr,
        reserved: usize,
    }

    const _: () = assert!(std::mem::size_of::<WaveFormatEx>() == 18);
    #[cfg(target_pointer_width = "64")]
    const _: () = assert!(std::mem::size_of::<WaveHdr>() == 48);

    #[link(name = "winmm")]
    unsafe extern "system" {
        fn waveInGetNumDevs() -> u32;
        fn waveInOpen(
            phwi: *mut usize,
            u_device_id: u32,
            pwfx: *const WaveFormatEx,
            dw_callback: usize,
            dw_instance: usize,
            fdw_open: u32,
        ) -> u32;
        fn waveInPrepareHeader(hwi: usize, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveInUnprepareHeader(hwi: usize, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveInAddBuffer(hwi: usize, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveInStart(hwi: usize) -> u32;
        fn waveInStop(hwi: usize) -> u32;
        fn waveInReset(hwi: usize) -> u32;
        fn waveInClose(hwi: usize) -> u32;
    }

    pub struct MicCaptureInfo {
        pub duration_ms: u64,
        #[allow(dead_code)]
        pub peak_abs: u16,
    }

    enum AudioCmd {
        Start {
            wav_path: PathBuf,
            vad_silence_ms: Option<u16>,
            on_vad_stop: Option<super::VadAutoStopCallback>,
            reply: mpsc::Sender<Result<(), String>>,
        },
        StopAndSave {
            path: PathBuf,
            reply: mpsc::Sender<Result<MicCaptureInfo, String>>,
        },
    }

    fn describe_mmresult(code: u32) -> &'static str {
        match code {
            2 => "MMSYSERR_BADDEVICEID (no matching mic device)",
            4 => "MMSYSERR_ALLOCATED (microphone busy in exclusive mode)",
            6 => "MMSYSERR_NODRIVER (no audio capture driver)",
            11 => "MMSYSERR_INVALPARAM",
            32 => "WAVERR_BADFORMAT (16kHz 16-bit mono unsupported)",
            _ => "WinMM error",
        }
    }

    struct ActiveVad {
        state: super::LiveVadState,
        wav_path: PathBuf,
        on_stop: Option<super::VadAutoStopCallback>,
    }

    struct CaptureSession {
        hwi: usize,
        buffers: Box<[[u8; BUF_BYTES]]>,
        headers: Box<[WaveHdr]>,
        prepared: [bool; BUF_COUNT],
        next_idx: usize,
        pcm: Vec<u8>,
        vad: Option<ActiveVad>,
    }

    impl CaptureSession {
        fn start(
            wav_path: PathBuf,
            vad_silence_ms: Option<u16>,
            on_vad_stop: Option<super::VadAutoStopCallback>,
        ) -> Result<Self, String> {
            let num_devs = unsafe { waveInGetNumDevs() };
            if num_devs == 0 {
                return Err(
                    "No Windows microphone input device detected (waveInGetNumDevs = 0)."
                        .to_string(),
                );
            }

            let wfx = WaveFormatEx {
                w_format_tag: WAVE_FORMAT_PCM,
                n_channels: 1,
                n_samples_per_sec: SAMPLE_RATE,
                n_avg_bytes_per_sec: BYTES_PER_SEC as u32,
                n_block_align: 2,
                w_bits_per_sample: 16,
                cb_size: 0,
            };

            let mut hwi: usize = 0;
            let rc = unsafe { waveInOpen(&mut hwi, WAVE_MAPPER, &wfx, 0, 0, CALLBACK_NULL) };
            if rc != 0 || hwi == 0 {
                return Err(format!(
                    "waveInOpen failed (code {rc}: {})",
                    describe_mmresult(rc)
                ));
            }

            let mut buffers: Box<[[u8; BUF_BYTES]]> =
                vec![[0u8; BUF_BYTES]; BUF_COUNT].into_boxed_slice();
            let headers: Box<[WaveHdr]> = buffers
                .iter_mut()
                .map(|buf| WaveHdr {
                    lp_data: buf.as_mut_ptr(),
                    dw_buffer_length: BUF_BYTES as u32,
                    dw_bytes_recorded: 0,
                    dw_user: 0,
                    dw_flags: 0,
                    dw_loops: 0,
                    lp_next: std::ptr::null_mut(),
                    reserved: 0,
                })
                .collect::<Vec<_>>()
                .into_boxed_slice();

            let vad = match (vad_silence_ms, on_vad_stop) {
                (Some(ms), Some(cb)) => Some(ActiveVad {
                    state: super::LiveVadState::new(ms),
                    wav_path,
                    on_stop: Some(cb),
                }),
                _ => None,
            };

            let mut session = Self {
                hwi,
                buffers,
                headers,
                prepared: [false; BUF_COUNT],
                next_idx: 0,
                pcm: Vec::with_capacity(BYTES_PER_SEC * 4),
                vad,
            };

            let hdr_size = std::mem::size_of::<WaveHdr>() as u32;
            for i in 0..BUF_COUNT {
                let ptr: *mut WaveHdr = &mut session.headers[i];
                let prep_rc = unsafe { waveInPrepareHeader(session.hwi, ptr, hdr_size) };
                if prep_rc != 0 {
                    session.close_now();
                    return Err(format!("waveInPrepareHeader failed (code {prep_rc})"));
                }
                session.prepared[i] = true;
                let add_rc = unsafe { waveInAddBuffer(session.hwi, ptr, hdr_size) };
                if add_rc != 0 {
                    session.close_now();
                    return Err(format!("waveInAddBuffer failed (code {add_rc})"));
                }
            }

            let start_rc = unsafe { waveInStart(session.hwi) };
            if start_rc != 0 {
                session.close_now();
                return Err(format!(
                    "waveInStart failed (code {start_rc}: {})",
                    describe_mmresult(start_rc)
                ));
            }
            Ok(session)
        }

        /// Drain completed WinMM ring buffers and return `true` if real-time VAD detected end-of-speech.
        fn drain_ready(&mut self) -> bool {
            let hdr_size = std::mem::size_of::<WaveHdr>() as u32;
            let mut vad_triggered = false;
            for _ in 0..BUF_COUNT {
                let idx = self.next_idx;
                let hdr_ptr: *mut WaveHdr = &mut self.headers[idx];
                let flags = unsafe { std::ptr::read_volatile(&(*hdr_ptr).dw_flags) };
                if (flags & WHDR_DONE) == 0 {
                    break;
                }
                let recorded = (unsafe { std::ptr::read_volatile(&(*hdr_ptr).dw_bytes_recorded) }
                    as usize)
                    .min(BUF_BYTES);
                if recorded > 0 && self.pcm.len() < MAX_PCM_BYTES {
                    let take = recorded.min(MAX_PCM_BYTES - self.pcm.len());
                    let chunk = &self.buffers[idx][..take];
                    self.pcm.extend_from_slice(chunk);
                    if let Some(vad) = self.vad.as_mut() {
                        let chunk_ms =
                            ((take as u64) * 1000 / (BYTES_PER_SEC as u64)).max(1) as u32;
                        if vad.state.observe_chunk(chunk, chunk_ms) {
                            vad_triggered = true;
                        }
                    }
                }
                unsafe {
                    std::ptr::write_volatile(&mut (*hdr_ptr).dw_bytes_recorded, 0);
                }
                let rc = unsafe { waveInAddBuffer(self.hwi, hdr_ptr, hdr_size) };
                self.next_idx = (idx + 1) % BUF_COUNT;
                if rc != 0 {
                    break;
                }
            }
            vad_triggered
        }

        fn finish_and_save(mut self, path: &Path) -> Result<MicCaptureInfo, String> {
            let _ = self.drain_ready();
            unsafe {
                let _ = waveInStop(self.hwi);
                let _ = waveInReset(self.hwi);
            }
            // Collect any partially filled buffers returned by waveInReset in chronological ring order.
            for offset in 0..BUF_COUNT {
                let idx = (self.next_idx + offset) % BUF_COUNT;
                let hdr_ptr: *const WaveHdr = &self.headers[idx];
                let recorded = (unsafe { std::ptr::read_volatile(&(*hdr_ptr).dw_bytes_recorded) }
                    as usize)
                    .min(BUF_BYTES);
                if recorded > 0 && self.pcm.len() < MAX_PCM_BYTES {
                    let take = recorded.min(MAX_PCM_BYTES - self.pcm.len());
                    self.pcm.extend_from_slice(&self.buffers[idx][..take]);
                }
            }
            self.close_now();

            if self.pcm.is_empty() {
                return Err(
                    "No microphone audio captured (0 bytes) — check Windows microphone privacy or default input device."
                        .to_string(),
                );
            }

            let mut peak_abs: u16 = 0;
            let (chunks, _) = self.pcm.as_chunks::<2>();
            for &chunk in chunks {
                let sample = i16::from_le_bytes(chunk);
                let mag = sample.unsigned_abs().min(32767);
                if mag > peak_abs {
                    peak_abs = mag;
                }
            }
            let duration_ms = ((self.pcm.len() as u64) * 1000) / (BYTES_PER_SEC as u64);
            let wav_bytes = build_pcm16_mono_wav(SAMPLE_RATE, &self.pcm);
            std::fs::write(path, &wav_bytes)
                .map_err(|e| format!("failed to write {}: {e}", path.display()))?;

            Ok(MicCaptureInfo {
                duration_ms,
                peak_abs,
            })
        }

        fn close_now(&mut self) {
            if self.hwi == 0 {
                return;
            }
            let hdr_size = std::mem::size_of::<WaveHdr>() as u32;
            unsafe {
                let _ = waveInReset(self.hwi);
                for i in 0..BUF_COUNT {
                    if self.prepared[i] {
                        let ptr: *mut WaveHdr = &mut self.headers[i];
                        let _ = waveInUnprepareHeader(self.hwi, ptr, hdr_size);
                        self.prepared[i] = false;
                    }
                }
                let _ = waveInClose(self.hwi);
            }
            self.hwi = 0;
        }
    }

    impl Drop for CaptureSession {
        fn drop(&mut self) {
            self.close_now();
        }
    }

    fn worker_tx() -> &'static mpsc::Sender<AudioCmd> {
        static TX: OnceLock<mpsc::Sender<AudioCmd>> = OnceLock::new();
        TX.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<AudioCmd>();
            let _ = std::thread::Builder::new()
                .name("f1-mic-capture".to_string())
                .spawn(move || audio_worker_loop(rx));
            tx
        })
    }

    fn audio_worker_loop(rx: mpsc::Receiver<AudioCmd>) {
        let mut active: Option<CaptureSession> = None;
        loop {
            let cmd = if let Some(sess) = active.as_mut() {
                if sess.drain_ready() {
                    if let Some(mut finished_sess) = active.take()
                        && let Some(mut vad) = finished_sess.vad.take()
                        && let Some(cb) = vad.on_stop.take()
                    {
                        let save_res = finished_sess
                            .finish_and_save(&vad.wav_path)
                            .map(|info| info.duration_ms);
                        let _ = std::thread::Builder::new()
                            .name("f1-vad-autostop".to_string())
                            .spawn(move || cb(save_res));
                    }
                    continue;
                }
                match rx.recv_timeout(Duration::from_millis(20)) {
                    Ok(c) => c,
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match rx.recv() {
                    Ok(c) => c,
                    Err(_) => break,
                }
            };

            match cmd {
                AudioCmd::Start {
                    wav_path,
                    vad_silence_ms,
                    on_vad_stop,
                    reply,
                } => {
                    // Close any stale session if a previous Stop notification was missed.
                    if let Some(mut prev) = active.take() {
                        prev.close_now();
                    }
                    match CaptureSession::start(wav_path, vad_silence_ms, on_vad_stop) {
                        Ok(sess) => {
                            active = Some(sess);
                            let _ = reply.send(Ok(()));
                        }
                        Err(err) => {
                            let _ = reply.send(Err(err));
                        }
                    }
                }
                AudioCmd::StopAndSave { path, reply } => {
                    let res = match active.take() {
                        Some(sess) => sess.finish_and_save(&path),
                        None => {
                            Err("Microphone capture was not active when Talk stopped.".to_string())
                        }
                    };
                    let _ = reply.send(res);
                }
            }
        }
        if let Some(mut prev) = active.take() {
            prev.close_now();
        }
    }

    pub fn wavein_start_recording(
        wav_path: PathBuf,
        vad_silence_ms: Option<u16>,
        on_vad_stop: Option<super::VadAutoStopCallback>,
    ) -> Result<(), String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        worker_tx()
            .send(AudioCmd::Start {
                wav_path,
                vad_silence_ms,
                on_vad_stop,
                reply: reply_tx,
            })
            .map_err(|_| "Mic capture worker thread is not running.".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(3))
            .map_err(|_| "Timed out starting Windows microphone capture.".to_string())?
    }

    pub fn wavein_stop_and_save(path: &Path) -> Result<MicCaptureInfo, String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        worker_tx()
            .send(AudioCmd::StopAndSave {
                path: path.to_path_buf(),
                reply: reply_tx,
            })
            .map_err(|_| "Mic capture worker thread is not running.".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(3))
            .map_err(|_| "Timed out stopping Windows microphone capture.".to_string())?
    }
}

#[derive(Debug, Clone, Copy)]
struct SpeechActivity {
    detected: bool,
    peak_frame_rms: f64,
    noise_floor_rms: f64,
    active_frames: usize,
    threshold: f64,
}

/// Cheap energy VAD over 20 ms frames. Prevents Whisper hallucinations on quiet
/// windows and lets the native DLL suppress false "not recognised" prompts after
/// the engineer finishes speaking.
fn analyze_speech(samples: &[i16], sample_rate: u32) -> SpeechActivity {
    let frame_len = ((sample_rate as usize) * 20 / 1000).max(1);
    let mut frame_rms = Vec::new();
    for frame in samples.chunks_exact(frame_len) {
        let mean = frame.iter().map(|&s| f64::from(s)).sum::<f64>() / frame_len as f64;
        let power = frame
            .iter()
            .map(|&s| {
                let d = f64::from(s) - mean;
                d * d
            })
            .sum::<f64>()
            / frame_len as f64;
        frame_rms.push(power.sqrt());
    }
    if frame_rms.is_empty() {
        return SpeechActivity {
            detected: false,
            peak_frame_rms: 0.0,
            noise_floor_rms: 0.0,
            active_frames: 0,
            threshold: 0.0,
        };
    }
    let mut sorted = frame_rms.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let noise_floor = sorted[sorted.len() / 5];
    let peak = *sorted.last().unwrap_or(&0.0);
    let threshold = (noise_floor * 2.8).max(350.0);
    let speech_frames = frame_rms.iter().filter(|&&rms| rms > threshold).count();
    SpeechActivity {
        detected: speech_frames >= 4,
        peak_frame_rms: peak,
        noise_floor_rms: noise_floor,
        active_frames: speech_frames,
        threshold,
    }
}

/// Convert Traditional Chinese characters to Simplified Chinese on Windows via
/// Win32 `LCMapStringEx(LCMAP_SIMPLIFIED_CHINESE)` plus explicit normalization
/// for ambiguous/merged forms skipped by Windows (e.g. 後->后, 麼->么, 裡->里).
#[cfg(windows)]
pub(crate) fn to_simplified_chinese(text: &str) -> String {
    if text.is_empty() || text.is_ascii() {
        return text.to_string();
    }
    const LCMAP_SIMPLIFIED_CHINESE: u32 = 0x0200_0000;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LCMapStringEx(
            lpLocaleName: *const u16,
            dwMapFlags: u32,
            lpSrcStr: *const u16,
            cchSrc: i32,
            lpDestStr: *mut u16,
            cchDest: i32,
            lpVersionInformation: *mut std::ffi::c_void,
            lpReserved: *mut std::ffi::c_void,
            sortHandle: usize,
        ) -> i32;
    }

    let locale: Vec<u16> = "zh-CN".encode_utf16().chain(std::iter::once(0)).collect();
    let src: Vec<u16> = text.encode_utf16().collect();
    let Ok(src_len) = i32::try_from(src.len()) else {
        return text.to_string();
    };
    let out_len = unsafe {
        LCMapStringEx(
            locale.as_ptr(),
            LCMAP_SIMPLIFIED_CHINESE,
            src.as_ptr(),
            src_len,
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        )
    };
    if out_len <= 0 {
        return text.to_string();
    }
    let mut dst = vec![0u16; out_len as usize];
    let written = unsafe {
        LCMapStringEx(
            locale.as_ptr(),
            LCMAP_SIMPLIFIED_CHINESE,
            src.as_ptr(),
            src_len,
            dst.as_mut_ptr(),
            out_len,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        )
    };
    if written <= 0 {
        return text.to_string();
    }
    dst.truncate(written as usize);
    for ch in &mut dst {
        *ch = match *ch {
            0x5F8C => 0x540E, // 後 -> 后
            0x9EBC | 0x9EBD => 0x4E48, // 麼/麽 -> 么
            0x88E1 | 0x88CF => 0x91CC, // 裡/裏 -> 里
            0x81FA | 0x6AAF | 0x98B1 => 0x53F0, // 臺/檯/颱 -> 台
            0x4E7E => 0x5E72, // 乾 -> 干
            0x88FD => 0x5236, // 製 -> 制
            0x6E96 => 0x51C6, // 準 -> 准
            0x885D => 0x51B2, // 衝 -> 冲
            0x9B06 => 0x677E, // 鬆 -> 松
            0x9EB5 => 0x9762, // 麵 -> 面
            0x767C => 0x53D1, // 發 -> 发
            0x8907 => 0x590D, // 複 -> 复
            0x5283 => 0x5212, // 劃 -> 划
            0x96BB => 0x53EA, // 隻 -> 只
            0x4F48 => 0x5E03, // 佈 -> 布
            0x4F54 => 0x5360, // 佔 -> 占
            0x65BC => 0x4E8E, // 於 -> 于
            0x4FC2 => 0x7CFB, // 係 -> 系
            0x4E26 => 0x5E76, // 並 -> 并
            0x8FF4 => 0x56DE, // 迴 -> 回
            0x96F2 => 0x4E91, // 雲 -> 云
            0x76E1 => 0x5C3D, // 盡 -> 尽
            0x7BC4 => 0x8303, // 範 -> 范
            0x9918 => 0x4F59, // 餘 -> 余
            0x9B25 => 0x6597, // 鬥 -> 斗
            0x66C6 | 0x6B77 => 0x5386, // 曆/歷 -> 历
            0x79A6 => 0x5FA1, // 禦 -> 御
            0x6607 => 0x5347, // 昇 -> 升
            0x904A => 0x6E38, // 遊 -> 游
            0x8A3B => 0x6CE8, // 註 -> 注
            0x8B49 => 0x8BC1, // 證 -> 证
            0x63A1 => 0x91C7, // 採 -> 采
            0x7DFB => 0x81F4, // 緻 -> 致
            0x9858 => 0x613F, // 願 -> 愿
            0x9069 => 0x9002, // 適 -> 适
            0x5925 => 0x4F19, // 夥 -> 伙
            0x98B3 => 0x522E, // 颳 -> 刮
            0x5F46 => 0x522B, // 彆 -> 别
            0x9336 => 0x8868, // 錶 -> 表
            0x5F59 => 0x6C47, // 彙 -> 汇
            0x5FB5 => 0x5F81, // 徵 -> 征
            0x7E96 => 0x7EA4, // 纖 -> 纤
            0x9B31 => 0x90C1, // 鬱 -> 郁
            0x919C => 0x4E11, // 醜 -> 丑
            0x7A40 => 0x8C37, // 穀 -> 谷
            0x6368 => 0x820D, // 捨 -> 舍
            0x6372 => 0x5377, // 捲 -> 卷
            0x95C6 => 0x677F, // 闆 -> 板
            0x860B => 0x82F9, // 蘋 -> 苹
            0x9E79 => 0x54B8, // 鹹 -> 咸
            0x5687 => 0x5413, // 嚇 -> 吓
            0x9AD2 | 0x81DF => 0x810F, // 髒/臟 -> 脏
            0x934A => 0x94FE, // 鍊 -> 链
            0x8A17 => 0x6258, // 託 -> 托
            0x8B9A => 0x8D5E, // 讚 -> 赞
            0x5690 => 0x5C1D, // 嚐 -> 尝
            0x9031 => 0x5468, // 週 -> 周
            other => other,
        };
    }
    String::from_utf16(&dst).unwrap_or_else(|_| text.to_string())
}

#[cfg(not(windows))]
pub(crate) fn to_simplified_chinese(text: &str) -> String {
    text.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn background_noise(samples: usize) -> Vec<i16> {
        let mut state: u32 = 0x1234_5678;
        (0..samples)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (((state >> 16) as i32 - 32_768) / 400) as i16
            })
            .collect()
    }

    #[test]
    fn silence_is_not_detected_as_speech() {
        let activity = analyze_speech(&vec![0i16; 32_000], 16_000);
        assert!(!activity.detected);
        assert_eq!(activity.active_frames, 0);
    }

    #[test]
    fn speech_energy_burst_is_detected() {
        let mut samples = background_noise(24_000);
        for (index, sample) in samples.iter_mut().enumerate().skip(6_400).take(6_400) {
            let t = (index - 6_400) as f32 / 16_000.0;
            let envelope = (std::f32::consts::PI * t / 0.4).sin().max(0.0);
            let wave = (2.0 * std::f32::consts::PI * 220.0 * t).sin();
            *sample = (*sample as f32 + 8_000.0 * envelope * wave) as i16;
        }
        let activity = analyze_speech(&samples, 16_000);
        assert!(activity.detected);
        assert!(activity.active_frames >= 4);
    }

    #[test]
    fn short_transient_is_not_treated_as_speech() {
        let mut samples = background_noise(24_000);
        for (index, sample) in samples.iter_mut().enumerate().skip(6_400).take(480) {
            let t = (index - 6_400) as f32 / 16_000.0;
            let wave = (2.0 * std::f32::consts::PI * 220.0 * t).sin();
            *sample = (*sample as f32 + 8_000.0 * wave) as i16;
        }
        let activity = analyze_speech(&samples, 16_000);
        assert!(!activity.detected);
    }

    #[cfg(windows)]
    #[test]
    fn converts_traditional_whisper_transcripts_to_simplified() {
        assert_eq!(to_simplified_chinese("還有多少圈雨才會停"), "还有多少圈雨才会停");
        assert_eq!(to_simplified_chinese("接下來的天氣怎麼樣"), "接下来的天气怎么样");
        assert_eq!(to_simplified_chinese("我現在的賽車調校要動嗎?"), "我现在的赛车调校要动吗?");
        assert_eq!(
            to_simplified_chinese("雨勢約15分鐘後轉小，45分鐘後停；目前第17圈，剩5圈，先保持中性胎節奏。"),
            "雨势约15分钟后转小，45分钟后停；目前第17圈，剩5圈，先保持中性胎节奏。"
        );
        assert_eq!(
            to_simplified_chinese("後面剩餘油量準備發車，進站製動別太鬆，賽道裡底闆沒磕"),
            "后面剩余油量准备发车，进站制动别太松，赛道里底板没磕"
        );
    }
}
