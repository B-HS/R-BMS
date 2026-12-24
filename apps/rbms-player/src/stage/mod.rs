//! The stages the app can be in and the state each one owns.
//!
//! A stage is one screen of the player: song select, the settings screens, the skin menu, the play
//! menu, the decide scene, loading, play and result. [`Stage`] is what [`crate::App`] dispatches on; everything that outlives a stage change
//! lives in [`crate::AppShared`] instead. Each screen implements [`StageHandler`], so the frame
//! loop and the window-event handler are a dispatch each rather than one long match per concern.

use std::time::Instant;

use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use crate::AppShared;
use crate::gamepad::{PadEvent, PadMark};
use crate::keyconfig::{Bindable, ControlAction};
use crate::pointer::{PointerInput, route_pointer};

pub(crate) mod canvas;
#[cfg(test)]
pub(crate) mod capture;
pub(crate) mod course_result;
pub(crate) mod decide;
pub(crate) mod folders;
#[cfg(test)]
mod input_tests;
pub(crate) mod keyconfig;
pub(crate) mod layout_pick;
pub(crate) mod loading;
pub(crate) mod online;
pub(crate) mod play;
pub(crate) mod play_menu;
pub(crate) mod practice;
pub(crate) mod presets;
pub(crate) mod preview_menu;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod render_tests_document;
#[cfg(test)]
mod render_tests_play;
#[cfg(test)]
mod render_tests_result;
#[cfg(test)]
mod render_tests_select;
#[cfg(test)]
mod render_tests_shell;
pub(crate) mod result;
pub(crate) mod scene_life;
pub(crate) mod select;
pub(crate) mod setting_search;
pub(crate) mod settings;
pub(crate) mod skin_menu;
pub(crate) mod tables;
pub(crate) mod today;

pub(crate) use canvas::Canvas;
#[cfg(test)]
pub(crate) use canvas::HeadlessCanvas;
pub(crate) use course_result::CourseResultState;
pub(crate) use decide::DecideState;
pub(crate) use folders::FoldersState;
pub(crate) use keyconfig::KeyConfigState;
pub(crate) use layout_pick::LayoutPickState;
pub(crate) use loading::{KeysoundLoad, LoadingState};
pub(crate) use online::OnlineState;
pub(crate) use play::PlayState;
pub(crate) use play_menu::PlayMenuState;
pub(crate) use practice::PracticeState;
pub(crate) use presets::PresetsState;
pub(crate) use result::ResultState;
pub(crate) use select::SelectState;
pub(crate) use setting_search::{FIND_KEY, FIND_KEY_NAME, Findable, FoundAt, SettingSearchState};
pub(crate) use settings::SettingsState;
pub(crate) use skin_menu::SkinMenuState;
pub(crate) use tables::TablesState;
pub(crate) use today::TodayState;

/// Which screen the app is currently running, together with the state that screen owns.
///
/// `Play`, `Select` and `Decide` are boxed: the session with its decoded BGA images, the browser
/// with its cached scene, and the decide scene with everything it shows of its chart would otherwise
/// set the size of every other variant and make each stage change a large memcpy. `SkinMenu` and
/// `PlayMenu` are boxed for the same reason: each holds a skin preview and whatever that is shown.
pub(crate) enum Stage {
    Select(Box<SelectState>),
    Settings(SettingsState),
    SkinMenu(Box<SkinMenuState>),
    PlayMenu(Box<PlayMenuState>),
    KeyConfig(KeyConfigState),
    Tables(TablesState),
    Folders(FoldersState),
    Presets(PresetsState),
    SettingSearch(Box<SettingSearchState>),
    Today(TodayState),
    Decide(Box<DecideState>),
    Loading(LoadingState),
    Play(Box<PlayState>),
    Result(ResultState),
    CourseResult(Box<CourseResultState>),
    Practice(Box<PracticeState>),
    LayoutPick(Box<LayoutPickState>),
    Online(Box<OnlineState>),
}

