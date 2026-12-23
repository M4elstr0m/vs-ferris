//! One call into each of the game's graphics, sound and window libraries, which only a client can
//! answer. `just client-check` runs it; the chat and the log say what answered.

use vsferris::mods::open_tk_audio_open_al::open_tk::audio::open_al::{Al, AlGetString};
use vsferris::mods::open_tk_graphics::open_tk::graphics::open_gl::{Gl, StringName4};
use vsferris::mods::open_tk_windowing_graphics_library_framework::open_tk::windowing::graphics_library_framework::Glfw;
use vsferris::prelude::*;

#[derive(Default)]
struct EngineCheck;

#[vsferris::class(ModSystem)]
impl EngineCheck {
    fn start_client_side(&self, api: ClientApi) {
        let waiting = api.clone();
        api.event().on_level_finalize(move || {
            let api = waiting.clone();
            waiting
                .event()
                .register_callback(move |_| report(&api), 5000);
        });
    }
}

// On the game's main thread, where the graphics context is.
fn report(api: &ClientApi) {
    let answers = [
        (
            "OpenGL",
            try_call(|| Gl::get_string(StringName4::Renderer)),
        ),
        (
            "OpenAL",
            try_call(|| Al::get_al_get_string(AlGetString::Version)),
        ),
        ("GLFW", try_call(Glfw::version_string)),
    ];
    let mut worked = 0;
    for (library, answer) in &answers {
        match answer {
            Ok(said) if !said.is_empty() => {
                worked += 1;
                info!("ENGINECHECK ok: {library} says {said}");
                api.show_chat_message(&format!("{library}: {said}"));
            }
            other => error!("ENGINECHECK FAIL: {library}: {other:?}"),
        }
    }
    let summary = format!("ENGINECHECK done: {worked} of {} worked", answers.len());
    info!("{summary}");
    api.show_chat_message(&summary);
}
