//! Exercises the real Windows APIs that don't need a window on screen.

use std::sync::Arc;

use sidekick_core::platform::{
    Platform,
    windows::{Shell, WindowsPlatform},
};

struct NoShell;
impl Shell for NoShell {
    fn run_on_ui_thread(&self, _: Box<dyn FnOnce() + Send>) {}
    fn owner_window(&self) -> Option<isize> {
        None
    }
    fn set_capturing(&self, _: bool) {}
}

fn platform() -> WindowsPlatform {
    WindowsPlatform::new(Arc::new(NoShell), "SidekickTest")
}

#[tokio::test]
async fn system_status_has_plausible_numbers() {
    let s = platform().system_status().await.unwrap();
    println!("{s:#?}");
    assert!((0.0..=100.0).contains(&s.cpu_percent));
    assert!(s.memory_total_gb > 1.0 && s.memory_used_gb > 0.0 && s.memory_used_gb < s.memory_total_gb);
}

#[tokio::test]
async fn text_in_a_picture_is_recognised_on_this_pc() {
    let text = platform().image_text(include_bytes!("fixtures/screenshot.png").to_vec()).await.unwrap();
    assert!(text.contains("Meeting moved to Thursday"), "{text}");
}

#[tokio::test]
async fn text_in_a_pdf_is_recognised() {
    let content = "BT /F1 28 Tf 60 700 Td (Invoice total 420 euros) Tj ET";
    let objects = [
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_owned(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>".to_owned(),
        format!("<</Length {}>>stream\n{content}\nendstream", content.len()),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".to_owned(),
    ];
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = vec![];
    for (i, o) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf += &format!("{} 0 obj{o}endobj\n", i + 1);
    }
    let xref = pdf.len();
    pdf += &format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for o in offsets {
        pdf += &format!("{o:010} 00000 n \n");
    }
    pdf += &format!("trailer<</Size {}/Root 1 0 R>>\nstartxref\n{xref}\n%%EOF", objects.len() + 1);
    let read = platform().pdf_text(pdf.into_bytes()).await.unwrap();
    assert_eq!((read.read, read.total), (1, 1));
    assert!(read.text.contains("Invoice total 420"), "{}", read.text);
}

#[tokio::test]
async fn damaged_files_are_errors_not_crashes() {
    assert!(platform().image_text(b"\x89PNG\r\n\x1a\nnope".to_vec()).await.is_err());
    assert!(platform().pdf_text(b"%PDF-1.7 nope".to_vec()).await.is_err());
}

#[test]
fn a_closed_window_is_not_used() {
    let p = platform();
    assert_eq!(p.active_window().unwrap_err().code, "no_active_window");
    p.remember_active_window(0x7fff_fff0);
    assert_eq!(p.active_window().unwrap_err().code, "no_active_window");
}
