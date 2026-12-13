// [Diubah oleh Gemini - 2026-12-10] Pengelola jendela Windows Pro Suite native DirectComposition (Dock Pro + DWM Live Preview + Stacks + Menu Klik-Kanan, Top Bar + Control Center Flyout, Multi-Widget 10 Jenis, Launchpad, Snip, Color Loupe)

use lumen_core::dock::{solve_dock_layout, DockStackKind};
use lumen_core::layout::RectF;
use lumen_core::navigation::{ShellState, UiAction};
use lumen_core::settings::snap_to_grid_16;
use lumen_core::theme::ThemePalette;
use lumen_render::canvas::Canvas;
use lumen_render::device::GraphicsDevice;
use lumen_render::scenes::pro_surfaces::{
    render_cc_flyout_window, render_color_loupe_overlay, render_dock_preview_window,
    render_dock_stack_window, render_dock_window, render_floating_lyrics_window,
    render_launchpad_window, render_multi_widget_window, render_prompter_window,
    render_snip_overlay, render_standby_window, render_sticky_note_window, render_topbar_window,
};
use lumen_render::surface::LiveSurface;
use lumen_render::widgets::HitMap;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmRegisterThumbnail, DwmSetWindowAttribute, DwmUnregisterThumbnail,
    DwmUpdateThumbnailProperties, DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY, DWM_THUMBNAIL_PROPERTIES,
    DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, SetWindowRgn, HGDIOBJ, RGN_OR,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    GetCursorPos, GetWindowRect, LoadCursorW, RegisterClassW, SetForegroundWindow, SetWindowPos,
    ShowWindow, TrackPopupMenu, CS_HREDRAW, CS_VREDRAW, IDC_ARROW, IDC_CROSS, MF_SEPARATOR,
    MF_STRING, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOW,
    SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_NCACTIVATE, WM_NCPAINT, WM_PAINT, WM_RBUTTONUP, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

pub const CLASS_DOCK: PCWSTR = w!("LumenV3Dock");
pub const CLASS_DOCK_STACK: PCWSTR = w!("LumenV3DockStack");
pub const CLASS_DOCK_PREVIEW: PCWSTR = w!("LumenV3DockPreview");
pub const CLASS_CC_FLYOUT: PCWSTR = w!("LumenV3CCFlyout");
pub const CLASS_LYRICS: PCWSTR = w!("LumenV3Lyrics");
pub const CLASS_PROMPTER: PCWSTR = w!("LumenV3Prompter");
pub const CLASS_STANDBY: PCWSTR = w!("LumenV3Standby");
pub const CLASS_WIDGET: PCWSTR = w!("LumenV3Widget");
pub const CLASS_STICKY: PCWSTR = w!("LumenV3Sticky");
pub const CLASS_TOPBAR: PCWSTR = w!("LumenV3TopBar");
pub const CLASS_LAUNCHPAD: PCWSTR = w!("LumenV3Launchpad");
pub const CLASS_SNIP: PCWSTR = w!("LumenV3Snip");
pub const CLASS_COLORPICK: PCWSTR = w!("LumenV3ColorPick");

const DOCK_W_DIP: f32 = 760.0;
const DOCK_H_DIP: f32 = 96.0;
const DOCK_PREVIEW_W_DIP: f32 = 232.0;
const DOCK_PREVIEW_H_DIP: f32 = 162.0;
const CC_FLYOUT_W_DIP: f32 = 316.0;
const CC_FLYOUT_H_DIP: f32 = 342.0;
const LYRICS_W_DIP: f32 = 460.0;
const LYRICS_H_DIP: f32 = 54.0;
const PROMPTER_W_DIP: f32 = 460.0;
const PROMPTER_H_DIP: f32 = 168.0;
const STICKY_W_DIP: f32 = 240.0;
const STICKY_H_DIP: f32 = 138.0;
const TOPBAR_H_DIP: f32 = 26.0;

pub struct ProSurfaceSlot {
    pub hwnd: HWND,
    pub surface: LiveSurface,
    pub hits: HitMap,
    pub w_dip: f32,
    pub h_dip: f32,
    pub last_rgn: Option<[i32; 5]>,
}

/// Sesi overlay Screen Snip interaktif (tarik kotak pilihan pada layar beku).
pub struct SnipSession {
    pub slot: ProSurfaceSlot,
    pub screen_w: u32,
    pub screen_h: u32,
    pub screen_bgra: Arc<Vec<u8>>,
    pub scale: f32,
    pub drag_start: Option<(f32, f32)>,
    pub drag_cur: Option<(f32, f32)>,
}

/// Sesi overlay Color Picker Loupe 9x9 interaktif.
pub struct ColorPickSession {
    pub slot: ProSurfaceSlot,
    pub screen_w: u32,
    pub screen_h: u32,
    pub screen_bgra: Arc<Vec<u8>>,
    pub scale: f32,
    pub cursor_x_dip: f32,
    pub cursor_y_dip: f32,
    pub last_hex: String,
    pub last_rgb: (u8, u8, u8),
}

#[derive(Debug, Clone, Copy)]
pub struct DraggedOverlay {
    pub hwnd: HWND,
    /// `Some(id)` jika sedang menarik Desktop Widget multi-instansi; `None` jika Sticky Note.
    pub widget_id: Option<u32>,
    pub w_dip: f32,
    pub h_dip: f32,
    pub grab_dx_px: i32,
    pub grab_dy_px: i32,
}

pub struct DockPreviewSlot {
    pub slot: ProSurfaceSlot,
    pub target_hwnd: usize,
    pub thumb: isize,
}

