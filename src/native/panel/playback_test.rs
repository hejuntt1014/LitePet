//! WebView2 playback checks for the isolated debug game. Keep test input in
//! this WebView: no system input, microphone, loopback capture or volume changes.
use super::Panel;
use anyhow::{Result, ensure};
use serde_json::json;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, Microsoft::Web::WebView2::Win32::ICoreWebView2_8,
};
use windows_core::{BOOL, HSTRING, Interface, w};
use wry::WebViewExtWindows;

impl Panel {
    pub fn click_in_game(&self, [x, y]: [f64; 2]) -> Result<()> {
        ensure!(
            x > 0. && y > 0. && x.is_finite() && y.is_finite(),
            "invalid game click"
        );
        let view = unsafe { self.view.controller().CoreWebView2()? };
        for (kind, buttons) in [("mousePressed", 1), ("mouseReleased", 0)] {
            let event = json!({"type":kind, "button":"left","buttons":buttons,"clickCount":1,"x":x,"y":y});
            let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|result, _| result));
            unsafe {
                view.CallDevToolsProtocolMethod(
                    w!("Input.dispatchMouseEvent"),
                    &HSTRING::from(event.to_string()),
                    &done,
                )?;
            }
        }
        Ok(())
    }

    pub fn playing_audio(&self) -> Result<bool> {
        let mut muted = BOOL::default();
        let mut playing = BOOL::default();
        unsafe {
            let view: ICoreWebView2_8 = self.view.controller().CoreWebView2()?.cast()?;
            view.IsMuted(&mut muted)?;
            view.IsDocumentPlayingAudio(&mut playing)?;
        }
        ensure!(!muted.as_bool(), "WebView2 audio is muted");
        Ok(playing.as_bool())
    }
}
