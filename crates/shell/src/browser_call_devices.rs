use futures_channel::oneshot;
use js_sys::{Array, Reflect};
use matrix_workspace_core::{
    CallDevice, CallDeviceBackend, CallDeviceCheck, CallDeviceError, CallDeviceFuture,
    CallDeviceInventory, CallDeviceKind, CallDeviceSample,
};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AnalyserNode, AudioContext, CanvasRenderingContext2d, ConstrainDomStringParameters,
    DomException, HtmlCanvasElement, HtmlVideoElement, MediaDeviceInfo, MediaDeviceKind,
    MediaDevices, MediaStream, MediaStreamAudioSourceNode, MediaStreamConstraints,
    MediaStreamTrack, MediaStreamTrackState, MediaTrackConstraints,
};

pub(crate) struct BrowserCallDevices;

impl CallDeviceBackend for BrowserCallDevices {
    fn devices(&self) -> CallDeviceFuture<CallDeviceInventory> {
        Box::pin(async {
            let devices = media_devices()?;
            let result = JsFuture::from(devices.enumerate_devices().map_err(media_error)?)
                .await
                .map_err(media_error)?;
            let document = web_sys::window()
                .and_then(|window| window.document())
                .ok_or(CallDeviceError::Unavailable)?;
            let audio = document.create_element("audio").map_err(media_error)?;
            let can_select_speaker =
                Reflect::get(&audio, &"setSinkId".into()).is_ok_and(|method| method.is_function());
            Ok(CallDeviceInventory {
                devices: Array::from(&result)
                    .iter()
                    .filter_map(device_info)
                    .collect(),
                can_select_speaker,
                can_preview_camera: true,
            })
        })
    }

    fn check(
        &self,
        kind: CallDeviceKind,
        id: Option<String>,
    ) -> CallDeviceFuture<Box<dyn CallDeviceCheck>> {
        let (send, receive) = oneshot::channel();
        // getUserMedia cannot be cancelled. Keep its promise observed so a stream
        // granted after the page closes still gets stopped.
        spawn_local(async move {
            let _ = send.send(open_check(kind, id.as_deref()).await);
        });
        Box::pin(async { receive.await.map_err(|_| CallDeviceError::Unavailable)? })
    }
}

fn media_devices() -> Result<MediaDevices, CallDeviceError> {
    web_sys::window()
        .ok_or(CallDeviceError::Unavailable)?
        .navigator()
        .media_devices()
        .map_err(media_error)
}

fn device_info(device: JsValue) -> Option<CallDevice> {
    let device = device.dyn_into::<MediaDeviceInfo>().ok()?;
    let id = device.device_id();
    if id.is_empty() || id == "default" || id == "communications" {
        return None;
    }
    let kind = match device.kind() {
        MediaDeviceKind::Audioinput => CallDeviceKind::Microphone,
        MediaDeviceKind::Videoinput => CallDeviceKind::Camera,
        MediaDeviceKind::Audiooutput => CallDeviceKind::Speaker,
        _ => return None,
    };
    let label = device.label();
    Some(CallDevice { kind, id, label })
}

fn media_error(value: JsValue) -> CallDeviceError {
    match value
        .dyn_ref::<DomException>()
        .map(DomException::name)
        .as_deref()
    {
        Some("NotAllowedError" | "SecurityError") => CallDeviceError::PermissionDenied,
        Some("NotFoundError" | "OverconstrainedError") => CallDeviceError::Missing,
        _ => CallDeviceError::Unavailable,
    }
}

