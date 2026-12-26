//! Menu scheduling only. The world does not depend on Rune's frame clock.
#![no_std]

#[derive(Default)]
pub enum Overlay {
    #[default]
    Hidden,
    Visible,
}

impl Overlay {
    /// The window owner must also hide the native layer when closing the menu.
    pub fn draw<T>(&self, paint: impl FnOnce() -> T) -> Option<T> {
        match self {
            Self::Hidden => None,
            Self::Visible => Some(paint()),
        }
    }

    #[cfg(feature = "native")]
    pub fn present<S: 'static>(
        &self,
        layer: &mut rune::embed::LayerHost<S>,
    ) -> Option<rune::embed::EmbedFrame> {
        self.draw(|| layer.frame())
    }
}

#[cfg(feature = "native")]
pub fn menu_theme(dark: bool) -> rune_kit::Kit {
    rune_kit::Kit::neutral(dark)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_menu_does_no_work() {
        let mut frames = 0;
        let mut paint = || {
            frames += 1;
            frames
        };
        assert_eq!(Overlay::default().draw(&mut paint), None);
        assert_eq!(Overlay::Visible.draw(&mut paint), Some(1));
    }
}

#[cfg(feature = "native")]
extern crate alloc;
#[cfg(feature = "native")]
mod panel;
#[cfg(feature = "native")]
pub use panel::{Focus, Layout, MenuLayer, Panel, Row};
