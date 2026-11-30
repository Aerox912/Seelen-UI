use super::CreationQueue;
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

/// Run explicitly on a Windows desktop with WebView2. This Tauri app has no
/// Seelen plugins, no shell integration, and its own browser data directory.
#[test]
#[ignore = "requires an interactive Windows desktop with WebView2"]
fn tray_webview_opens_while_preview_creation_is_stalled() {
    let mut context = crate::tauri_context::get_context();
    context.config_mut().identifier = "com.seelen.widget-creation-test".into();
    context.config_mut().app.windows.clear();
    let app = tauri::Builder::default()
        .any_thread()
        .build(context)
        .unwrap();
    let handle = app.handle().clone();
    let queue = CreationQueue::default();
    let live = Arc::new(());
    let (started, preview_started) = mpsc::channel();
    let (release, stalled) = mpsc::channel();
    let (opened, result) = mpsc::channel();
    let timeout = Duration::from_secs(30);
    queue.schedule(Some("@seelen/weg-preview".into()), &live, move |_| {
        started.send(()).unwrap();
        let _ = stalled.recv_timeout(timeout);
    });
    preview_started.recv_timeout(timeout).unwrap();
    queue.schedule(Some("@seelen/system-tray".into()), &live, move |_| {
        let profile = std::env::temp_dir().join("seelen-widget-creation-test");
        let window = tauri::WebviewWindowBuilder::new(
            &handle,
            "tray-test",
            tauri::WebviewUrl::External("about:blank".parse().unwrap()),
        )
        .visible(false)
        .focused(false)
        .data_directory(profile)
        .build();
        let checked =
            window.and_then(|window| Ok(!window.hwnd()?.0.is_null() && !window.is_visible()?));
        let _ = opened.send(checked);
    });
    let handle = app.handle().clone();
    let check = std::thread::spawn(move || {
        let checked = result.recv_timeout(timeout);
        // Release the preview only after the tray has reported its native window.
        let still_stalled = release.send(()).is_ok();
        handle.exit(0);
        assert!(still_stalled);
        assert!(checked.unwrap().unwrap());
    });
    app.run_return(|_, _| {});
    check.join().unwrap();
}
