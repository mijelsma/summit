use std::{
    sync::{Arc, Mutex, TryLockError},
    thread,
    time::Duration,
};

use camera::{
    BackendId, CameraError, CameraErrorKind, CameraSystem, CaptureFormat, CaptureRequest,
    ConversionRequest, DeviceId, DeviceSelector, Frame, NegotiationPriority, OperationStage,
    PermissionStatus, RgbConverter,
};
use matrix_workspace_core::{
    CallDevice, CallDeviceCheck, CallDeviceError, CallDeviceFuture, CallDeviceKind,
    CallDeviceSample,
};
use tokio::{sync::oneshot, task, time};

const DEVICE_PREFIX: &str = "avfoundation:";
const PREVIEW_EDGE: u32 = 320;
const FRAME_INTERVAL: Duration = Duration::from_millis(100);
const FRAME_TIMEOUT: Duration = Duration::from_secs(3);

type LatestSample = Arc<Mutex<Option<Result<CallDeviceSample, CallDeviceError>>>>;

#[derive(Default)]
pub(super) struct MacCamera {
    capture: Arc<tokio::sync::Mutex<()>>,
}

pub(super) fn camera_devices() -> impl Iterator<Item = CallDevice> {
    CameraSystem::new()
        .devices_blocking()
        .unwrap_or_default()
        .into_iter()
        .map(|device| CallDevice {
            kind: CallDeviceKind::Camera,
            id: format!("{DEVICE_PREFIX}{}", device.id.native_id()),
            label: device.name,
        })
}

impl MacCamera {
    pub(super) fn check(&self, id: Option<String>) -> CallDeviceFuture<Box<dyn CallDeviceCheck>> {
        let capture = self.capture.clone();
        Box::pin(async move {
            let selector = camera_selector(id.as_deref())?;
            let system = CameraSystem::new();
            ensure_permission(&system, capture.clone()).await?;

            let (stop, mut stopped) = oneshot::channel();
            let latest = LatestSample::default();
            let samples = latest.clone();
            task::spawn(async move {
                // A restart waits for native shutdown of the previous preview.
                let _active = tokio::select! {
                    biased;
                    _ = &mut stopped => return,
                    active = capture.lock() => active,
                };
                if let Err(error) = sample_camera(system, selector, &samples, &mut stopped).await
                    && let Ok(mut latest) = samples.lock()
                {
                    *latest = Some(Err(camera_error(error)));
                }
            });
            Ok(Box::new(CameraCheck {
                _stop: stop,
                latest,
            }) as Box<dyn CallDeviceCheck>)
        })
    }
}

async fn ensure_permission(
    system: &CameraSystem,
    capture: Arc<tokio::sync::Mutex<()>>,
) -> Result<(), CallDeviceError> {
    let active = capture.lock_owned().await;
    match system
        .permission_status(&BackendId::AV_FOUNDATION)
        .map_err(camera_error)?
    {
        PermissionStatus::Authorized => Ok(()),
        PermissionStatus::NotDetermined => {
            // The async library call blocks until macOS answers. A detached thread
            // keeps app shutdown independent of the prompt and serializes retries.
            let (send, reply) = oneshot::channel();
            let handle = tokio::runtime::Handle::current();
            let system = system.clone();
            thread::Builder::new()
                .name("summit-camera-permission".into())
                .spawn(move || {
                    let _active = active;
                    let result =
                        handle.block_on(system.request_permission(&BackendId::AV_FOUNDATION));
                    let _ = send.send(result);
                })
                .map_err(|_| CallDeviceError::Unavailable)?;
            if reply
                .await
                .map_err(|_| CallDeviceError::Unavailable)?
                .map_err(camera_error)?
            {
                Ok(())
            } else {
                Err(CallDeviceError::PermissionDenied)
            }
        }
        _ => Err(CallDeviceError::PermissionDenied),
    }
}

struct CameraCheck {
    _stop: oneshot::Sender<()>,
    latest: LatestSample,
}

impl CallDeviceCheck for CameraCheck {
    fn sample(&mut self) -> Result<Option<CallDeviceSample>, CallDeviceError> {
        match self.latest.try_lock() {
            Ok(mut latest) => latest.take().transpose(),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Poisoned(_)) => Err(CallDeviceError::Unavailable),
        }
    }
}

fn camera_selector(id: Option<&str>) -> Result<DeviceSelector, CallDeviceError> {
    let Some(id) = id else {
        return Ok(DeviceSelector::Default);
    };
    // Keep the AVFoundation IDs stored by the original device picker.
    let unique_id = id
        .strip_prefix(DEVICE_PREFIX)
        .ok_or(CallDeviceError::Missing)?;
    DeviceId::new(BackendId::AV_FOUNDATION, unique_id)
        .map(DeviceSelector::Id)
        .map_err(|_| CallDeviceError::Missing)
}

