// [Diubah oleh Gemini - 2026-12-12] Inisialisasi D3D11/D2D1/DirectWrite/DirectComposition + Cache Reusable Brush, StrokeStyle, TextFormat, & Bitmap VRAM (hemat CPU/RAM/Handle)

use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::{Error, Interface, Result};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    ID2D1SolidColorBrush, ID2D1StrokeStyle, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{DCompositionCreateDevice, IDCompositionDevice};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
};
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGIDevice3, IDXGIFactory2};

/// Backend driver D3D11 yang aktif.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverBackend {
    Hardware,
    Warp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TextFormatKey {
    pub weight: u8,
    pub size_tenths: u16,
    pub align: u8,
    pub center_v: bool,
    pub rtl: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct BitmapCacheKey {
    pub ptr: usize,
    pub len: usize,
    pub width: u32,
    pub height: u32,
    pub sample_hash: u64,
}

/// Kumpulan resource GPU/Direct2D/DirectWrite bersama (dapat dipakai live maupun headless WARP).
pub struct GraphicsDevice {
    pub backend: DriverBackend,
    pub d3d_device: ID3D11Device,
    pub d3d_context: ID3D11DeviceContext,
    pub dxgi_device: IDXGIDevice,
    pub dxgi_factory: IDXGIFactory2,
    pub d2d_factory: ID2D1Factory1,
    pub d2d_device: ID2D1Device,
    pub d2d_context: ID2D1DeviceContext,
    pub dwrite_factory: IDWriteFactory,
    pub dcomp_device: Option<IDCompositionDevice>,
    pub(crate) cached_solid_brush: RefCell<Option<ID2D1SolidColorBrush>>,
    pub(crate) cached_round_stroke: RefCell<Option<ID2D1StrokeStyle>>,
    pub(crate) cached_text_formats: RefCell<HashMap<TextFormatKey, IDWriteTextFormat>>,
    pub(crate) cached_bitmaps: RefCell<HashMap<BitmapCacheKey, ID2D1Bitmap1>>,
}

impl GraphicsDevice {
    /// Membuat device grafis live (mencoba Hardware terlebih dahulu, otomatis fallback ke WARP).
    pub fn new_live() -> Result<Self> {
        match Self::create_with_driver(D3D_DRIVER_TYPE_HARDWARE, true) {
            Ok(dev) => Ok(dev),
            Err(_) => Self::create_with_driver(D3D_DRIVER_TYPE_WARP, true),
        }
    }

    /// Membuat device software WARP murni untuk pengujian headless & render PNG QA tanpa jendela.
    pub fn new_headless_warp() -> Result<Self> {
        Self::create_with_driver(D3D_DRIVER_TYPE_WARP, false)
    }

    fn create_with_driver(driver_type: D3D_DRIVER_TYPE, with_dcomp: bool) -> Result<Self> {
        let levels = [
            D3D_FEATURE_LEVEL_11_1,
            D3D_FEATURE_LEVEL_11_0,
            D3D_FEATURE_LEVEL_10_1,
            D3D_FEATURE_LEVEL_10_0,
        ];
        let mut d3d_device: Option<ID3D11Device> = None;
        let mut d3d_context: Option<ID3D11DeviceContext> = None;

        unsafe {
            D3D11CreateDevice(
                None,
                driver_type,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                Some(&mut d3d_context),
            )?;
        }

        let d3d_device = d3d_device.ok_or_else(Error::from_thread)?;
        let d3d_context = d3d_context.ok_or_else(Error::from_thread)?;
        let dxgi_device: IDXGIDevice = d3d_device.cast()?;
        let dxgi_adapter = unsafe { dxgi_device.GetAdapter()? };
        let dxgi_factory: IDXGIFactory2 = unsafe { dxgi_adapter.GetParent()? };

        let d2d_factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let d2d_device: ID2D1Device = unsafe { d2d_factory.CreateDevice(&dxgi_device)? };
        let d2d_context: ID2D1DeviceContext =
            unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)? };

        let dwrite_factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };

        let dcomp_device = if with_dcomp {
            let dev: IDCompositionDevice = unsafe { DCompositionCreateDevice(&dxgi_device)? };
            Some(dev)
        } else {
            None
        };

        let backend = if driver_type == D3D_DRIVER_TYPE_HARDWARE {
            DriverBackend::Hardware
        } else {
            DriverBackend::Warp
        };

        Ok(Self {
            backend,
            d3d_device,
            d3d_context,
            dxgi_device,
            dxgi_factory,
            d2d_factory,
            d2d_device,
            d2d_context,
            dwrite_factory,
            dcomp_device,
            cached_solid_brush: RefCell::new(None),
            cached_round_stroke: RefCell::new(None),
            cached_text_formats: RefCell::new(HashMap::with_capacity(24)),
            cached_bitmaps: RefCell::new(HashMap::with_capacity(16)),
        })
    }

    /// Mengecek apakah perangkat D3D11 masih sehat (tidak terkena `DXGI_ERROR_DEVICE_REMOVED`).
    pub fn is_healthy(&self) -> bool {
        unsafe { self.d3d_device.GetDeviceRemovedReason().is_ok() }
    }

    /// Meminta driver DXGI melepas buffer sementara GPU & membersihkan cache bitmap VRAM saat overlay idle.
    pub fn trim_idle(&self) {
        self.cached_bitmaps.borrow_mut().clear();
        if let Ok(dxgi3) = self.dxgi_device.cast::<IDXGIDevice3>() {
            unsafe {
                dxgi3.Trim();
            }
        }
    }
}