/// Which screen a stage is, without its state. Used where only the identity matters — the soak
/// log's stage column, the debug overlay, and the guards that ask "is a chart on screen right
/// now?" — so those stay comparable and constructible without building a whole screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StageId {
    Select,
    Settings,
    SkinMenu,
    PlayMenu,
    KeyConfig,
    Tables,
    Folders,
    Presets,
    SettingSearch,
    Today,
    Decide,
    Loading,
    Play,
    Result,
    CourseResult,
    Practice,
    LayoutPick,
    Online,
}

/// What a screen hands back to [`crate::App`] after an update, a key or a click.
///
/// The whole app changes screens through this one type, so the transition rule — run the leaving
/// screen's `on_exit`, swap, run the arriving screen's `on_enter` — lives in exactly one place.
pub(crate) enum Transition {
    /// Stay on this screen.
    Stay,
    /// Open a screen over this one; [`Transition::Back`] later resumes this one as it is now.
    Open(Stage),
    /// Replace this screen, leaving whatever it was opened over suspended underneath.
    To(Stage),
    /// Resume the screen this one was opened over, or the song browser when there is none.
    Back,
    /// Close the window.
    Quit,
}

/// Everything a screen is handed for one frame, one key or one click: the state that outlives a
/// stage change, plus this frame's clock.
pub(crate) struct FrameCtx<'a> {
    pub shared: &'a mut AppShared,
    pub now: Instant,
    pub dt: f32,
}

/// One keyboard event, already reduced to what the screens actually branch on. `pressed` is a
/// fresh press (auto-repeat excluded) and `released` is the key going back up, so a screen that
/// tracks held keys can tell a repeat from a release.
pub(crate) struct KeyInput<'a> {
    pub code: KeyCode,
    pub pressed: bool,
    pub released: bool,
    pub text: Option<&'a str>,
}

/// The Escape key going down, or with `pressed` false coming up.
fn escape_input(pressed: bool) -> KeyInput<'static> {
    KeyInput { code: KeyCode::Escape, pressed, released: !pressed, text: None }
}

/// Whether `target` is bound to two keys one of which is a key of a line being typed.
fn chord_has_a_key_of_the_word(shared: &AppShared, target: Bindable) -> bool {
    let bind = match target {
        Bindable::Control(action) => shared.keyconfig.control_bind(action),
        Bindable::Shortcut(shortcut) => shared.keyconfig.shortcut_bind(shortcut),
        Bindable::Lane(_) | Bindable::ScratchReverse(_) => None,
    };
    bind.is_some_and(|bind| bind.keys().into_iter().any(crate::keyconfig::belongs_to_a_typed_line))
}

/// Whether a mouse event is the left button going down, the one thing the built-in screens act on.
pub(crate) const fn is_left_press(button: MouseButton, pressed: bool) -> bool {
    pressed && matches!(button, MouseButton::Left)
}