async fn sample_camera(
    system: CameraSystem,
    selector: DeviceSelector,
    latest: &LatestSample,
    stopped: &mut oneshot::Receiver<()>,
) -> camera::CameraResult<()> {
    let request = CaptureRequest::builder()
        .preferred_resolution(640, 480)
        .preferred_formats([
            CaptureFormat::Nv12,
            CaptureFormat::Yuyv,
            CaptureFormat::Uyvy,
            CaptureFormat::Rgb8,
        ])
        .priority(NegotiationPriority::LowLatency)
        .build()?;
    // Finish an in-flight start so a cancelled preview can close its session
    // before a subsequent check acquires the camera.
    let mut camera = system.capture(selector).request(request).start().await?;
    let mut converter = RgbConverter::new();
    let mut rgb = Vec::new();
    let mut interval = time::interval(FRAME_INTERVAL);
    interval.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let result = loop {
        let frame = tokio::select! {
            biased;
            _ = &mut *stopped => break Ok(()),
            frame = async {
                interval.tick().await;
                time::timeout(FRAME_TIMEOUT, camera.next_frame()).await
            } => frame,
        };
        let frame = match frame {
            Ok(Ok(frame)) => frame,
            Ok(Err(error)) => break Err(error),
            Err(_) => break Err(CameraError::timeout(OperationStage::FrameWait)),
        };
        match preview_sample(&frame, &mut converter, &mut rgb) {
            Ok(sample) => {
                if let Ok(mut latest) = latest.lock() {
                    *latest = Some(Ok(sample));
                }
            }
            Err(error) => break Err(error),
        }
    };
    let closed = camera.close().await;
    result.and(closed)
}

fn preview_sample(
    frame: &Frame,
    converter: &mut RgbConverter,
    rgb: &mut Vec<u8>,
) -> camera::CameraResult<CallDeviceSample> {
    let layout = frame.layout();
    let edge = layout.width.max(layout.height).max(PREVIEW_EDGE);
    let scale =
        |dimension| (u64::from(dimension) * u64::from(PREVIEW_EDGE) / u64::from(edge)) as u32;
    let (width, height) = (scale(layout.width).max(1), scale(layout.height).max(1));
    let request = ConversionRequest::new(width, height)?;
    rgb.resize(request.output_len()?, 0);
    converter.convert_into(frame, request, rgb)?;
    Ok(CallDeviceSample::Camera {
        width,
        height,
        rgba: rgb
            .chunks_exact(3)
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255])
            .collect(),
    })
}

fn camera_error(error: CameraError) -> CallDeviceError {
    match error.kind() {
        CameraErrorKind::PermissionRequired | CameraErrorKind::PermissionDenied => {
            CallDeviceError::PermissionDenied
        }
        CameraErrorKind::DeviceNotFound | CameraErrorKind::DeviceDisconnected => {
            CallDeviceError::Missing
        }
        _ => CallDeviceError::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_the_previously_saved_avfoundation_id() {
        let DeviceSelector::Id(id) = camera_selector(Some("avfoundation:usb-camera")).unwrap()
        else {
            panic!("expected a camera with the saved ID");
        };
        assert_eq!(id.native_id(), "usb-camera");
        assert_eq!(id.backend(), &BackendId::AV_FOUNDATION);
        assert!(matches!(camera_selector(None), Ok(DeviceSelector::Default)));
        assert!(matches!(
            camera_selector(Some("index:0")),
            Err(CallDeviceError::Missing)
        ));
    }

    #[test]
    fn sampling_consumes_only_the_latest_value_and_drop_signals_stop() {
        let (stop, mut stopped) = oneshot::channel();
        let latest = LatestSample::default();
        let mut check = CameraCheck {
            _stop: stop,
            latest: latest.clone(),
        };
        assert!(check.sample().unwrap().is_none());
        *latest.lock().unwrap() = Some(Err(CallDeviceError::Missing));
        assert!(matches!(check.sample(), Err(CallDeviceError::Missing)));
        assert!(check.sample().unwrap().is_none());
        drop(check);
        assert_eq!(
            stopped.try_recv(),
            Err(oneshot::error::TryRecvError::Closed)
        );
    }

    #[tokio::test]
    async fn preview_frames_preserve_aspect_ratio_and_add_opaque_alpha() {
        let mut capture = CameraSystem::synthetic()
            .capture(DeviceSelector::Default)
            .resolution(640, 480)
            .start()
            .await
            .unwrap();
        let frame = time::timeout(FRAME_TIMEOUT, capture.next_frame())
            .await
            .unwrap()
            .unwrap();
        let sample = preview_sample(&frame, &mut RgbConverter::new(), &mut Vec::new()).unwrap();
        let CallDeviceSample::Camera {
            width,
            height,
            rgba,
        } = sample
        else {
            panic!("expected a camera frame");
        };
        assert_eq!((width, height), (320, 240));
        assert_eq!(rgba.len(), 320 * 240 * 4);
        assert!(rgba.chunks_exact(4).all(|pixel| pixel[3] == 255));
        capture.close().await.unwrap();
    }
}
