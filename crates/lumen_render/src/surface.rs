// [Diubah oleh Gemini - 2026-12-12] Surface DirectComposition live (HWND) + Present1 Dirty-Rect hemat bandwidth GPU/DWM (union 2-frame bebas ghosting) & Offscreen WARP QA

use crate::device::GraphicsDevice;
use std::cell::Cell;
use windows::core::{Error, Interface, Result};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1,
};
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Texture2D, D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_READ, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::DirectComposition::{IDCompositionTarget, IDCompositionVisual};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGISurface, IDXGISwapChain1, DXGI_PRESENT, DXGI_PRESENT_PARAMETERS, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

/// Surface DirectComposition premultiplied-alpha yang menempel langsung pada jendela Win32.
pub struct LiveSurface {
    pub width_px: u32,
    pub height_px: u32,
    pub dpi: f32,
    pub swap_chain: IDXGISwapChain1,
    pub target_bitmap: ID2D1Bitmap1,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    first_present_done: Cell<bool>,
    prev1_dirty_px: Cell<Option<RECT>>,
    prev2_dirty_px: Cell<Option<RECT>>,
}

impl LiveSurface {
    pub fn new(
        dev: &GraphicsDevice,
        hwnd: HWND,
        width_px: u32,
        height_px: u32,
        dpi: f32,
    ) -> Result<Self> {
        let w = width_px.max(1);
        let h = height_px.max(1);
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w,
            Height: h,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: 0,
        };

        let swap_chain: IDXGISwapChain1 = unsafe {
            dev.dxgi_factory
                .CreateSwapChainForComposition(&dev.d3d_device, &desc, None)?
        };

        let dcomp = dev.dcomp_device.as_ref().ok_or_else(Error::from_thread)?;
        let dcomp_target = unsafe { dcomp.CreateTargetForHwnd(hwnd, true)? };
        let dcomp_visual = unsafe { dcomp.CreateVisual()? };
        unsafe {
            dcomp_visual.SetContent(&swap_chain)?;
            dcomp_target.SetRoot(&dcomp_visual)?;
            dcomp.Commit()?;
        }