/// One screen of the player.
///
/// `update` runs once per frame before drawing, `draw` paints the screen and records its clickable
/// regions, and the input methods translate a key, a mouse button, a drag or a turn of the wheel.
/// `on_enter`/`on_exit` carry the contracts a screen change has to honour — the select preview is
/// torn down on the way out of the browser, for instance, before anything else can touch the audio
/// engine.
pub(crate) trait StageHandler {
    fn update(&mut self, ctx: &mut FrameCtx<'_>) -> Transition;
    fn draw(&mut self, ctx: &mut FrameCtx<'_>, canvas: &mut Canvas<'_>);
    fn handle_key(&mut self, ctx: &mut FrameCtx<'_>, key: KeyInput<'_>) -> Transition;
    /// A mouse button going down or coming back up at `at`, in the logical space the screen is laid
    /// out in. A screen that only reacts to a click checks [`is_left_press`].
    fn handle_mouse(&mut self, ctx: &mut FrameCtx<'_>, at: (f32, f32), button: MouseButton, pressed: bool) -> Transition {
        let _ = (ctx, at, button, pressed);
        Transition::Stay
    }
    /// The cursor moving to `at` while a button is held.
    fn handle_mouse_drag(&mut self, ctx: &mut FrameCtx<'_>, at: (f32, f32)) -> Transition {
        let _ = (ctx, at);
        Transition::Stay
    }
    /// The wheel turning by `lines`, positive when it is rolled towards the player.
    fn handle_scroll(&mut self, ctx: &mut FrameCtx<'_>, lines: f32) -> Transition {
        let _ = (ctx, lines);
        Transition::Stay
    }
    /// What the window's input method reports while this screen is typed into: the text it is
    /// composing and the text it commits. A screen that takes no composed text is unchanged.
    fn handle_ime(&mut self, _ctx: &mut FrameCtx<'_>, _ime: &winit::event::Ime) {}
    /// One controller event, already debounced. A screen with no use for a controller is unchanged.
    fn handle_pad(&mut self, ctx: &mut FrameCtx<'_>, event: PadEvent) -> Transition {
        let _ = (ctx, event);
        Transition::Stay
    }
    fn on_enter(&mut self, ctx: &mut FrameCtx<'_>) {
        let _ = ctx;
    }
    fn on_exit(&mut self, ctx: &mut FrameCtx<'_>) {
        let _ = ctx;
    }
    /// The stage-specific lines of the debug overlay. Every screen but PLAY reports the browser.
    fn debug_lines(&self, ctx: &FrameCtx<'_>) -> Vec<String> {
        ctx.shared.browser_debug_lines()
    }

    /// Whether this screen is taking every key itself right now — a search box being typed into, a
    /// modal, a panel of its own. The app-wide overlays step aside while it is, so a shift key held
    /// to type a capital letter is not read as a request for the option panel.
    fn holds_keys(&self, ctx: &FrameCtx<'_>) -> bool {
        let _ = ctx;
        false
    }

    /// Whether this screen reads every key of the keyboard as the key it is, with no chord made of
    /// it and no key read as ESC: the key editor, whose own keys are what binds every other.
    fn reads_keys_as_they_are(&self) -> bool {
        false
    }

    /// Whether the controller's ESC going down reaches this screen as Escape right now. The key
    /// editor waiting for a controller element takes the element instead.
    fn takes_pad_escape(&self) -> bool {
        true
    }
}

impl StageId {
    /// Whether the screen is one a chart is loaded, played or looked back on in, so the values that chart
    /// remembers stay in the settings under it ([`crate::chart_memory`]).
    pub(crate) fn keeps_the_chart(self) -> bool {
        matches!(self, StageId::Decide | StageId::Loading | StageId::Play | StageId::Practice | StageId::Result)
    }

    /// Stage label used by the soak log and the debug overlay, kept stable so the CSV stays
    /// machine-readable.
    pub(crate) fn label(self) -> &'static str {
        match self {
            StageId::Select => "Select",
            StageId::Settings => "Settings",
            StageId::SkinMenu => "SkinMenu",
            StageId::PlayMenu => "PlayMenu",
            StageId::KeyConfig => "KeyConfig",
            StageId::Tables => "Tables",
            StageId::Folders => "Folders",
            StageId::Presets => "Presets",
            StageId::SettingSearch => "SettingSearch",
            StageId::Today => "Today",
            StageId::Decide => "Decide",
            StageId::Loading => "Loading",
            StageId::Play => "Play",
            StageId::Result => "Result",
            StageId::CourseResult => "CourseResult",
            StageId::Practice => "Practice",
            StageId::LayoutPick => "LayoutPick",
            StageId::Online => "Online",
        }
    }

    /// Every screen, for the tests that have to cover all of them.
    #[cfg(test)]
    pub(crate) const ALL: [StageId; 18] = [
        StageId::Select,
        StageId::Settings,
        StageId::SkinMenu,
        StageId::PlayMenu,
        StageId::KeyConfig,
        StageId::Tables,
        StageId::Folders,
        StageId::Presets,
        StageId::SettingSearch,
        StageId::Today,
        StageId::Decide,
        StageId::Loading,
        StageId::Play,
        StageId::Result,
        StageId::CourseResult,
        StageId::Practice,
        StageId::LayoutPick,
        StageId::Online,
    ];
}

impl Stage {
    pub(crate) fn id(&self) -> StageId {
        match self {
            Stage::Select(_) => StageId::Select,
            Stage::Settings(_) => StageId::Settings,
            Stage::SkinMenu(_) => StageId::SkinMenu,
            Stage::PlayMenu(_) => StageId::PlayMenu,
            Stage::KeyConfig(_) => StageId::KeyConfig,
            Stage::Tables(_) => StageId::Tables,
            Stage::Folders(_) => StageId::Folders,
            Stage::Presets(_) => StageId::Presets,
            Stage::SettingSearch(_) => StageId::SettingSearch,
            Stage::Today(_) => StageId::Today,
            Stage::Decide(_) => StageId::Decide,
            Stage::Loading(_) => StageId::Loading,
            Stage::Play(_) => StageId::Play,
            Stage::Result(_) => StageId::Result,
            Stage::CourseResult(_) => StageId::CourseResult,
            Stage::Practice(_) => StageId::Practice,
            Stage::LayoutPick(_) => StageId::LayoutPick,
            Stage::Online(_) => StageId::Online,
        }
    }