async fn open_check(
    kind: CallDeviceKind,
    id: Option<&str>,
) -> Result<Box<dyn CallDeviceCheck>, CallDeviceError> {
    let constraints = MediaStreamConstraints::new();
    let track = MediaTrackConstraints::new();
    if let Some(id) = id {
        let device = ConstrainDomStringParameters::new();
        device.set_exact_str(id);
        track.set_device_id_constrain_dom_string_parameters(&device);
    }
    let audio = match kind {
        CallDeviceKind::Microphone => {
            constraints.set_audio_media_track_constraints(&track);
            Some(AudioContext::new().map_err(media_error)?)
        }
        CallDeviceKind::Camera => {
            constraints.set_video_media_track_constraints(&track);
            None
        }
        CallDeviceKind::Speaker => return Err(CallDeviceError::Unavailable),
    };
    let mut check = BrowserCheck {
        stream: None,
        audio,
        input: None,
    };
    let devices = media_devices()?;
    let stream = JsFuture::from(
        devices
            .get_user_media_with_constraints(&constraints)
            .map_err(media_error)?,
    )
    .await
    .map_err(media_error)?
    .dyn_into::<MediaStream>()
    .map_err(media_error)?;
    // MediaStream.clone() creates new tracks. Keep the stream from getUserMedia
    // so the check can stop the same tracks it passes to Web Audio or video.
    let stream = check.stream.insert(stream);
    check.input = Some(match &check.audio {
        Some(context) => {
            let analyser = context.create_analyser().map_err(media_error)?;
            analyser.set_fft_size(512);
            let source = context
                .create_media_stream_source(stream)
                .map_err(media_error)?;
            source
                .connect_with_audio_node(&analyser)
                .map_err(media_error)?;
            let _resume = context.resume().map_err(media_error)?;
            BrowserInput::Microphone {
                analyser,
                _source: source,
            }
        }
        None => {
            let document = web_sys::window()
                .and_then(|window| window.document())
                .ok_or(CallDeviceError::Unavailable)?;
            let video = document
                .create_element("video")
                .map_err(media_error)?
                .dyn_into::<HtmlVideoElement>()
                .map_err(|_| CallDeviceError::Unavailable)?;
            video.set_muted(true);
            video
                .set_attribute("playsinline", "")
                .map_err(media_error)?;
            video.set_src_object(Some(stream));
            let canvas = document
                .create_element("canvas")
                .map_err(media_error)?
                .dyn_into::<HtmlCanvasElement>()
                .map_err(|_| CallDeviceError::Unavailable)?;
            let drawing = canvas
                .get_context("2d")
                .map_err(media_error)?
                .and_then(|context| context.dyn_into::<CanvasRenderingContext2d>().ok())
                .ok_or(CallDeviceError::Unavailable)?;
            JsFuture::from(video.play().map_err(media_error)?)
                .await
                .map_err(media_error)?;
            BrowserInput::Camera {
                video,
                canvas,
                drawing,
            }
        }
    });
    Ok(Box::new(check))
}

struct BrowserCheck {
    stream: Option<MediaStream>,
    audio: Option<AudioContext>,
    input: Option<BrowserInput>,
}

enum BrowserInput {
    Microphone {
        analyser: AnalyserNode,
        _source: MediaStreamAudioSourceNode,
    },
    Camera {
        video: HtmlVideoElement,
        canvas: HtmlCanvasElement,
        drawing: CanvasRenderingContext2d,
    },
}

impl CallDeviceCheck for BrowserCheck {
    fn sample(&mut self) -> Result<Option<CallDeviceSample>, CallDeviceError> {
        let stream = self.stream.as_ref().ok_or(CallDeviceError::Missing)?;
        let live = stream.get_tracks().iter().any(|track| {
            track
                .dyn_into::<MediaStreamTrack>()
                .is_ok_and(|track| track.ready_state() == MediaStreamTrackState::Live)
        });
        if !live {
            return Err(CallDeviceError::Missing);
        }

        match self.input.as_ref().ok_or(CallDeviceError::Unavailable)? {
            BrowserInput::Microphone { analyser, .. } => {
                let mut samples = [0.; 512];
                analyser.get_float_time_domain_data(&mut samples);
                let peak = samples.into_iter().map(f32::abs).fold(0., f32::max);
                Ok(Some(CallDeviceSample::Microphone(peak.min(1.))))
            }
            BrowserInput::Camera {
                video,
                canvas,
                drawing,
            } => {
                let video_width = video.video_width();
                let video_height = video.video_height();
                if video_width == 0 || video_height == 0 {
                    return Ok(None);
                }
                let scale = (320. / f64::from(video_width.max(video_height))).min(1.);
                let width = ((f64::from(video_width) * scale).round() as u32).max(1);
                let height = ((f64::from(video_height) * scale).round() as u32).max(1);
                if canvas.width() != width || canvas.height() != height {
                    canvas.set_width(width);
                    canvas.set_height(height);
                }
                drawing
                    .draw_image_with_html_video_element_and_dw_and_dh(
                        video,
                        0.,
                        0.,
                        width.into(),
                        height.into(),
                    )
                    .map_err(media_error)?;
                let rgba = drawing
                    .get_image_data(0., 0., width.into(), height.into())
                    .map_err(media_error)?
                    .data()
                    .0;
                Ok(Some(CallDeviceSample::Camera {
                    width,
                    height,
                    rgba,
                }))
            }
        }
    }
}

impl Drop for BrowserCheck {
    fn drop(&mut self) {
        if let Some(stream) = &self.stream {
            for track in stream
                .get_tracks()
                .iter()
                .filter_map(|track| track.dyn_into::<MediaStreamTrack>().ok())
            {
                track.stop();
            }
        }
        if let Some(BrowserInput::Camera { video, .. }) = &self.input {
            let _ = video.pause();
            video.set_src_object(None);
        }
        if let Some(audio) = &self.audio {
            let _ = audio.close();
        }
    }
}