#[derive(Default)]
pub struct ProWindows {
    pub dock: Option<ProSurfaceSlot>,
    pub dock_stack: Option<(DockStackKind, ProSurfaceSlot)>,
    pub dock_preview: Option<DockPreviewSlot>,
    pub cc_flyout: Option<ProSurfaceSlot>,
    pub lyrics: Option<ProSurfaceSlot>,
    pub prompter: Option<ProSurfaceSlot>,
    pub standby: Option<ProSurfaceSlot>,
    pub widgets: BTreeMap<u32, ProSurfaceSlot>,
    pub sticky: Option<ProSurfaceSlot>,
    pub topbar: Option<ProSurfaceSlot>,
    pub launchpad: Option<ProSurfaceSlot>,
    pub snip: Option<SnipSession>,
    pub colorpick: Option<ColorPickSession>,
    pub dragging_overlay: Option<DraggedOverlay>,
    pub dock_tracking: bool,
}

pub type ProWndProc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

pub fn register_pro_classes(
    hinstance: HMODULE,
    dock_proc: ProWndProc,
    aux_proc: ProWndProc,
    launchpad_proc: ProWndProc,
    snip_proc: ProWndProc,
    color_proc: ProWndProc,
) {
    let Ok(arrow) = (unsafe { LoadCursorW(None, IDC_ARROW) }) else {
        return;
    };
    let cross = unsafe { LoadCursorW(None, IDC_CROSS) }.unwrap_or(arrow);
    for (cls, proc_fn, cur) in [
        (CLASS_DOCK, dock_proc, arrow),
        (CLASS_DOCK_STACK, aux_proc, arrow),
        (CLASS_DOCK_PREVIEW, aux_proc, arrow),
        (CLASS_CC_FLYOUT, aux_proc, arrow),
        (CLASS_LYRICS, aux_proc, arrow),
        (CLASS_PROMPTER, aux_proc, arrow),
        (CLASS_STANDBY, aux_proc, arrow),
        (CLASS_WIDGET, aux_proc, arrow),
        (CLASS_STICKY, aux_proc, arrow),
        (CLASS_TOPBAR, aux_proc, arrow),
        (CLASS_LAUNCHPAD, launchpad_proc, arrow),
        (CLASS_SNIP, snip_proc, cross),
        (CLASS_COLORPICK, color_proc, cross),
    ] {
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc_fn),
            hInstance: hinstance.into(),
            hCursor: cur,
            lpszClassName: cls,
            ..Default::default()
        };
        unsafe {
            RegisterClassW(&wc);
        }
    }
}

struct OverlayWindowSpec {
    class_name: PCWSTR,
    title: PCWSTR,
    x_px: i32,
    y_px: i32,
    w_dip: f32,
    h_dip: f32,
    dpi: f32,
    activate_focus: bool,
}

