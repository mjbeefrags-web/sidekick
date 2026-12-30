//! Text recognition with the OCR engine built into Windows. Nothing leaves the PC.

use windows::{
    Data::Pdf::PdfDocument,
    Graphics::Imaging::{BitmapDecoder, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::{DataWriter, IRandomAccessStream, InMemoryRandomAccessStream},
};

use super::PdfText;
use crate::{CoreError, Result};

const MAX_PDF_PAGES: u32 = 20;

fn stream(bytes: &[u8]) -> windows::core::Result<InMemoryRandomAccessStream> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream.GetOutputStreamAt(0)?)?;
    writer.WriteBytes(bytes)?;
    writer.StoreAsync()?.join()?;
    writer.DetachStream()?;
    stream.Seek(0)?;
    Ok(stream)
}

fn engine() -> Result<OcrEngine> {
    OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| {
        CoreError::new(
            "ocr_unavailable",
            "Windows has no text recognition for your languages. Add one in Windows Settings > Time & language.",
        )
    })
}

fn recognise(engine: &OcrEngine, source: &IRandomAccessStream) -> windows::core::Result<String> {
    let decoder = BitmapDecoder::CreateAsync(source)?.join()?;
    read_bitmap(engine, &decoder.GetSoftwareBitmapAsync()?.join()?)
}

fn read_bitmap(engine: &OcrEngine, bitmap: &SoftwareBitmap) -> windows::core::Result<String> {
    let bitmap = SoftwareBitmap::Convert(bitmap, BitmapPixelFormat::Gray8)?;
    let result = engine.RecognizeAsync(&bitmap)?.join()?;
    let mut out = String::new();
    for line in result.Lines()? {
        out.push_str(&line.Text()?.to_string_lossy());
        out.push('\n');
    }
    Ok(out.trim_end().to_owned())
}

/// Blocks while Windows works. Call from a worker thread.
pub fn image_text(bytes: &[u8]) -> Result<String> {
    let engine = engine()?;
    let source: IRandomAccessStream = windows::core::Interface::cast(&stream(bytes)?)?;
    recognise(&engine, &source).map_err(|_| CoreError::new("unsupported_file", "That picture couldn't be read."))
}

/// Reads a capture at full resolution, before it is scaled down for a model.
pub fn pixels_text(bgra: &[u8], width: u32, height: u32) -> Result<String> {
    let engine = engine()?;
    let read = || -> windows::core::Result<String> {
        let writer = DataWriter::new()?;
        writer.WriteBytes(bgra)?;
        let buffer = writer.DetachBuffer()?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, width as i32, height as i32)?;
        read_bitmap(&engine, &bitmap)
    };
    read().map_err(|_| CoreError::new("unsupported_file", "The text in that picture couldn't be read."))
}

pub fn pdf_text(bytes: &[u8]) -> Result<PdfText> {
    let engine = engine()?;
    let unreadable = |_| CoreError::new("unsupported_file", "That PDF couldn't be opened. It may be damaged or need a password.");
    let source: IRandomAccessStream = windows::core::Interface::cast(&stream(bytes)?)?;
    let pdf = PdfDocument::LoadFromStreamAsync(&source).and_then(|op| op.join()).map_err(unreadable)?;
    let total = pdf.PageCount()?;
    let read = total.min(MAX_PDF_PAGES);
    let mut text = String::new();
    for i in 0..read {
        let page = pdf.GetPage(i)?;
        let options = windows::Data::Pdf::PdfPageRenderOptions::new()?;
        // Pages are 96 dpi by default, which is too coarse for small print.
        options.SetDestinationWidth((page.Size()?.Width * 2.0).clamp(200.0, 2600.0) as u32)?;
        let picture = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&picture, &options)?.join()?;
        text.push_str(&format!("[Page {}]\n{}\n\n", i + 1, recognise(&engine, &windows::core::Interface::cast(&picture)?)?));
    }
    Ok(PdfText { text, read, total })
}
