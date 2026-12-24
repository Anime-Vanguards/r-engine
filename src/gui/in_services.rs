//! What the crate `services` has of `gui`, which itself is in `gui`

use super::*;
use std::rc::Rc;

/// Installs the GUI's layout in `engine` (Engine.Start, after the engine's own behaviours, before the host's layers): its
/// state, invalidation hooks, getters, setters, methods and per-frame pass, and the LayerCollectors' order. Once: a later
/// call does nothing (a host's layer installs it in an engine started with `R_ENGINE_GUI_LAYOUT=0`). A server's layout has its
/// getters, setters and methods only, and the rest from the first read or observed StarterGui signal ([`wake`]; layout/install.rs `install_server`).
pub fn install(engine: &Rc<Engine>) {
    if engine.gui.layout.borrow().is_some() || engine.gui.sleeping.get() {
        return;
    }
    if engine.options.server() {
        layout::install_server(engine);
        hit::install(engine);
        *engine.gui.asleep.borrow_mut() = Some(Rc::downgrade(engine));
        engine.gui.sleeping.set(true);
        return;
    }
    layout::install(engine);
    path2d_layout::install(engine);
    layers::install(engine);
    hit::install(engine);
}