        let target_bitmap = create_swapchain_bitmap(dev, &swap_chain, dpi)?;
        Ok(Self {
            width_px: w,
            height_px: h,
            dpi,
            swap_chain,
            target_bitmap,
            _dcomp_target: dcomp_target,
            _dcomp_visual: dcomp_visual,
            first_present_done: Cell::new(false),
            prev1_dirty_px: Cell::new(None),
            prev2_dirty_px: Cell::new(None),
        })
    }

    pub fn resize(
        &mut self,
        dev: &GraphicsDevice,
        width_px: u32,
        height_px: u32,
        dpi: f32,
    ) -> Result<()> {
        let w = width_px.max(1);
        let h = height_px.max(1);
        if w == self.width_px && h == self.height_px && (dpi - self.dpi).abs() < 0.1 {
            return Ok(());
        }
        unsafe {
            dev.d2d_context.SetTarget(None);
        }
        // Lepas referensi backbuffer sebelum ResizeBuffers
        drop(std::mem::replace(
            &mut self.target_bitmap,
            create_dummy_bitmap(dev)?,
        ));
        unsafe {
            dev.d2d_context.SetTarget(None);
            self.swap_chain
                .ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, Default::default())?;
        }
        self.target_bitmap = create_swapchain_bitmap(dev, &self.swap_chain, dpi)?;
        self.width_px = w;
        self.height_px = h;
        self.dpi = dpi;
        self.first_present_done.set(false);
        self.prev1_dirty_px.set(None);
        self.prev2_dirty_px.set(None);
        Ok(())
    }

    pub fn begin_draw(&self, dev: &GraphicsDevice) {
        unsafe {
            dev.d2d_context.SetTarget(&self.target_bitmap);
            dev.d2d_context.SetDpi(self.dpi, self.dpi);
            dev.d2d_context.BeginDraw();
        }
    }

    pub fn end_draw_and_present(&self, dev: &GraphicsDevice) -> Result<()> {
        self.end_draw_and_present_dirty(dev, None)
    }

    /// Mengakhiri draw Direct2D dan mem-present hanya area `dirty_px` (di-union dengan 2 frame terakhir
    /// untuk double-buffered `FLIP_SEQUENTIAL` sehingga 0 ghosting & DWM hanya menyalin sebagian kecil piksel saat idle).
    pub fn end_draw_and_present_dirty(
        &self,
        dev: &GraphicsDevice,
        dirty_px: Option<RECT>,
    ) -> Result<()> {
        unsafe {
            dev.d2d_context.EndDraw(None, None)?;
        }
        let clamped = dirty_px.and_then(|r| clamp_dirty_rect(r, self.width_px as i32, self.height_px as i32));
        if !self.first_present_done.get() || clamped.is_none() {
            unsafe {
                self.swap_chain.Present(0, DXGI_PRESENT(0)).ok()?;
            }
            self.first_present_done.set(true);
            self.prev2_dirty_px.set(self.prev1_dirty_px.get());
            self.prev1_dirty_px.set(clamped);
            return Ok(());
        }
        let cur = clamped.unwrap();
        let merged = union_dirty_rects(self.prev2_dirty_px.get(), self.prev1_dirty_px.get(), cur);
        self.prev2_dirty_px.set(self.prev1_dirty_px.get());
        self.prev1_dirty_px.set(Some(cur));

        let total_area = (self.width_px as i64) * (self.height_px as i64);
        let dirty_area = ((merged.right - merged.left) as i64) * ((merged.bottom - merged.top) as i64);
        if dirty_area <= 0 || dirty_area * 4 >= total_area * 3 {
            unsafe {
                self.swap_chain.Present(0, DXGI_PRESENT(0)).ok()?;
            }
        } else {
            let mut rects = [merged];
            let params = DXGI_PRESENT_PARAMETERS {
                DirtyRectsCount: 1,
                pDirtyRects: rects.as_mut_ptr(),
                pScrollRect: std::ptr::null_mut(),
                pScrollOffset: std::ptr::null_mut(),
            };
            unsafe {
                self.swap_chain
                    .Present1(0, DXGI_PRESENT(0), &params)
                    .ok()?;
            }
        }
        Ok(())
    }
}

pub fn clamp_dirty_rect(r: RECT, max_w: i32, max_h: i32) -> Option<RECT> {
    let left = r.left.clamp(0, max_w);
    let top = r.top.clamp(0, max_h);
    let right = r.right.clamp(0, max_w);
    let bottom = r.bottom.clamp(0, max_h);
    if right > left && bottom > top {
        Some(RECT {
            left,
            top,
            right,
            bottom,
        })
    } else {
        None
    }
}

pub fn union_dirty_rects(a: Option<RECT>, b: Option<RECT>, c: RECT) -> RECT {
    let mut out = c;
    for opt in [a, b].into_iter().flatten() {
        out.left = out.left.min(opt.left);
        out.top = out.top.min(opt.top);
        out.right = out.right.max(opt.right);
        out.bottom = out.bottom.max(opt.bottom);
    }
    out
}

/// Surface offscreen D3D11 (biasanya WARP) untuk merender frame headless dan membaca piksel BGRA.
pub struct OffscreenSurface {
    pub width_px: u32,
    pub height_px: u32,
    pub dpi: f32,
    rt_texture: ID3D11Texture2D,
    staging_texture: ID3D11Texture2D,
    target_bitmap: ID2D1Bitmap1,
}

impl OffscreenSurface {
    pub fn new(dev: &GraphicsDevice, width_px: u32, height_px: u32, dpi: f32) -> Result<Self> {
        let w = width_px.max(1);
        let h = height_px.max(1);

        let rt_desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut rt_texture: Option<ID3D11Texture2D> = None;
        unsafe {
            dev.d3d_device
                .CreateTexture2D(&rt_desc, None, Some(&mut rt_texture))?;
        }
        let rt_texture = rt_texture.ok_or_else(Error::from_thread)?;

        let staging_desc = D3D11_TEXTURE2D_DESC {
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..rt_desc
        };
        let mut staging_texture: Option<ID3D11Texture2D> = None;
        unsafe {
            dev.d3d_device
                .CreateTexture2D(&staging_desc, None, Some(&mut staging_texture))?;
        }
        let staging_texture = staging_texture.ok_or_else(Error::from_thread)?;

        let surface: IDXGISurface = rt_texture.cast()?;
        let props = bitmap_props(dpi);
        let target_bitmap = unsafe {
            dev.d2d_context
                .CreateBitmapFromDxgiSurface(&surface, Some(&props))?
        };

        Ok(Self {
            width_px: w,
            height_px: h,
            dpi,
            rt_texture,
            staging_texture,
            target_bitmap,
        })
    }

