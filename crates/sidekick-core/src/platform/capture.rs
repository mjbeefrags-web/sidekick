//! One-shot capture through Windows Graphics Capture.
//!
//! Each call takes a single frame and ends the session. Windows draws its own border around what
//! is captured, and Sidekick leaves that on.

use std::{sync::mpsc, time::Duration};

use windows::{
    Foundation::TypedEventHandler,
    Graphics::{
        Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession},
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    },
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D::D3D_DRIVER_TYPE_WARP,
            Direct3D11::{
                D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
                D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device, ID3D11Texture2D,
            },
            Dxgi::IDXGIDevice,
        },
        System::WinRT::{
            Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
            Graphics::Capture::IGraphicsCaptureItemInterop,
        },
    },
    core::{Interface, factory},
};

use crate::{CoreError, Result, context::Image};

/// Longest edge sent to a model. Larger images are scaled down by providers anyway.
const MAX_EDGE: u32 = 1568;

pub struct Frame {
    /// Tightly packed BGRA.
    pub bgra: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub fn supported() -> bool {
    GraphicsCaptureSession::IsSupported().unwrap_or(false)
}

pub fn item_for_window(hwnd: isize) -> Result<GraphicsCaptureItem> {
    let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
    // SAFETY: Windows validates the handle and returns an error if the window is gone.
    unsafe { interop.CreateForWindow(HWND(hwnd as *mut _)) }
        .map_err(|_| CoreError::new("capture_failed", "That window can't be captured. Pick a window or screen instead."))
}

fn device() -> windows::core::Result<ID3D11Device> {
    let mut last = None;
    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let mut device = None;
        // SAFETY: standard device creation; the output pointer is valid.
        let made = unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        };
        match (made, device) {
            (Ok(()), Some(d)) => return Ok(d),
            (Err(e), _) => last = Some(e),
            _ => {}
        }
    }
    Err(last.unwrap_or_else(windows::core::Error::empty))
}

/// Blocks until one frame arrives. Call from a worker thread.
pub fn grab(item: &GraphicsCaptureItem) -> Result<Frame> {
    let no_frame = || {
        CoreError::new("capture_failed", "Windows didn't return a picture. If the window is minimised, restore it and try again.")
    };
    let d3d = device()?;
    // SAFETY: COM calls on interfaces owned by this function; mapped memory is read only within
    // the bounds Windows reports and is unmapped before release.
    unsafe {
        let inspectable = CreateDirect3D11DeviceFromDXGIDevice(&d3d.cast::<IDXGIDevice>()?)?;
        let rt_device: IDirect3DDevice = inspectable.cast()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &rt_device,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            1,
            item.Size()?,
        )?;
        let session = pool.CreateCaptureSession(item)?;
        let (tx, rx) = mpsc::channel();
        pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
            let _ = tx.send(());
            Ok(())
        }))?;
        session.StartCapture()?;
        let arrived = rx.recv_timeout(Duration::from_secs(3));
        let frame = arrived.map_err(|_| no_frame()).and_then(|()| pool.TryGetNextFrame().map_err(|_| no_frame()));
        let copied = frame.and_then(|frame| {
            let size = frame.ContentSize()?;
            let texture: ID3D11Texture2D = frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            let width = desc.Width.min(size.Width.max(0) as u32);
            let height = desc.Height.min(size.Height.max(0) as u32);
            if width == 0 || height == 0 {
                return Err(no_frame());
            }
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            desc.MiscFlags = 0;
            let mut staging = None;
            d3d.CreateTexture2D(&desc, None, Some(&mut staging))?;
            let staging = staging.ok_or_else(no_frame)?;
            let context = d3d.GetImmediateContext()?;
            context.CopyResource(&staging, &texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let row = width as usize * 4;
            let mut bgra = Vec::with_capacity(row * height as usize);
            for y in 0..height as usize {
                let start = mapped.pData.cast::<u8>().add(y * mapped.RowPitch as usize);
                bgra.extend_from_slice(std::slice::from_raw_parts(start, row));
            }
            context.Unmap(&staging, 0);
            Ok(Frame { bgra, width, height })
        });
        let _ = session.Close();
        let _ = pool.Close();
        copied
    }
}

/// Scales to at most [`MAX_EDGE`] by averaging, and encodes as PNG. `channels` is the order of the
/// first three bytes of each pixel.
pub fn to_png(pixels: &[u8], width: u32, height: u32, channels: [usize; 3]) -> Result<Image> {
    let failed = || CoreError::system("The picture couldn't be prepared.");
    if width == 0 || height == 0 || pixels.len() < width as usize * height as usize * 4 {
        return Err(failed());
    }
    let scale = f64::from(MAX_EDGE) / f64::from(width.max(height));
    let (w, h) = if scale >= 1.0 {
        (width, height)
    } else {
        (((f64::from(width) * scale) as u32).max(1), ((f64::from(height) * scale) as u32).max(1))
    };
    let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
    for y in 0..h {
        let (y0, y1) = span(y, h, height);
        for x in 0..w {
            let (x0, x1) = span(x, w, width);
            let mut sum = [0u32; 3];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let at = (sy as usize * width as usize + sx as usize) * 4;
                    for (s, c) in sum.iter_mut().zip(channels) {
                        *s += u32::from(pixels[at + c]);
                    }
                }
            }
            let n = (x1 - x0) * (y1 - y0);
            rgb.extend(sum.map(|s| (s / n) as u8));
        }
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().and_then(|mut e| e.write_image_data(&rgb)).map_err(|_| failed())?;
    Ok(Image { bytes, media_type: "image/png", width: w, height: h })
}

/// Source pixels that cover target pixel `i`.
fn span(i: u32, target: u32, source: u32) -> (u32, u32) {
    let at = |i: u32| (u64::from(i) * u64::from(source) / u64::from(target)) as u32;
    let start = at(i);
    (start, at(i + 1).max(start + 1).min(source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_pictures_are_scaled_and_channels_swapped() {
        let blue = [255u8, 0, 0, 255].repeat(3200 * 800);
        let img = to_png(&blue, 3200, 800, [2, 1, 0]).unwrap();
        assert_eq!((img.width, img.height), (1568, 392));
        let mut r = png::Decoder::new(std::io::Cursor::new(&img.bytes)).read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        r.next_frame(&mut buf).unwrap();
        assert_eq!(&buf[..3], &[0, 0, 255]);
    }

    #[test]
    fn malformed_sizes_are_errors() {
        assert!(to_png(&[0; 4], 2, 2, [0, 1, 2]).is_err());
        assert!(to_png(&[], 0, 0, [0, 1, 2]).is_err());
    }
}
