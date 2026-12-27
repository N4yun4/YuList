//! Position and size of the window, kept from one run to the next.

use slint::{ComponentHandle, PhysicalPosition, PhysicalSize};

use super::{Bridge, MainWindow};
use crate::platform::window::is_reachable;
use crate::store::WindowPlace;

impl Bridge {
    pub(super) fn restore_place(&self, window: &MainWindow) {
        let saved = self
            .state
            .borrow()
            .as_ref()
            .and_then(|s| s.settings().window);
        let Some(place) = saved.filter(|p| is_reachable(p.x, p.y, p.width)) else {
            return;
        };
        self.place.set(Some(place));
        let window = window.window();
        window.set_size(PhysicalSize::new(place.width, place.height));
        window.set_position(PhysicalPosition::new(place.x, place.y));
        window.set_maximized(place.maximized);
    }

    pub(super) fn remember_place(&self) {
        self.ui(|window, _| {
            let window = window.window();
            let maximized = window.is_maximized();
            // A minimized window reports a position far off every screen, and a maximized
            // one a size that is of no use once it is restored.
            if window.is_minimized() || maximized {
                let place = self
                    .place
                    .get()
                    .map(|place| WindowPlace { maximized, ..place });
                self.place.set(place);
                return;
            }
            let (position, size) = (window.position(), window.size());
            self.place.set(Some(WindowPlace {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
                maximized: false,
            }));
        });
    }
}
