use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU32, Ordering},
};

use cpal::{
    Device, ErrorKind, FromSample, I24, SampleFormat, SizedSample, Stream, StreamConfig, U24,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use gpui_kit::BackgroundExecutor;
use matrix_workspace_core::{
    CallDevice, CallDeviceBackend, CallDeviceCheck, CallDeviceError, CallDeviceFuture,
    CallDeviceInventory, CallDeviceKind, CallDeviceSample,
};
#[cfg(not(target_os = "macos"))]
use nokhwa::utils::CameraIndex;

#[cfg(target_os = "macos")]
#[path = "macos_camera.rs"]
mod macos_camera;

pub(crate) struct NativeCallDevices {
    executor: BackgroundExecutor,
    #[cfg(target_os = "macos")]
    camera: macos_camera::MacCamera,
}

impl NativeCallDevices {
    pub(crate) fn new(executor: BackgroundExecutor) -> Self {
        Self {
            executor,
            #[cfg(target_os = "macos")]
            camera: macos_camera::MacCamera::default(),
        }
    }
}

impl CallDeviceBackend for NativeCallDevices {
    fn devices(&self) -> CallDeviceFuture<CallDeviceInventory> {
        Box::pin(self.executor.spawn(async {
            let host = cpal::default_host();
            let microphones = host.input_devices().ok().into_iter().flatten();
            let speakers = host.output_devices().ok().into_iter().flatten();
            let devices = microphones
                .filter_map(|device| audio_device(device, CallDeviceKind::Microphone))
                .chain(speakers.filter_map(|device| audio_device(device, CallDeviceKind::Speaker)))
                .chain(camera_devices())
                .collect();
            Ok(CallDeviceInventory {
                devices,
                can_select_speaker: true,
                can_preview_camera: cfg!(target_os = "macos"),
            })
        }))
    }

    fn check(
        &self,
        input: CallDeviceKind,
        id: Option<String>,
    ) -> CallDeviceFuture<Box<dyn CallDeviceCheck>> {
        #[cfg(target_os = "macos")]
        if input == CallDeviceKind::Camera {
            return self.camera.check(id);
        }
        let worker = self.executor.spawn(async move {
            if input != CallDeviceKind::Microphone {
                return Err(CallDeviceError::Unavailable);
            }
            open_microphone(id.as_deref())
        });
        Box::pin(async move { Ok(Box::new(worker.await?) as Box<dyn CallDeviceCheck>) })
    }
}

#[cfg(target_os = "macos")]
use macos_camera::camera_devices;

#[cfg(not(target_os = "macos"))]
fn camera_devices() -> impl Iterator<Item = CallDevice> {
    nokhwa::native_api_backend()
        .and_then(|backend| nokhwa::query(backend).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|camera| CallDevice {
            kind: CallDeviceKind::Camera,
            id: match camera.index() {
                CameraIndex::Index(id) => format!("index:{id}"),
                CameraIndex::String(id) => format!("path:{id}"),
            },
            label: camera.human_name(),
        })
}

fn audio_device(device: Device, kind: CallDeviceKind) -> Option<CallDevice> {
    Some(CallDevice {
        kind,
        id: device.id().ok()?.to_string(),
        label: device.description().ok()?.name().to_owned(),
    })
}

struct MicrophoneCheck {
    _stream: Stream,
    level: Arc<AtomicU32>,
    failure: Arc<Mutex<Option<CallDeviceError>>>,
}

impl CallDeviceCheck for MicrophoneCheck {
    fn sample(&mut self) -> Result<Option<CallDeviceSample>, CallDeviceError> {
        if let Some(error) = *self
            .failure
            .lock()
            .map_err(|_| CallDeviceError::Unavailable)?
        {
            return Err(error);
        }
        let level = f32::from_bits(self.level.swap(0, Ordering::Relaxed));
        Ok(Some(CallDeviceSample::Microphone(level)))
    }
}

fn audio_error(error: cpal::Error) -> CallDeviceError {
    match error.kind() {
        ErrorKind::PermissionDenied => CallDeviceError::PermissionDenied,
        ErrorKind::DeviceNotAvailable => CallDeviceError::Missing,
        _ => CallDeviceError::Unavailable,
    }
}

fn open_microphone(id: Option<&str>) -> Result<MicrophoneCheck, CallDeviceError> {
    let host = cpal::default_host();
    let device = match id {
        Some(id) => host.device_by_id(&id.parse().map_err(|_| CallDeviceError::Missing)?),
        None => host.default_input_device(),
    }
    .ok_or(CallDeviceError::Missing)?;
    let config = device.default_input_config().map_err(audio_error)?;
    let stream_config = config.config();
    let level = Arc::new(AtomicU32::new(0));
    let failure = Arc::new(Mutex::new(None));
    let stream = match config.sample_format() {
        SampleFormat::I8 => microphone_stream::<i8>(&device, stream_config, &level, &failure),
        SampleFormat::I16 => microphone_stream::<i16>(&device, stream_config, &level, &failure),
        SampleFormat::I24 => microphone_stream::<I24>(&device, stream_config, &level, &failure),
        SampleFormat::I32 => microphone_stream::<i32>(&device, stream_config, &level, &failure),
        SampleFormat::I64 => microphone_stream::<i64>(&device, stream_config, &level, &failure),
        SampleFormat::U8 => microphone_stream::<u8>(&device, stream_config, &level, &failure),
        SampleFormat::U16 => microphone_stream::<u16>(&device, stream_config, &level, &failure),
        SampleFormat::U24 => microphone_stream::<U24>(&device, stream_config, &level, &failure),
        SampleFormat::U32 => microphone_stream::<u32>(&device, stream_config, &level, &failure),
        SampleFormat::U64 => microphone_stream::<u64>(&device, stream_config, &level, &failure),
        SampleFormat::F32 => microphone_stream::<f32>(&device, stream_config, &level, &failure),
        SampleFormat::F64 => microphone_stream::<f64>(&device, stream_config, &level, &failure),
        _ => return Err(CallDeviceError::Unavailable),
    }
    .map_err(audio_error)?;
    stream.play().map_err(audio_error)?;
    Ok(MicrophoneCheck {
        _stream: stream,
        level,
        failure,
    })
}

fn microphone_stream<T: SizedSample>(
    device: &Device,
    config: StreamConfig,
    level: &Arc<AtomicU32>,
    failure: &Arc<Mutex<Option<CallDeviceError>>>,
) -> Result<Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let level = level.clone();
    let failure = failure.clone();
    device.build_input_stream(
        config,
        move |samples: &[T], _| {
            let peak = samples
                .iter()
                .copied()
                .map(|sample| sample.to_sample::<f32>().abs())
                .fold(0., f32::max);
            level.fetch_max(peak.min(1.).to_bits(), Ordering::Relaxed);
        },
        move |error| {
            if !matches!(error.kind(), ErrorKind::DeviceChanged | ErrorKind::Xrun)
                && let Ok(mut failure) = failure.lock()
            {
                *failure = Some(audio_error(error));
            }
        },
        None,
    )
}