    pub fn begin_draw(&self, dev: &GraphicsDevice) {
        unsafe {
            dev.d2d_context.SetTarget(&self.target_bitmap);
            dev.d2d_context.SetDpi(self.dpi, self.dpi);
            dev.d2d_context.BeginDraw();
        }
    }

    pub fn end_draw(&self, dev: &GraphicsDevice) -> Result<()> {
        unsafe {
            dev.d2d_context.EndDraw(None, None)?;
            dev.d2d_context.SetTarget(None);
        }
        Ok(())
    }

    /// Membaca hasil render sebagai buffer BGRA8 padat (`width_px * height_px * 4`).
    pub fn read_bgra(&self, dev: &GraphicsDevice) -> Result<Vec<u8>> {
        unsafe {
            dev.d3d_context
                .CopyResource(&self.staging_texture, &self.rt_texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            dev.d3d_context.Map(
                &self.staging_texture,
                0,
                D3D11_MAP_READ,
                0,
                Some(&mut mapped),
            )?;

            let row_bytes = (self.width_px as usize) * 4;
            let stride = mapped.RowPitch as usize;
            let mut out = vec![0u8; row_bytes * (self.height_px as usize)];
            let src = mapped.pData as *const u8;
            for y in 0..(self.height_px as usize) {
                let src_row = std::slice::from_raw_parts(src.add(y * stride), row_bytes);
                let dst_row = &mut out[y * row_bytes..(y + 1) * row_bytes];
                dst_row.copy_from_slice(src_row);
            }
            dev.d3d_context.Unmap(&self.staging_texture, 0);
            Ok(out)
        }
    }
}

fn bitmap_props(dpi: f32) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: dpi,
        dpiY: dpi,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        colorContext: std::mem::ManuallyDrop::new(None),
    }
}

fn create_swapchain_bitmap(
    dev: &GraphicsDevice,
    swap_chain: &IDXGISwapChain1,
    dpi: f32,
) -> Result<ID2D1Bitmap1> {
    let backbuf: IDXGISurface = unsafe { swap_chain.GetBuffer(0)? };
    let props = bitmap_props(dpi);
    unsafe {
        dev.d2d_context
            .CreateBitmapFromDxgiSurface(&backbuf, Some(&props))
    }
}

fn create_dummy_bitmap(dev: &GraphicsDevice) -> Result<ID2D1Bitmap1> {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
        colorContext: std::mem::ManuallyDrop::new(None),
    };
    unsafe {
        dev.d2d_context.CreateBitmap(
            windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U {
                width: 1,
                height: 1,
            },
            None,
            0,
            &props,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_rect_union_covers_double_buffered_previous_frames() {
        let f0 = RECT {
            left: 400,
            top: 0,
            right: 760,
            bottom: 64,
        };
        let f1 = RECT {
            left: 320,
            top: 0,
            right: 840,
            bottom: 72,
        };
        let f2 = RECT {
            left: 440,
            top: 0,
            right: 720,
            bottom: 58,
        };
        let merged = union_dirty_rects(Some(f0), Some(f1), f2);
        assert_eq!(merged.left, 320);
        assert_eq!(merged.top, 0);
        assert_eq!(merged.right, 840);
        assert_eq!(merged.bottom, 72);

        let clamped = clamp_dirty_rect(
            RECT {
                left: -20,
                top: -5,
                right: 2000,
                bottom: 500,
            },
            1260,
            465,
        )
        .expect("clamped rect valid");
        assert_eq!(clamped.left, 0);
        assert_eq!(clamped.top, 0);
        assert_eq!(clamped.right, 1260);
        assert_eq!(clamped.bottom, 465);
    }
}
