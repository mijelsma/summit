use std::{rc::Rc, sync::Arc, time::Duration};

use gpui_kit::{
    Anchor, AnyElement, Context, Entity, IntoElement, ObjectFit, Render, RenderImage, Role, Task,
    TestSupportExt as _, Window,
    component::{
        ActiveTheme as _, Disableable as _,
        button::Button,
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div, img,
    prelude::*,
    px, rgb,
};
use image::{DynamicImage, RgbaImage};
use matrix_workspace_core::{
    CallDeviceBackend, CallDeviceCheck, CallDeviceError, CallDeviceInventory, CallDeviceKind,
    CallDevicePreferences, CallDeviceSample,
};

use crate::{
    design::{
        components::preference_form::{divider, hint, section, select_button},
        tokens::{
            color::{self, Palette},
            dimension, radius, space,
        },
    },
    local_preference_settings::LocalPreferenceSettings,
    raster_image::render_raster,
};

use CallDeviceKind::{Camera, Microphone, Speaker};

#[derive(Clone)]
pub(super) struct CallDeviceServices {
    pub(super) backend: Rc<dyn CallDeviceBackend>,
    pub(super) defaults: Entity<LocalPreferenceSettings<CallDevicePreferences>>,
}

pub(super) struct CallDeviceControls {
    backend: Rc<dyn CallDeviceBackend>,
    defaults: Entity<LocalPreferenceSettings<CallDevicePreferences>>,
    _preference_changes: gpui_kit::Subscription,
    inventory: Option<CallDeviceInventory>,
    refresh: Option<Task<()>>,
    check: Option<(CallDeviceKind, Task<()>)>,
    capture: Option<Box<dyn CallDeviceCheck>>,
    check_generation: u64,
    error: Option<(CallDeviceKind, &'static str)>,
    inventory_error: bool,
    level: f32,
    preview: Option<Arc<RenderImage>>,
}

impl CallDeviceControls {
    pub(super) fn new(
        CallDeviceServices { backend, defaults }: CallDeviceServices,
        cx: &mut Context<Self>,
    ) -> Self {
        let changes = cx.observe(&defaults, |_, _, cx| cx.notify());
        let mut controls = Self {
            backend,
            defaults,
            _preference_changes: changes,
            inventory: None,
            refresh: None,
            check: None,
            capture: None,
            check_generation: 0,
            error: None,
            inventory_error: false,
            level: 0.,
            preview: None,
        };
        controls.refresh(cx);
        controls
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let request = self.backend.devices();
        self.refresh = Some(cx.spawn(async move |entity, cx| {
            let result = request.await;
            let _ = entity.update(cx, |controls, cx| {
                controls.refresh = None;
                controls.inventory_error = result.is_err();
                if let Ok(inventory) = result {
                    controls.inventory = Some(inventory);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn stop_check(&mut self, cx: &mut Context<Self>) {
        self.check_generation += 1;
        // Drop the capture independently of the sampling task so native
        // shutdown can begin without waiting for the next sample.
        self.capture = None;
        self.check = None;
        self.level = 0.;
        if let Some(image) = self.preview.take() {
            cx.drop_image(image, None);
        }
        cx.notify();
    }

    fn check(&mut self, kind: CallDeviceKind, cx: &mut Context<Self>) {
        let already_running = self
            .check
            .as_ref()
            .is_some_and(|(active, _)| *active == kind);
        self.stop_check(cx);
        self.error = None;
        if already_running {
            return;
        }
        let id = self
            .defaults
            .read(cx)
            .preferences
            .selected(kind)
            .map(str::to_owned);
        let acquire = self.backend.check(kind, id);
        let generation = self.check_generation;
        let executor = cx.background_executor().clone();
        let task = cx.spawn(async move |entity, cx| {
            let opened = acquire.await;
            let stored = entity.update(cx, |controls, cx| {
                // A browser permission prompt can finish after Stop or Close.
                if controls.check_generation != generation {
                    return false;
                }
                match opened {
                    Ok(device) => {
                        controls.capture = Some(device);
                        controls.refresh(cx);
                        true
                    }
                    Err(error) => {
                        controls.check_failed(kind, error, cx);
                        false
                    }
                }
            });
            if !stored.unwrap_or_default() {
                return;
            }
            while entity
                .update(cx, |controls, cx| controls.sample(kind, generation, cx))
                .unwrap_or_default()
            {
                executor.timer(Duration::from_millis(100)).await;
            }
        });
        self.check = Some((kind, task));
    }

    fn sample(&mut self, kind: CallDeviceKind, generation: u64, cx: &mut Context<Self>) -> bool {
        if self.check_generation != generation {
            return false;
        }
        let Some(capture) = self.capture.as_mut() else {
            return false;
        };
        match capture.sample() {
            Ok(Some(sample)) => self.update_sample(sample, cx),
            Ok(None) => {}
            Err(error) => {
                self.check_failed(kind, error, cx);
                return false;
            }
        }
        true
    }

    fn check_failed(
        &mut self,
        kind: CallDeviceKind,
        error: CallDeviceError,
        cx: &mut Context<Self>,
    ) {
        self.stop_check(cx);
        let message = match error {
            CallDeviceError::PermissionDenied => {
                "Allow access in your device or browser settings and try again."
            }
            CallDeviceError::Missing => {
                "The selected device is unavailable. Reconnect it or choose another device."
            }
            CallDeviceError::Unavailable => {
                "Couldn’t open the device. Check whether another app is using it and try again."
            }
        };
        self.error = Some((kind, message));
    }

    fn update_sample(&mut self, sample: CallDeviceSample, cx: &mut Context<Self>) {
        match sample {
            CallDeviceSample::Microphone(level) => self.level = level,
            CallDeviceSample::Camera {
                width,
                height,
                rgba,
            } => {
                if let Some(image) = RgbaImage::from_raw(width, height, rgba) {
                    let latest = render_raster(DynamicImage::ImageRgba8(image));
                    if let Some(previous) = self.preview.replace(latest) {
                        cx.drop_image(previous, None);
                    }
                }
            }
        }
        cx.notify();
    }

    fn device_picker(
        &self,
        kind: CallDeviceKind,
        palette: Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (id, title) = match kind {
            Camera => ("av-camera", "Camera"),
            Microphone => ("av-microphone", "Microphone"),
            Speaker => ("av-speaker", "Speaker"),
        };
        let default = if kind == Speaker {
            "System audio output"
        } else {
            "System default"
        };
        let choices = self
            .inventory
            .iter()
            .flat_map(|inventory| &inventory.devices)
            .filter(|device| device.kind == kind)
            .enumerate()
            .map(|(index, device)| {
                let label = if device.label.is_empty() {
                    format!("{title} {}", index + 1)
                } else {
                    device.label.clone()
                };
                (Some(device.id.clone()), label)
            });
        let options: Vec<_> = std::iter::once((None, default.to_owned()))
            .chain(choices)
            .collect();
        let preferences = self.defaults.read(cx);
        let selected = preferences.preferences.selected(kind).map(str::to_owned);
        let label = options
            .iter()
            .find(|(id, _)| *id == selected)
            .map_or("Saved device unavailable", |(_, label)| label);
        let button = select_button(id, label.to_owned(), None, palette)
            .accessibility_label(format!("{title} — {label}"));
        let controls = cx.entity();
        button
            .disabled(preferences.is_busy())
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                let menu = menu
                    .accessibility_label(title)
                    .scrollable(true)
                    .max_h(px(240.));
                options.iter().fold(menu, |menu, (id, name)| {
                    let controls = controls.clone();
                    let choice = id.clone();
                    menu.item(
                        PopupMenuItem::new(name.clone())
                            .checked(*id == selected)
                            .on_click(move |_, _, cx| {
                                controls.update(cx, |controls, cx| {
                                    controls.stop_check(cx);
                                    controls.error = None;
                                    controls.defaults.update(cx, |settings, cx| {
                                        settings
                                            .change(|prefs| prefs.select(kind, choice.clone()), cx);
                                    });
                                });
                            }),
                    )
                })
            })
            .into_any_element()
    }

    fn check_button(&self, kind: CallDeviceKind, cx: &Context<Self>) -> Button {
        let running = self
            .check
            .as_ref()
            .is_some_and(|(active, _)| *active == kind);
        let (id, start, stop) = match kind {
            Camera => (
                "av-camera-preview",
                "Start camera preview",
                "Stop camera preview",
            ),
            _ => (
                "av-microphone-check",
                "Check microphone",
                "Stop microphone check",
            ),
        };
        Button::new(id)
            .outline()
            .compact()
            .self_start()
            .label(if running { stop } else { start })
            .disabled(self.defaults.read(cx).is_busy())
            .on_click(cx.listener(move |controls, _, _, cx| controls.check(kind, cx)))
    }

    fn meter(&self, palette: Palette) -> impl IntoElement {
        let active = (self.level * 12.).ceil().clamp(0., 12.) as usize;
        div()
            .id("av-input-meter")
            .test_support()
            .role(Role::Meter)
            .aria_label(format!(
                "Microphone input level, {} percent",
                (self.level * 100.).round()
            ))
            .flex()
            .items_center()
            .gap(px(space::MD))
            .child(hint("Input level", palette))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .gap(px(space::XS))
                    .children((0..12).map(|step| {
                        div()
                            .flex_1()
                            .h(px(space::SM))
                            .rounded_full()
                            .bg(rgb(if step < active {
                                palette.accent
                            } else {
                                palette.border
                            }))
                    })),
            )
    }
}

impl Render for CallDeviceControls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let can_preview = self
            .inventory
            .as_ref()
            .is_some_and(|devices| devices.can_preview_camera);
        let can_select_speaker = self
            .inventory
            .as_ref()
            .is_some_and(|devices| devices.can_select_speaker);
        let save_failed = self.defaults.read(cx).save_failed;
        let device_error = |kind| {
            self.error
                .filter(|(failed, _)| *failed == kind)
                .map(|(_, message)| {
                    hint(message, palette)
                        .id("av-device-error")
                        .test_support()
                        .role(Role::Alert)
                        .aria_label(message)
                })
        };
        div()
            .flex()
            .flex_col()
            .gap(px(space::XL))
            .child(
                section("Camera")
                    .child(self.device_picker(Camera, palette, cx))
                    .when(can_preview, |layout| {
                        layout.child(self.check_button(Camera, cx))
                    })
                    .when(self.inventory.is_some() && !can_preview, |layout| {
                        layout.child(hint(
                            "Camera preview is unavailable on this platform.",
                            palette,
                        ))
                    })
                    .children(device_error(Camera))
                    .children(self.preview.as_ref().map(|preview| {
                        div()
                            .id("av-camera-frame")
                            .test_support()
                            .role(Role::Image)
                            .aria_label("Live camera preview")
                            .aspect_ratio(16. / 9.)
                            .w_full()
                            .max_w(px(dimension::PREFERENCES_CAMERA_PREVIEW_WIDTH))
                            .child(
                                img(preview.clone())
                                    .object_fit(ObjectFit::Contain)
                                    .size_full()
                                    .rounded(px(radius::MD)),
                            )
                    })),
            )
            .child(divider(palette))
            .child(
                section("Microphone")
                    .child(self.device_picker(Microphone, palette, cx))
                    .child(self.check_button(Microphone, cx))
                    .children(device_error(Microphone))
                    .child(self.meter(palette)),
            )
            .child(divider(palette))
            .child(section("Speaker").child(if can_select_speaker {
                self.device_picker(Speaker, palette, cx)
            } else {
                hint("Uses the system audio output.", palette).into_any_element()
            }))
            .when(self.inventory_error, |layout| {
                layout.child(hint("Couldn’t list devices.", palette))
            })
            .when(save_failed, |layout| {
                layout.child(hint(
                    "Couldn’t save device defaults. Select the device again to retry.",
                    palette,
                ))
            })
            .child(
                Button::new("av-refresh-devices")
                    .outline()
                    .compact()
                    .self_start()
                    .accessibility_label("Refresh audio and video devices")
                    .label("Refresh devices")
                    .disabled(self.refresh.is_some())
                    .on_click(cx.listener(|controls, _, _, cx| controls.refresh(cx))),
            )
    }
}