    /// The screen as a [`StageHandler`], so the dispatch below is written once per method.
    fn handler(&mut self) -> &mut dyn StageHandler {
        match self {
            Stage::Select(s) => s.as_mut(),
            Stage::Settings(s) => s,
            Stage::SkinMenu(s) => s.as_mut(),
            Stage::PlayMenu(s) => s.as_mut(),
            Stage::KeyConfig(s) => s,
            Stage::Tables(s) => s,
            Stage::Folders(s) => s,
            Stage::Presets(s) => s,
            Stage::SettingSearch(s) => s.as_mut(),
            Stage::Today(s) => s,
            Stage::Decide(s) => s.as_mut(),
            Stage::Loading(s) => s,
            Stage::Play(s) => s.as_mut(),
            Stage::Result(s) => s,
            Stage::CourseResult(s) => s.as_mut(),
            Stage::Practice(s) => s.as_mut(),
            Stage::LayoutPick(s) => s.as_mut(),
            Stage::Online(s) => s.as_mut(),
        }
    }

    fn view(&self) -> &dyn StageHandler {
        match self {
            Stage::Select(s) => s.as_ref(),
            Stage::Settings(s) => s,
            Stage::SkinMenu(s) => s.as_ref(),
            Stage::PlayMenu(s) => s.as_ref(),
            Stage::KeyConfig(s) => s,
            Stage::Tables(s) => s,
            Stage::Folders(s) => s,
            Stage::Presets(s) => s,
            Stage::SettingSearch(s) => s.as_ref(),
            Stage::Today(s) => s,
            Stage::Decide(s) => s.as_ref(),
            Stage::Loading(s) => s,
            Stage::Play(s) => s.as_ref(),
            Stage::Result(s) => s,
            Stage::CourseResult(s) => s.as_ref(),
            Stage::Practice(s) => s.as_ref(),
            Stage::LayoutPick(s) => s.as_ref(),
            Stage::Online(s) => s.as_ref(),
        }
    }

    pub(crate) fn update(&mut self, ctx: &mut FrameCtx<'_>) -> Transition {
        self.handler().update(ctx)
    }

    pub(crate) fn draw(&mut self, ctx: &mut FrameCtx<'_>, canvas: &mut Canvas<'_>) {
        self.handler().draw(ctx, canvas);
    }

