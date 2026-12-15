//! The Crux core (plan §6). It does no I/O: it asks for effects, which the router of `shared`
//! sends to a Rust executor (`effects`) or to the native shell.
//!
//! M1 skeleton: one event and one effect, enough to run the whole chain (bridge, generated
//! types, Android and iOS packages). The screens come with M5.

use crux_core::{
    App, Command,
    macros::effect,
    render::{RenderOperation, render},
};
use facet::Facet;
use serde::{Deserialize, Serialize};

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum Event {
    /// Sent by the shell once the core is created.
    Start,
}

// `Render` must stay the first variant: the FFI enum of `shared` lists only the effects that
// reach the shell, and bincode encodes the variant index.
#[effect(facet_typegen)]
#[derive(Debug)]
pub enum Effect {
    Render(RenderOperation),
}

#[derive(Debug, Default)]
pub struct Model {
    started: bool,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct ViewModel {
    pub started: bool,
}

#[derive(Default)]
pub struct JustIngredients;

impl App for JustIngredients {
    type Model = Model;
    type Event = Event;
    type ViewModel = ViewModel;
    type Effect = Effect;

    fn update(&self, event: Event, model: &mut Model) -> Command<Effect, Event> {
        match event {
            Event::Start => {
                model.started = true;
                render()
            }
        }
    }

    fn view(&self, model: &Model) -> ViewModel {
        ViewModel {
            started: model.started,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crux_core::Core;

    #[test]
    fn start_renders_the_started_view() {
        let core: Core<JustIngredients> = Core::new();
        assert!(!core.view().started);

        let effects = core.process_event(Event::Start);

        assert!(matches!(effects.as_slice(), [Effect::Render(_)]));
        assert!(core.view().started);
    }
}