fn create_overlay_slot(
    dev: &GraphicsDevice,
    hinstance: HMODULE,
    spec: OverlayWindowSpec,
) -> Option<ProSurfaceSlot> {
    let scale = spec.dpi / 96.0;
    let w_px = (spec.w_dip * scale).round().max(16.0) as i32;
    let h_px = (spec.h_dip * scale).round().max(16.0) as i32;
    let ex = if spec.activate_focus {
        WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW
    } else {
        WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE
    };
    let hwnd = unsafe {
        CreateWindowExW(
            ex,
            spec.class_name,
            spec.title,
            WS_POPUP,
            spec.x_px,
            spec.y_px,
            w_px,
            h_px,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
        .ok()?
    };
    unsafe {
        let policy = DWMNCRP_DISABLED.0 as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            (&policy as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
    let surface = LiveSurface::new(dev, hwnd, w_px as u32, h_px as u32, spec.dpi).ok()?;
    unsafe {
        let _ = ShowWindow(
            hwnd,
            if spec.activate_focus {
                SW_SHOW
            } else {
                SW_SHOWNOACTIVATE
            },
        );
    }
    Some(ProSurfaceSlot {
        hwnd,
        surface,
        hits: HitMap::default(),
        w_dip: spec.w_dip,
        h_dip: spec.h_dip,
        last_rgn: None,
    })
}

fn apply_rounded_rgn(slot: &mut ProSurfaceSlot, rect: RectF, radius: f32, scale: f32) {
    let pad = 2_i32;
    let max_w = (slot.w_dip * scale).round() as i32;
    let max_h = (slot.h_dip * scale).round() as i32;
    let x1 = ((rect.x * scale).floor() as i32 - pad).clamp(0, max_w);
    let y1 = ((rect.y * scale).floor() as i32 - pad).clamp(0, max_h);
    let x2 = ((rect.right() * scale).ceil() as i32 + pad).clamp(x1, max_w);
    let y2 = ((rect.bottom() * scale).ceil() as i32 + pad).clamp(y1, max_h);
    let r = (radius * scale).round().max(0.0) as i32;
    let key = [x1, y1, x2, y2, r];
    if slot.last_rgn == Some(key) {
        return;
    }
    unsafe {
        let d = (r * 2).max(2);
        let hrgn = CreateRoundRectRgn(x1, y1, x2 + 1, y2 + 1, d, d);
        if !hrgn.is_invalid() && SetWindowRgn(slot.hwnd, Some(hrgn), true) == 0 {
            let _ = DeleteObject(HGDIOBJ(hrgn.0));
        }
    }
    slot.last_rgn = Some(key);
}

fn destroy_slot(slot: &mut Option<ProSurfaceSlot>) {
    if let Some(s) = slot.take() {
        unsafe {
            let _ = ShowWindow(s.hwnd, SW_HIDE);
            let _ = DestroyWindow(s.hwnd);
        }
    }
}

fn destroy_dock_preview(preview: &mut Option<DockPreviewSlot>) {
    if let Some(p) = preview.take() {
        unsafe {
            if p.thumb != 0 {
                let _ = DwmUnregisterThumbnail(p.thumb);
            }
            let _ = ShowWindow(p.slot.hwnd, SW_HIDE);
            let _ = DestroyWindow(p.slot.hwnd);
        }
    }
}

impl ProWindows {
    /// Menyelaraskan visibilitas & isi seluruh jendela Windows Pro Suite (Dock + Live Preview DWM + Stacks, Top Bar + Control Center Flyout, Multi-Widget 10 Jenis, Lyrics, Prompter, Standby, Sticky).
    pub fn sync_all(
        &mut self,
        dev: &GraphicsDevice,
        hinstance: HMODULE,
        main_hwnd: HWND,
        work_area_dip: RectF,
        dpi: f32,
        state: &ShellState,
    ) {
        let scale = dpi / 96.0;
        let palette = ThemePalette::resolve(
            state.settings.material,
            state.settings.theme,
            state.settings.surface_opacity,
        );

        // 1. Bottom Dock ala macOS
        if state.settings.dock_enabled {
            if self.dock.is_none() {
                let x_px = ((work_area_dip.center_x() - DOCK_W_DIP * 0.5) * scale).round() as i32;
                let y_px = ((work_area_dip.bottom() - DOCK_H_DIP - 4.0) * scale).round() as i32;
                self.dock = create_overlay_slot(
                    dev,
                    hinstance,
                    OverlayWindowSpec {
                        class_name: CLASS_DOCK,
                        title: w!("Lumen Notch Dock"),
                        x_px,
                        y_px,
                        w_dip: DOCK_W_DIP,
                        h_dip: DOCK_H_DIP,
                        dpi,
                        activate_focus: false,
                    },
                );
            }
            if let Some(slot) = &mut self.dock {
                slot.hits.clear();
                slot.surface.begin_draw(dev);
                let canvas = Canvas::new(dev, state.settings.language.is_rtl());
                let layout = render_dock_window(&canvas, slot.w_dip, slot.h_dip, state, &palette, &mut slot.hits);
                let _ = slot.surface.end_draw_and_present(dev);
                // Perluas region sedikit ke atas saat ada magnification agar tooltip + ikon membesar tidak terpotong
                let top_pad = if state.dock_hover_x.is_some() { 32.0 } else { 8.0 };
                let rgn_rect = RectF::new(
                    layout.shell.x - 4.0,
                    (layout.shell.y - top_pad).max(0.0),
                    layout.shell.w + 8.0,
                    layout.shell.h + top_pad + 4.0,
                );
                apply_rounded_rgn(slot, rgn_rect, 20.0, scale);
            }
        } else {
            destroy_slot(&mut self.dock);
            destroy_dock_preview(&mut self.dock_preview);
            if let Some((_, s)) = self.dock_stack.take() {
                unsafe {
                    let _ = ShowWindow(s.hwnd, SW_HIDE);
                    let _ = DestroyWindow(s.hwnd);
                }
            }
        }

        // 1b. Dock Stack Popup (Downloads Terbaru / Recycle Bin)
        if state.settings.dock_enabled {
            if let Some(kind) = state.dock_stack_open {
                let (sw, sh) = match kind {
                    DockStackKind::Downloads => (284.0, 214.0),
                    DockStackKind::RecycleBin => (252.0, 146.0),
                };
                let recreate = self
                    .dock_stack
                    .as_ref()
                    .is_none_or(|(k, _)| *k != kind);
                if recreate {
                    if let Some((_, old)) = self.dock_stack.take() {
                        unsafe {
                            let _ = ShowWindow(old.hwnd, SW_HIDE);
                            let _ = DestroyWindow(old.hwnd);
                        }
                    }
                    let sx_dip = (work_area_dip.center_x() + 92.0).min(work_area_dip.right() - sw - 12.0);
                    let sy_dip = (work_area_dip.bottom() - DOCK_H_DIP - sh + 4.0).max(work_area_dip.y + 32.0);
                    if let Some(slot) = create_overlay_slot(
                        dev,
                        hinstance,
                        OverlayWindowSpec {
                            class_name: CLASS_DOCK_STACK,
                            title: w!("Lumen Notch Dock Stack"),
                            x_px: (sx_dip * scale).round() as i32,
                            y_px: (sy_dip * scale).round() as i32,
                            w_dip: sw,
                            h_dip: sh,
                            dpi,
                            activate_focus: false,
                        },
                    ) {
                        self.dock_stack = Some((kind, slot));
                    }
                }
                if let Some((_, slot)) = &mut self.dock_stack {
                    slot.hits.clear();
                    slot.surface.begin_draw(dev);
                    let canvas = Canvas::new(dev, state.settings.language.is_rtl());
                    let shell = render_dock_stack_window(
                        &canvas,
                        slot.w_dip,
                        slot.h_dip,
                        kind,
                        state,
                        &palette,
                        &mut slot.hits,
                    );
                    let _ = slot.surface.end_draw_and_present(dev);
                    apply_rounded_rgn(slot, shell, 18.0, scale);
                }
            } else if let Some((_, old)) = self.dock_stack.take() {
                unsafe {
                    let _ = ShowWindow(old.hwnd, SW_HIDE);
                    let _ = DestroyWindow(old.hwnd);
                }
            }

            // 1c. Live Window Hover Preview (`DwmRegisterThumbnail`) di atas ikon aplikasi berjalan
            let preview_target = if state.dock_stack_open.is_none() {
                state.dock_preview_item.and_then(|idx| {
                    state
                        .dock_items
                        .get(idx)
                        .filter(|it| it.running && it.hwnd != 0)
                        .map(|it| (idx, it.hwnd, it.name.clone()))
                })
            } else {
                None
            };
            if let Some((idx, target_hwnd, title)) = preview_target {
                let dock_layout = solve_dock_layout(
                    DOCK_W_DIP,
                    DOCK_H_DIP,
                    state.dock_items.len().max(1),
                    state.dock_hover_x,
                    state.settings.dock_magnify,
                );
                let dock_left_dip = work_area_dip.center_x() - DOCK_W_DIP * 0.5;
                let item_cx = dock_layout
                    .items
                    .get(idx)
                    .map(|g| dock_left_dip + g.rect.center_x())
                    .unwrap_or(work_area_dip.center_x());
                let px_dip = (item_cx - DOCK_PREVIEW_W_DIP * 0.5)
                    .clamp(work_area_dip.x + 8.0, work_area_dip.right() - DOCK_PREVIEW_W_DIP - 8.0);
                let py_dip = (work_area_dip.bottom() - DOCK_H_DIP - DOCK_PREVIEW_H_DIP + 2.0)
                    .max(work_area_dip.y + 32.0);
                let px_x = (px_dip * scale).round() as i32;
                let px_y = (py_dip * scale).round() as i32;

                if self.dock_preview.is_none() {
                    if let Some(slot) = create_overlay_slot(
                        dev,
                        hinstance,
                        OverlayWindowSpec {
                            class_name: CLASS_DOCK_PREVIEW,
                            title: w!("Lumen Notch Dock Preview"),
                            x_px: px_x,
                            y_px: px_y,
                            w_dip: DOCK_PREVIEW_W_DIP,
                            h_dip: DOCK_PREVIEW_H_DIP,
                            dpi,
                            activate_focus: false,
                        },
                    ) {
                        self.dock_preview = Some(DockPreviewSlot {
                            slot,
                            target_hwnd: 0,
                            thumb: 0,
                        });
                    }
                }
                if let Some(prev) = &mut self.dock_preview {
                    unsafe {
                        let _ = SetWindowPos(
                            prev.slot.hwnd,
                            None,
                            px_x,
                            px_y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                        );
                    }
                    prev.slot.hits.clear();
                    prev.slot.surface.begin_draw(dev);
                    let canvas = Canvas::new(dev, state.settings.language.is_rtl());
                    let (shell, thumb_rect) = render_dock_preview_window(
                        &canvas,
                        prev.slot.w_dip,
                        prev.slot.h_dip,
                        idx,
                        &title,
                        &palette,
                        &mut prev.slot.hits,
                    );
                    let _ = prev.slot.surface.end_draw_and_present(dev);
                    apply_rounded_rgn(&mut prev.slot, shell, 14.0, scale);

                    if prev.target_hwnd != target_hwnd {
                        unsafe {
                            if prev.thumb != 0 {
                                let _ = DwmUnregisterThumbnail(prev.thumb);
                                prev.thumb = 0;
                            }
                            if let Ok(th) = DwmRegisterThumbnail(
                                prev.slot.hwnd,
                                HWND(target_hwnd as *mut core::ffi::c_void),
                            ) {
                                prev.thumb = th;
                                prev.target_hwnd = target_hwnd;
                            }
                        }
                    }
                    if prev.thumb != 0 {
                        let dest = RECT {
                            left: (thumb_rect.x * scale).round() as i32,
                            top: (thumb_rect.y * scale).round() as i32,
                            right: (thumb_rect.right() * scale).round() as i32,
                            bottom: (thumb_rect.bottom() * scale).round() as i32,
                        };
                        let props = DWM_THUMBNAIL_PROPERTIES {
                            dwFlags: DWM_TNP_RECTDESTINATION
                                | DWM_TNP_VISIBLE
                                | DWM_TNP_OPACITY
                                | DWM_TNP_SOURCECLIENTAREAONLY,
                            rcDestination: dest,
                            opacity: 255,
                            fVisible: true.into(),
                            fSourceClientAreaOnly: false.into(),
                            ..Default::default()
                        };
                        unsafe {
                            let _ = DwmUpdateThumbnailProperties(prev.thumb, &props);
                        }
                    }
                }
            } else {
                destroy_dock_preview(&mut self.dock_preview);
            }
        }

        // 1d. macOS Top Bar Control Center Flyout
        if state.cc_flyout_open {
            if self.cc_flyout.is_none() {
                let x_px = ((work_area_dip.right() - CC_FLYOUT_W_DIP - 10.0) * scale).round() as i32;
                let y_px = ((work_area_dip.y + TOPBAR_H_DIP + 4.0) * scale).round() as i32;
                self.cc_flyout = create_overlay_slot(
                    dev,
                    hinstance,
                    OverlayWindowSpec {
                        class_name: CLASS_CC_FLYOUT,
                        title: w!("Lumen Notch Control Center"),
                        x_px,
                        y_px,
                        w_dip: CC_FLYOUT_W_DIP,
                        h_dip: CC_FLYOUT_H_DIP,
                        dpi,
                        activate_focus: false,
                    },
                );
            }
            if let Some(slot) = &mut self.cc_flyout {
                slot.hits.clear();
                slot.surface.begin_draw(dev);
                let canvas = Canvas::new(dev, state.settings.language.is_rtl());
                let shell = render_cc_flyout_window(
                    &canvas,
                    slot.w_dip,
                    slot.h_dip,
                    state,
                    &palette,
                    &mut slot.hits,
                );
                let _ = slot.surface.end_draw_and_present(dev);
                apply_rounded_rgn(slot, shell, 20.0, scale);
            }
        } else {
            destroy_slot(&mut self.cc_flyout);
        }

        // 2. Floating Lyrics Window
        if state.floating_lyrics_open {
            if self.lyrics.is_none() {
                let x_px = ((work_area_dip.center_x() - LYRICS_W_DIP * 0.5) * scale).round() as i32;
                let y_px = ((work_area_dip.bottom() - 156.0) * scale).round() as i32;
                self.lyrics = create_overlay_slot(
                    dev,
                    hinstance,
                    OverlayWindowSpec {
                        class_name: CLASS_LYRICS,
                        title: w!("Lumen Notch Lyrics"),
                        x_px,
                        y_px,
                        w_dip: LYRICS_W_DIP,
                        h_dip: LYRICS_H_DIP,
                        dpi,
                        activate_focus: false,
                    },
                );
            }
            if let Some(slot) = &mut self.lyrics {
                slot.hits.clear();
                slot.surface.begin_draw(dev);
                let canvas = Canvas::new(dev, state.settings.language.is_rtl());
                let shell = render_floating_lyrics_window(&canvas, slot.w_dip, slot.h_dip, state, &palette, &mut slot.hits);
                let _ = slot.surface.end_draw_and_present(dev);
                apply_rounded_rgn(slot, shell, 18.0, scale);
            }
        } else {
            destroy_slot(&mut self.lyrics);
        }

        // 3. Teleprompter Kamera
        if state.prompter.open {
            if self.prompter.is_none() {
                let x_px = ((work_area_dip.center_x() - PROMPTER_W_DIP * 0.5) * scale).round() as i32;
                let y_px = ((work_area_dip.y + 46.0) * scale).round() as i32;
                self.prompter = create_overlay_slot(
                    dev,
                    hinstance,
                    OverlayWindowSpec {
                        class_name: CLASS_PROMPTER,
                        title: w!("Lumen Notch Teleprompter"),
                        x_px,
                        y_px,
                        w_dip: PROMPTER_W_DIP,
                        h_dip: PROMPTER_H_DIP,
                        dpi,
                        activate_focus: false,
                    },
                );
            }
            if let Some(slot) = &mut self.prompter {
                slot.hits.clear();
                slot.surface.begin_draw(dev);
                let canvas = Canvas::new(dev, state.settings.language.is_rtl());
                let shell = render_prompter_window(&canvas, slot.w_dip, slot.h_dip, state, &palette, &mut slot.hits);
                let _ = slot.surface.end_draw_and_present(dev);
                apply_rounded_rgn(slot, shell, 20.0, scale);
            }
        } else {
            destroy_slot(&mut self.prompter);
        }

        // 4. Standby Mode Fullscreen OLED
        if state.standby_open {
            if self.standby.is_none() {
                let x_px = (work_area_dip.x * scale).round() as i32;
                let y_px = (work_area_dip.y * scale).round() as i32;
                self.standby = create_overlay_slot(
                    dev,
                    hinstance,
                    OverlayWindowSpec {
                        class_name: CLASS_STANDBY,
                        title: w!("Lumen Notch Standby"),
                        x_px,
                        y_px,
                        w_dip: work_area_dip.w,
                        h_dip: work_area_dip.h,
                        dpi,
                        activate_focus: true,
                    },
                );
            }
            if let Some(slot) = &mut self.standby {
                slot.hits.clear();
                slot.surface.begin_draw(dev);
                let canvas = Canvas::new(dev, state.settings.language.is_rtl());
                render_standby_window(&canvas, slot.w_dip, slot.h_dip, state, &palette, &mut slot.hits);
                let _ = slot.surface.end_draw_and_present(dev);
            }
        } else {
            destroy_slot(&mut self.standby);
        }

        // 5. Multi-Widget Desktop Suite (hingga 6 widget independen sekaligus, draggable + snap 16 DIP + S/M/L)
        let active_ids: HashSet<u32> = state.settings.desktop_widgets.iter().map(|w| w.id).collect();
        let stale_ids: Vec<u32> = self
            .widgets
            .keys()
            .copied()
            .filter(|id| !active_ids.contains(id))
            .collect();
        for id in stale_ids {
            if let Some(s) = self.widgets.remove(&id) {
                unsafe {
                    let _ = ShowWindow(s.hwnd, SW_HIDE);
                    let _ = DestroyWindow(s.hwnd);
                }
            }
        }
        for inst in &state.settings.desktop_widgets {
            let (tw, th) = inst.size.dims_dip();
            let needs_recreate = self
                .widgets
                .get(&inst.id)
                .is_none_or(|s| (s.w_dip - tw).abs() > 1.0 || (s.h_dip - th).abs() > 1.0);
            if needs_recreate {
                if let Some(old) = self.widgets.remove(&inst.id) {
                    unsafe {
                        let _ = ShowWindow(old.hwnd, SW_HIDE);
                        let _ = DestroyWindow(old.hwnd);
                    }
                }
                let wx_dip = inst
                    .x_dip
                    .clamp(work_area_dip.x + 8.0, (work_area_dip.right() - tw - 8.0).max(work_area_dip.x));
                let wy_dip = inst
                    .y_dip
                    .clamp(work_area_dip.y + 32.0, (work_area_dip.bottom() - th - 8.0).max(work_area_dip.y));
                if let Some(slot) = create_overlay_slot(
                    dev,
                    hinstance,
                    OverlayWindowSpec {
                        class_name: CLASS_WIDGET,
                        title: w!("Lumen Notch Widget"),
                        x_px: (wx_dip * scale).round() as i32,
                        y_px: (wy_dip * scale).round() as i32,
                        w_dip: tw,
                        h_dip: th,
                        dpi,
                        activate_focus: false,
                    },
                ) {
                    self.widgets.insert(inst.id, slot);
                }
            }
            if let Some(slot) = self.widgets.get_mut(&inst.id) {
                slot.hits.clear();
                slot.surface.begin_draw(dev);
                let canvas = Canvas::new(dev, state.settings.language.is_rtl());
                let shell = render_multi_widget_window(
                    &canvas,
                    slot.w_dip,
                    slot.h_dip,
                    inst,
                    state,
                    &palette,
                    &mut slot.hits,
                );
                let _ = slot.surface.end_draw_and_present(dev);
                apply_rounded_rgn(slot, shell, 20.0, scale);
            }
        }

        // 6. Sticky Note Melayang (posisi dapat ditarik bebas + snap 16 DIP & tersimpan)
        if !state.notes.sticky_notes().is_empty() {
            if self.sticky.is_none() {
                let sx_dip = state
                    .settings
                    .sticky_pos_x
                    .unwrap_or(work_area_dip.right() - STICKY_W_DIP - 20.0);
                let sy_dip = state.settings.sticky_pos_y.unwrap_or(work_area_dip.y + 204.0);
                let x_px = (sx_dip * scale).round() as i32;
                let y_px = (sy_dip * scale).round() as i32;
                self.sticky = create_overlay_slot(
                    dev,
                    hinstance,
                    OverlayWindowSpec {
                        class_name: CLASS_STICKY,
                        title: w!("Lumen Notch Sticky Note"),
                        x_px,
                        y_px,
                        w_dip: STICKY_W_DIP,
                        h_dip: STICKY_H_DIP,
                        dpi,
                        activate_focus: false,
                    },
                );
            }
            if let Some(slot) = &mut self.sticky {
                slot.hits.clear();
                slot.surface.begin_draw(dev);
                let canvas = Canvas::new(dev, state.settings.language.is_rtl());
                let shell = render_sticky_note_window(&canvas, slot.w_dip, slot.h_dip, state, &palette, &mut slot.hits);
                let _ = slot.surface.end_draw_and_present(dev);
                apply_rounded_rgn(slot, shell, 18.0, scale);
            }
        } else {
            destroy_slot(&mut self.sticky);
        }

        // 7. Desktop Top Menu Bar ala macOS (26 DIP di tepi atas, bolong tengah tepat untuk kapsul Notch!)
        if state.settings.topbar_enabled {
            if self.topbar.is_none() {
                let x_px = (work_area_dip.x * scale).round() as i32;
                let y_px = (work_area_dip.y * scale).round() as i32;
                self.topbar = create_overlay_slot(
                    dev,
                    hinstance,
                    OverlayWindowSpec {
                        class_name: CLASS_TOPBAR,
                        title: w!("Lumen Notch Top Bar"),
                        x_px,
                        y_px,
                        w_dip: work_area_dip.w,
                        h_dip: TOPBAR_H_DIP,
                        dpi,
                        activate_focus: false,
                    },
                );
            }
            if let Some(slot) = &mut self.topbar {
                slot.hits.clear();
                slot.surface.begin_draw(dev);
                let canvas = Canvas::new(dev, state.settings.language.is_rtl());
                render_topbar_window(&canvas, slot.w_dip, slot.h_dip, state, &palette, &mut slot.hits);
                let _ = slot.surface.end_draw_and_present(dev);
                // Potong area tengah selebar 260 DIP agar kapsul Notch selalu berada di atas & 100% dapat diklik
                let w_px = (slot.w_dip * scale).round() as i32;
                let h_px = (slot.h_dip * scale).round() as i32;
                let gap_half = (132.0 * scale).round() as i32;
                let mid = w_px / 2;
                let key = [0, 0, w_px, h_px, gap_half];
                if slot.last_rgn != Some(key) {
                    unsafe {
                        let left_r = CreateRectRgn(0, 0, (mid - gap_half).max(1), h_px);
                        let right_r = CreateRectRgn((mid + gap_half).min(w_px), 0, w_px, h_px);
                        if !left_r.is_invalid() && !right_r.is_invalid() {
                            let _ = CombineRgn(Some(left_r), Some(left_r), Some(right_r), RGN_OR);
                            let _ = DeleteObject(HGDIOBJ(right_r.0));
                            if SetWindowRgn(slot.hwnd, Some(left_r), true) == 0 {
                                let _ = DeleteObject(HGDIOBJ(left_r.0));
                            }
                        }
                    }
                    slot.last_rgn = Some(key);
                }
                // Jaga Z-order Top Bar SELALU tepat di bawah jendela Notch agar tidak pernah memotong header Notch!
                unsafe {
                    let _ = SetWindowPos(
                        slot.hwnd,
                        Some(main_hwnd),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
        } else {
            destroy_slot(&mut self.topbar);
        }

        // 8. Fullscreen Launchpad Aplikasi (aktif fokus keyboard)
        if state.launchpad_open {
            if self.launchpad.is_none() {
                let x_px = (work_area_dip.x * scale).round() as i32;
                let y_px = (work_area_dip.y * scale).round() as i32;
                self.launchpad = create_overlay_slot(
                    dev,
                    hinstance,
                    OverlayWindowSpec {
                        class_name: CLASS_LAUNCHPAD,
                        title: w!("Lumen Notch Launchpad"),
                        x_px,
                        y_px,
                        w_dip: work_area_dip.w,
                        h_dip: work_area_dip.h,
                        dpi,
                        activate_focus: true,
                    },
                );
            }
            if let Some(slot) = &mut self.launchpad {
                slot.hits.clear();
                slot.surface.begin_draw(dev);
                let canvas = Canvas::new(dev, state.settings.language.is_rtl());
                render_launchpad_window(&canvas, slot.w_dip, slot.h_dip, state, &palette, &mut slot.hits);
                let _ = slot.surface.end_draw_and_present(dev);
            }
        } else {
            destroy_slot(&mut self.launchpad);
        }
    }

    /// Membuka overlay Screen Snip wilayah interaktif di atas tangkapan layar beku.
    #[allow(clippy::too_many_arguments)]
    pub fn open_snip(
        &mut self,
        dev: &GraphicsDevice,
        hinstance: HMODULE,
        dpi: f32,
        screen_w: u32,
        screen_h: u32,
        screen_bgra: Vec<u8>,
        state: &ShellState,
    ) {
        self.close_snip();
        let scale = dpi / 96.0;
        let w_dip = (screen_w as f32) / scale;
        let h_dip = (screen_h as f32) / scale;
        if let Some(slot) = create_overlay_slot(
            dev,
            hinstance,
            OverlayWindowSpec {
                class_name: CLASS_SNIP,
                title: w!("Lumen Notch Snip"),
                x_px: 0,
                y_px: 0,
                w_dip,
                h_dip,
                dpi,
                activate_focus: true,
            },
        ) {
            self.snip = Some(SnipSession {
                slot,
                screen_w,
                screen_h,
                screen_bgra: Arc::new(screen_bgra),
                scale,
                drag_start: None,
                drag_cur: None,
            });
            self.render_snip(dev, state);
        }
    }

    pub fn render_snip(&mut self, dev: &GraphicsDevice, state: &ShellState) {
        let Some(s) = &mut self.snip else {
            return;
        };
        let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 98);
        let sel = match (s.drag_start, s.drag_cur) {
            (Some((x0, y0)), Some((x1, y1))) => {
                let x = x0.min(x1);
                let y = y0.min(y1);
                let w = (x1 - x0).abs();
                let h = (y1 - y0).abs();
                if w > 3.0 && h > 3.0 {
                    Some(RectF::new(x, y, w, h))
                } else {
                    None
                }
            }
            _ => None,
        };
        s.slot.surface.begin_draw(dev);
        let canvas = Canvas::new(dev, false);
        render_snip_overlay(
            &canvas,
            s.slot.w_dip,
            s.slot.h_dip,
            s.screen_w,
            s.screen_h,
            &s.screen_bgra,
            sel,
            &p,
        );
        let _ = s.slot.surface.end_draw_and_present(dev);
    }

    pub fn close_snip(&mut self) {
        if let Some(s) = self.snip.take() {
            unsafe {
                let _ = ShowWindow(s.slot.hwnd, SW_HIDE);
                let _ = DestroyWindow(s.slot.hwnd);
            }
        }
    }

    /// Membuka overlay Color Picker Loupe 9x9 interaktif.
    #[allow(clippy::too_many_arguments)]
    pub fn open_color_picker(
        &mut self,
        dev: &GraphicsDevice,
        hinstance: HMODULE,
        dpi: f32,
        screen_w: u32,
        screen_h: u32,
        screen_bgra: Vec<u8>,
        init_x_dip: f32,
        init_y_dip: f32,
        state: &ShellState,
    ) {
        self.close_color_picker();
        let scale = dpi / 96.0;
        let w_dip = (screen_w as f32) / scale;
        let h_dip = (screen_h as f32) / scale;
        if let Some(slot) = create_overlay_slot(
            dev,
            hinstance,
            OverlayWindowSpec {
                class_name: CLASS_COLORPICK,
                title: w!("Lumen Notch Color Picker"),
                x_px: 0,
                y_px: 0,
                w_dip,
                h_dip,
                dpi,
                activate_focus: true,
            },
        ) {
            self.colorpick = Some(ColorPickSession {
                slot,
                screen_w,
                screen_h,
                screen_bgra: Arc::new(screen_bgra),
                scale,
                cursor_x_dip: init_x_dip,
                cursor_y_dip: init_y_dip,
                last_hex: "#0A84FF".to_string(),
                last_rgb: (10, 132, 255),
            });
            self.render_color_picker(dev, state);
        }
    }

    pub fn render_color_picker(&mut self, dev: &GraphicsDevice, state: &ShellState) {
        let Some(cp) = &mut self.colorpick else {
            return;
        };
        let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 98);
        cp.slot.surface.begin_draw(dev);
        let canvas = Canvas::new(dev, false);
        let (hex, r, g, b) = render_color_loupe_overlay(
            &canvas,
            cp.slot.w_dip,
            cp.slot.h_dip,
            cp.scale,
            cp.screen_w,
            cp.screen_h,
            &cp.screen_bgra,
            cp.cursor_x_dip,
            cp.cursor_y_dip,
            &p,
        );
        cp.last_hex = hex;
        cp.last_rgb = (r, g, b);
        let _ = cp.slot.surface.end_draw_and_present(dev);
    }

    pub fn close_color_picker(&mut self) {
        if let Some(cp) = self.colorpick.take() {
            unsafe {
                let _ = ShowWindow(cp.slot.hwnd, SW_HIDE);
                let _ = DestroyWindow(cp.slot.hwnd);
            }
        }
    }

    /// Mulai menarik salah satu Desktop Widget atau Sticky Note (bila klik di area bebas tombol).
    pub fn try_begin_drag_overlay(&mut self, hwnd: HWND, cursor_screen_x: i32, cursor_screen_y: i32) -> bool {
        let mut target: Option<(Option<u32>, f32, f32)> = None;
        for (&id, slot) in &self.widgets {
            if slot.hwnd == hwnd {
                target = Some((Some(id), slot.w_dip, slot.h_dip));
                break;
            }
        }
        if target.is_none() && self.sticky.as_ref().is_some_and(|s| s.hwnd == hwnd) {
            target = Some((None, STICKY_W_DIP, STICKY_H_DIP));
        }
        let Some((widget_id, w_dip, h_dip)) = target else {
            return false;
        };
        let mut wr = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut wr) }.is_err() {
            return false;
        }
        self.dragging_overlay = Some(DraggedOverlay {
            hwnd,
            widget_id,
            w_dip,
            h_dip,
            grab_dx_px: cursor_screen_x - wr.left,
            grab_dy_px: cursor_screen_y - wr.top,
        });
        true
    }

    pub fn move_dragged_overlay(&self, cursor_screen_x: i32, cursor_screen_y: i32) {
        if let Some(d) = self.dragging_overlay {
            let nx = cursor_screen_x - d.grab_dx_px;
            let ny = cursor_screen_y - d.grab_dy_px;
            unsafe {
                let _ = SetWindowPos(d.hwnd, None, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
            }
        }
    }

    /// Lepas tarikan & snap rapi ke kisi 16 DIP; mengembalikan `(Option<widget_id>, x_dip, y_dip)`.
    pub fn end_drag_overlay(&mut self, work_area_dip: RectF, dpi: f32) -> Option<(Option<u32>, f32, f32)> {
        let d = self.dragging_overlay.take()?;
        let scale = dpi / 96.0;
        let mut wr = RECT::default();
        if unsafe { GetWindowRect(d.hwnd, &mut wr) }.is_err() {
            return None;
        }
        let raw_x = (wr.left as f32) / scale;
        let raw_y = (wr.top as f32) / scale;
        let sx = snap_to_grid_16(raw_x).clamp(work_area_dip.x, (work_area_dip.right() - d.w_dip).max(work_area_dip.x));
        let sy = snap_to_grid_16(raw_y).clamp(work_area_dip.y + 28.0, (work_area_dip.bottom() - d.h_dip).max(work_area_dip.y));
        unsafe {
            let _ = SetWindowPos(
                d.hwnd,
                None,
                (sx * scale).round() as i32,
                (sy * scale).round() as i32,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        Some((d.widget_id, sx, sy))
    }

    /// Menampilkan menu klik-kanan native Win32 pada satu ikon Bottom Dock.
    pub fn show_dock_context_menu(
        hwnd: HWND,
        item_idx: usize,
        pinned: bool,
        running_hwnd: bool,
    ) -> Option<UiAction> {
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            let _ = AppendMenuW(menu, MF_STRING, 1, w!("Buka / Fokus"));
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                2,
                if pinned { w!("Lepas Sematan dari Dock") } else { w!("Sematkan di Dock") },
            );
            if running_hwnd {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                let _ = AppendMenuW(menu, MF_STRING, 3, w!("Minimalkan Jendela"));
                let _ = AppendMenuW(menu, MF_STRING, 4, w!("Tutup Jendela"));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, 5, w!("Pengaturan Dock & Pro..."));
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                Some(0),
                hwnd,
                None,
            )
            .0 as u32;
            let _ = DestroyMenu(menu);
            match cmd {
                1 => Some(UiAction::DockActivateItem(item_idx)),
                2 => Some(UiAction::DockTogglePinItem(item_idx)),
                3 => Some(UiAction::DockMinimizeItem(item_idx)),
                4 => Some(UiAction::DockCloseItem(item_idx)),
                5 => Some(UiAction::OpenSettings),
                _ => None,
            }
        }
    }

    pub fn is_right_click(msg: u32) -> bool {
        msg == WM_RBUTTONUP
    }

    pub fn hit_test_hwnd(&self, hwnd: HWND, x_dip: f32, y_dip: f32) -> Option<UiAction> {
        if let Some((_, slot)) = &self.dock_stack {
            if slot.hwnd == hwnd {
                return slot.hits.hit_test(x_dip, y_dip);
            }
        }
        if let Some(prev) = &self.dock_preview {
            if prev.slot.hwnd == hwnd {
                return prev.slot.hits.hit_test(x_dip, y_dip);
            }
        }
        for slot in self.widgets.values() {
            if slot.hwnd == hwnd {
                return slot.hits.hit_test(x_dip, y_dip);
            }
        }
        for slot in [
            &self.dock,
            &self.cc_flyout,
            &self.lyrics,
            &self.prompter,
            &self.standby,
            &self.sticky,
            &self.topbar,
            &self.launchpad,
        ]
        .into_iter()
        .flatten()
        {
            if slot.hwnd == hwnd {
                return slot.hits.hit_test(x_dip, y_dip);
            }
        }
        None
    }

    pub fn cursor_inside_any(&self, screen_x_px: i32, screen_y_px: i32) -> bool {
        let mut r = windows::Win32::Foundation::RECT::default();
        let check = |hwnd: HWND, r: &mut RECT| -> bool {
            (unsafe { GetWindowRect(hwnd, r).is_ok() })
                && screen_x_px >= r.left
                && screen_x_px <= r.right
                && screen_y_px >= r.top
                && screen_y_px <= r.bottom
        };
        if let Some((_, s)) = &self.dock_stack {
            if check(s.hwnd, &mut r) {
                return true;
            }
        }
        if let Some(p) = &self.dock_preview {
            if check(p.slot.hwnd, &mut r) {
                return true;
            }
        }
        for s in self.widgets.values() {
            if check(s.hwnd, &mut r) {
                return true;
            }
        }
        for slot in [
            &self.dock,
            &self.cc_flyout,
            &self.lyrics,
            &self.prompter,
            &self.standby,
            &self.sticky,
            &self.topbar,
            &self.launchpad,
        ]
        .into_iter()
        .flatten()
        {
            if check(slot.hwnd, &mut r) {
                return true;
            }
        }
        false
    }

    pub fn reposition_for_dpi(&mut self, work_area_dip: RectF, dpi: f32) {
        let scale = dpi / 96.0;
        if let Some(slot) = &mut self.dock {
            let x = ((work_area_dip.center_x() - slot.w_dip * 0.5) * scale).round() as i32;
            let y = ((work_area_dip.bottom() - slot.h_dip - 4.0) * scale).round() as i32;
            let w = (slot.w_dip * scale).round() as i32;
            let h = (slot.h_dip * scale).round() as i32;
            unsafe {
                let _ = SetWindowPos(slot.hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
            }
            slot.last_rgn = None;
        }
    }

    pub fn track_dock_leave(&mut self, hwnd: HWND) {
        if !self.dock_tracking {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            unsafe {
                let _ = TrackMouseEvent(&mut tme);
            }
            self.dock_tracking = true;
        }
    }

    pub fn handle_common_nc(msg: u32) -> Option<LRESULT> {
        match msg {
            WM_NCPAINT => Some(LRESULT(0)),
            WM_NCACTIVATE => Some(LRESULT(1)),
            WM_ERASEBKGND => Some(LRESULT(1)),
            _ => None,
        }
    }

    pub fn is_escape_key(msg: u32, wparam: WPARAM) -> bool {
        msg == WM_KEYDOWN && (wparam.0 as u16) == VK_ESCAPE.0
    }

    pub fn is_mouse_leave(msg: u32) -> bool {
        msg == WM_MOUSELEAVE
    }

    pub fn is_click_or_move(msg: u32) -> (bool, bool, bool) {
        (msg == WM_LBUTTONDOWN, msg == WM_MOUSEMOVE, msg == WM_PAINT)
    }

    pub fn def_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

impl Drop for ProWindows {
    fn drop(&mut self) {
        self.close_snip();
        self.close_color_picker();
        destroy_dock_preview(&mut self.dock_preview);
        if let Some((_, s)) = self.dock_stack.take() {
            unsafe {
                let _ = ShowWindow(s.hwnd, SW_HIDE);
                let _ = DestroyWindow(s.hwnd);
            }
        }
        for (_, s) in std::mem::take(&mut self.widgets) {
            unsafe {
                let _ = ShowWindow(s.hwnd, SW_HIDE);
                let _ = DestroyWindow(s.hwnd);
            }
        }
        destroy_slot(&mut self.dock);
        destroy_slot(&mut self.cc_flyout);
        destroy_slot(&mut self.lyrics);
        destroy_slot(&mut self.prompter);
        destroy_slot(&mut self.standby);
        destroy_slot(&mut self.sticky);
        destroy_slot(&mut self.topbar);
        destroy_slot(&mut self.launchpad);
    }
}