    /// Route one key to the screen that is up, after the option overlay has had first refusal.
    ///
    /// The overlay is offered every key before the screen underneath sees it, because the whole
    /// point of it is that the list it is drawn over does not move while it is open. A key it does
    /// not take reaches the screen exactly as it would have.
    ///
    /// An editable text of a skin that is being typed into takes every key before anything else,
    /// the overlay and the held-key set included: what is typed must not press START or SELECT or
    /// open a panel.
    ///
    /// The held-key set the START, SELECT and key-index queries read is updated next, from every
    /// key, so a key the overlay or a text box took still counts as down.
    ///
    /// Then the key is read through what is bound to it, the same way on every screen:
    ///
    /// * A press that makes a chord of two keys ([`crate::keyconfig::KeyBind`]) hands the screen
    ///   the chord's control as a controller hands it one, or ESC as Escape going down; a chord's
    ///   shortcut is read from the key by the screen as any shortcut is
    ///   ([`AppShared::shortcut_for`]). The press then goes on as itself, but does nothing its key
    ///   alone is bound to. Its lane is still played in a run and is the chord's anywhere else. The
    ///   release that breaks ESC's chord is Escape coming up.
    /// * The key that is ESC's own reaches the screen as Escape, going down and coming up.
    /// * The key of the screenshot asks for one and reaches no screen. The key editor
    ///   reads it as any key.
    ///
    /// The key editor reads every key as it is ([`StageHandler::reads_keys_as_they_are`]), and a
    /// key of a search word that is being typed is a letter of the word: so long as the word is
    /// typed, two keys one of which is the word's are no chord.
    pub(crate) fn handle_key(&mut self, ctx: &mut FrameCtx<'_>, key: KeyInput<'_>) -> Transition {
        if ctx.shared.skin_text_key(&key) {
            return Transition::Stay;
        }
        ctx.shared.note_key(&key);
        let typing = self.takes_composed_text(ctx.shared);
        if key.pressed
            && !typing_takes(typing, key.code)
            && !self.view().reads_keys_as_they_are()
            && ctx.shared.control_for(key.code) == Some(ControlAction::Screenshot)
        {
            ctx.shared.screenshot_asked = true;
            return Transition::Stay;
        }
        if typing_takes(typing, key.code) || self.view().reads_keys_as_they_are() {
            ctx.shared.keyconfig.held.forget_chord_event();
            return self.deliver_key(ctx, key);
        }
        let keeps_lanes = self.id() == StageId::Play;
        if let Some(mut event) = ctx.shared.keyconfig.held.chord_event().cloned() {
            event.chords.retain(|target| !typing || !chord_has_a_key_of_the_word(ctx.shared, *target));
            ctx.shared.keyconfig.held.note_chord_event(crate::keyconfig::ChordEvent { keeps_lanes, ..event });
        }
        let event = ctx.shared.keyconfig.held.chord_event().cloned();
        let transition = self.key_through_bindings(ctx, key, event);
        ctx.shared.keyconfig.held.forget_chord_event();
        transition
    }

    /// Hand the screen what a key is bound to and then the key itself ([`Stage::handle_key`]),
    /// stopping at the first thing that moves the app to another screen.
    fn key_through_bindings(&mut self, ctx: &mut FrameCtx<'_>, key: KeyInput<'_>, event: Option<crate::keyconfig::ChordEvent>) -> Transition {
        let chords = event.as_ref().map(|event| event.chords.clone()).unwrap_or_default();
        for target in chords {
            let next = match target {
                Bindable::Control(ControlAction::Escape) => self.deliver_key(ctx, escape_input(key.pressed)),
                Bindable::Control(ControlAction::Screenshot) => {
                    ctx.shared.screenshot_asked |= key.pressed;
                    Transition::Stay
                }
                Bindable::Control(action) if key.pressed => self.handler().handle_pad(ctx, PadEvent::Control(action)),
                Bindable::Control(_) | Bindable::Shortcut(_) | Bindable::Lane(_) | Bindable::ScratchReverse(_) => Transition::Stay,
            };
            if !matches!(next, Transition::Stay) {
                return next;
            }
        }
        let made_a_chord = event.is_some_and(|event| event.pressed);
        let key = if !made_a_chord && ctx.shared.escape_key() == Some(key.code) { KeyInput { code: KeyCode::Escape, ..key } } else { key };
        self.deliver_key(ctx, key)
    }

    /// Hand one key to the option overlay, and to the screen when the overlay does not take it.
    fn deliver_key(&mut self, ctx: &mut FrameCtx<'_>, key: KeyInput<'_>) -> Transition {
        let holds_keys = self.view().holds_keys(ctx);
        if crate::app_options::options_key(ctx, self.id(), holds_keys, &key) {
            return Transition::Stay;
        }
        self.handler().handle_key(ctx, key)
    }

