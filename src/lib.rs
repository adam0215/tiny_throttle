//! Graphics shared by Tiny Throttle and Frottle Studio.
#![cfg(feature = "graphics")]

#[path = "rehearsal/readback.rs"]
pub mod readback;
pub mod world;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use sdl3::video::Window;
use send_wrapper::SendWrapper;

// wgpu requires Send + Sync even though Cocoa views are main-thread objects.
// SendWrapper checks the originating thread on each access and on destruction.
struct MacWindow(SendWrapper<Window>);
impl HasWindowHandle for MacWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}
impl HasDisplayHandle for MacWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}

pub fn surface(
    instance: &wgpu::Instance,
    window: &Window,
) -> Result<wgpu::Surface<'static>, Box<dyn std::error::Error>> {
    Ok(instance.create_surface(MacWindow(SendWrapper::new(window.clone())))?)
}