    /// Hand the screen that is up the key-up of every key the window reported as down, for a window
    /// that has lost focus.
    ///
    /// A window that is not in front is not told about what is released while it is away, and on
    /// macOS winit does not make up the key-ups it would on X11 and Windows (`KeyboardInput`'s
    /// `is_synthetic`). A long note held when the focus left would stay held to its end, and the lane
    /// would keep paying hell-charge gauge and taking mine damage. The reference gets these key-ups
    /// from its window library; this is the same thing done here. Each one goes the way a real key-up
    /// does, so a screen needs no focus case of its own, and a key already let go meets a screen
    /// that has nothing to release.
    pub(crate) fn release_keys_lost_with_focus(&mut self, ctx: &mut FrameCtx<'_>) -> Vec<Transition> {
        ctx.shared.held_key_codes().into_iter().map(|code| self.handle_key(ctx, KeyInput { code, pressed: false, released: true, text: None })).collect()
    }

    /// Route what the window's input method reports: to the editable text of a skin that is being
    /// typed into when there is one, and otherwise to the screen that is up.
    pub(crate) fn handle_ime(&mut self, ctx: &mut FrameCtx<'_>, ime: &winit::event::Ime) {
        if ctx.shared.skin_text_is_focused() {
            ctx.shared.skin_text_ime(ime);
        } else {
            self.handler().handle_ime(ctx, ime);
        }
    }

    /// Whether the screen that is up is typing a line an input method may compose into.
    pub(crate) fn takes_composed_text(&self, shared: &AppShared) -> bool {
        match self {
            Stage::Select(_) => shared.searching,
            Stage::Presets(screen) => screen.is_typing(),
            Stage::SettingSearch(_) => true,
            _ => false,
        }
    }

    /// Route one mouse event to the screen that is up, unless the option overlay is over it.
    pub(crate) fn handle_pointer(&mut self, ctx: &mut FrameCtx<'_>, at: (f32, f32), input: PointerInput) -> Transition {
        route_pointer(self.handler(), ctx, at, input)
    }

    /// Route one controller event to the screen that is up. The option overlay does not take these:
    /// it is opened and moved with keys, and a lane held on a controller must reach the run under it.
    ///
    /// ESC is the exception: it goes down and comes up as the Escape key, to the overlay and the
    /// screen alike, so every screen and every ESCAPE setting of a run takes it as it takes the key.
    /// A lane pressed by the element whose press made two elements held together is played in a
    /// run and is the pair's anywhere else. Which of the two an event is, and whether ESC went down
    /// or came up, is what its `mark` says.
    pub(crate) fn handle_marked_pad(&mut self, ctx: &mut FrameCtx<'_>, event: PadEvent, mark: PadMark) -> Transition {
        match event {
            PadEvent::Control(ControlAction::Escape) if mark.pressed && !self.view().takes_pad_escape() => Transition::Stay,
            PadEvent::Control(ControlAction::Escape) => self.deliver_key(ctx, escape_input(mark.pressed)),
            PadEvent::Control(ControlAction::Screenshot) if self.view().takes_pad_escape() => {
                ctx.shared.screenshot_asked = true;
                Transition::Stay
            }
            PadEvent::Lane { press: true, .. } if mark.made_a_chord && self.id() != StageId::Play => Transition::Stay,
            _ => self.handler().handle_pad(ctx, event),
        }
    }

    pub(crate) fn on_enter(&mut self, ctx: &mut FrameCtx<'_>) {
        self.handler().on_enter(ctx);
    }

    pub(crate) fn on_exit(&mut self, ctx: &mut FrameCtx<'_>) {
        self.handler().on_exit(ctx);
    }

    pub(crate) fn debug_lines(&self, ctx: &FrameCtx<'_>) -> Vec<String> {
        self.view().debug_lines(ctx)
    }
}

/// Whether a key belongs to the line being typed, if one is.
fn typing_takes(typing: bool, code: KeyCode) -> bool {
    typing && crate::keyconfig::belongs_to_a_typed_line(code)
}

impl std::fmt::Debug for Stage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id().label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Upper bound on the enum, so a stage change stays a small move rather than a large memcpy.
    /// Growing a screen's state past this means boxing that variant, not raising the bound.
    const STAGE_SIZE_LIMIT: usize = 192;

    #[test]
    fn the_stage_enum_stays_small_enough_to_move_cheaply() {
        assert!(std::mem::size_of::<Stage>() <= STAGE_SIZE_LIMIT, "Stage is {} bytes, over the {STAGE_SIZE_LIMIT} byte budget", std::mem::size_of::<Stage>());
    }
}
