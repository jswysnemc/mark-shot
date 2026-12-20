pub mod compositor_shm;
pub mod cursor;

pub mod global;
pub mod keyboard;
pub mod layer;
pub mod output;
pub mod pointer;
#[cfg(test)]
mod shm_lifecycle_tests;
pub(super) use crate::backend::pointer_coalescing;
pub(super) mod primary_selection;
mod scroll_window;
pub mod seat;
pub mod touch;
pub mod xdg;

use std::collections::HashMap;
use std::collections::VecDeque;

use crate::backend::wayland::utils::surface::SurfaceData;
use crate::types::{CursorIcon, Output, OverlayEvent};
use wayland_client::globals::registry_queue_init;
use wayland_protocols::wp::{
    fractional_scale::v1::client::{wp_fractional_scale_manager_v1, wp_fractional_scale_v1},
    viewporter::client::wp_viewporter,
};

use wayland_client::{Connection, EventQueue};

// new smithay
use smithay_client_toolkit::output::OutputState;
use smithay_client_toolkit::shm::Shm;

pub struct OverlayState {
    pub(crate) clipboard:
        Option<std::rc::Rc<std::cell::RefCell<crate::backend::wayland::clipboard::core::Core>>>,
    pub(crate) defer_capture_frame: bool,
    pub(super) primary_selection: primary_selection::PrimarySelection,
    pub text_input: crate::backend::wayland::text_input::TextInput,
    pub popup: Option<crate::backend::wayland::overlay_popup::OverlayPopup>,
    pub popup_grabs: VecDeque<(u32, wayland_client::protocol::wl_seat::WlSeat)>,
    // ── sctk ─────────────────────────────────────────────────────────────────────
    pub compositor_state: smithay_client_toolkit::compositor::CompositorState,
    pub shm: smithay_client_toolkit::shm::Shm,
    pub xdg_shell: smithay_client_toolkit::shell::xdg::XdgShell,
    pub registry_state: smithay_client_toolkit::registry::RegistryState,
    pub output_state: smithay_client_toolkit::output::OutputState,
    pub seat: smithay_client_toolkit::seat::SeatState,
    pub pool: crate::backend::wayland::utils::shm_pool::SlotPool,
    // ── wayland protocol ─────────────────────────────────────────────────────────
    pub outputs: Vec<Output>,
    pub frac: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    pub frac_scale: Option<wp_fractional_scale_v1::WpFractionalScaleV1>,
    pub viewporter: Option<wp_viewporter::WpViewporter>,
    pub subcompositor: Option<smithay_client_toolkit::subcompositor::SubcompositorState>,
    pub layer_shell: Option<smithay_client_toolkit::shell::wlr_layer::LayerShell>,
    pub probe: Option<Probe>,
    pub(crate) recording_edges: Vec<crate::backend::recording_frame::wayland::Edge>,
    // ── pointer ──────────────────────────────────────────────────────────────────
    pub cursors: HashMap<wayland_client::protocol::wl_seat::WlSeat, cursor::Pointer>,
    pub pointer_seat: Option<wayland_client::protocol::wl_seat::WlSeat>,
    pub pointer_enter_serial: u32,
    pub pointer_surface_idx: Option<usize>,
    /// 【触摸屏】【触控座席】提供 wl_touch 能力的座席，供触摸事件复用菜单抓取与剪贴板授权
    pub touch_seat: Option<wayland_client::protocol::wl_seat::WlSeat>,
    pub touch: Option<wayland_client::protocol::wl_touch::WlTouch>,
    /// 【触摸屏】【单指追踪】只把第一根手指映射为指针，第二条触点按下时忽略
    pub touch_active: bool,
    pub touch_id: i32,
    pub touch_surface: Option<wayland_client::protocol::wl_surface::WlSurface>,
    pub touch_position: (f64, f64),
    // current cursor shape, and flag is it applied for last enter
    pub current_cursor_icon: CursorIcon,
    pub cursor_applied_since_enter: bool,
    // ── ui & input state ─────────────────────────────────────────────────────────
    pub surfaces: HashMap<usize, SurfaceData>,
    pub image_window: Option<(u32, u32)>,
    pub image_minimum: (u32, u32),
    pub image_maximized: bool,
    pub events: VecDeque<OverlayEvent>,
    pub scale: f64,
    pub pending_flush: bool,
    pub configure_error: Option<String>,
    pub mods: crate::keys::Mods,
}

pub struct Probe {
    pub layer: smithay_client_toolkit::shell::wlr_layer::LayerSurface,
    pub buffer: Option<crate::backend::wayland::utils::shm::ShmBuffer>,
    pub output: Option<wayland_client::protocol::wl_output::WlOutput>,
}

pub struct OverlayRunTime {
    pub(super) globals: wayland_client::globals::GlobalList,
    pub event_queue: EventQueue<OverlayState>,
    pub state: OverlayState,
}

impl OverlayRunTime {
    pub fn new(conn: &Connection) -> Result<Self, Box<dyn std::error::Error>> {
        let (globals, mut event_queue) = registry_queue_init(conn)?;
        let qh = event_queue.handle();

        // ── sctk managers & protocols ─────────────────────────────────────────────────────────────────────
        let registry_state = smithay_client_toolkit::registry::RegistryState::new(&globals);
        let output_state = OutputState::new(&globals, &qh);
        let shm = Shm::bind(&globals, &qh)?;
        let compositor_state =
            smithay_client_toolkit::compositor::CompositorState::bind(&globals, &qh)?;
        let xdg_shell = smithay_client_toolkit::shell::xdg::XdgShell::bind(&globals, &qh)?;
        let seat = smithay_client_toolkit::seat::SeatState::new(&globals, &qh);
        let pool = crate::backend::wayland::utils::shm_pool::SlotPool::new(256 * 1024, &shm)?;

        // ── other wayland globals ─────────────────────────────────────────────────────────────────────────
        let frac = globals
            .bind::<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, _, _>(
                &qh,
                1..=1,
                (),
            )
            .ok();
        let viewporter = globals
            .bind::<wp_viewporter::WpViewporter, _, _>(&qh, 1..=1, ())
            .ok();

        // ───── construction
        let mut state = OverlayState::new(
            compositor_state,
            shm,
            xdg_shell,
            registry_state,
            output_state,
            seat,
            pool,
            frac,
            viewporter,
        );
        state.subcompositor = smithay_client_toolkit::subcompositor::SubcompositorState::bind(
            state.compositor_state.wl_compositor().clone(),
            &globals,
            &qh,
        )
        .ok();
        state.layer_shell =
            smithay_client_toolkit::shell::wlr_layer::LayerShell::bind(&globals, &qh).ok();
        state.text_input.manager = globals.bind::<wayland_protocols::wp::text_input::zv3::client::zwp_text_input_manager_v3::ZwpTextInputManagerV3, _, _>(&qh, 1..=1, ()).ok();
        state.clipboard = crate::backend::wayland::clipboard::core::Core::bind(&globals, &qh);

        // two roundtrips: first gets globals
        // second waits for events update
        event_queue.roundtrip(&mut state)?;
        event_queue.roundtrip(&mut state)?;
        if let Some(core) = &state.clipboard {
            for seat in state.seat.seats() {
                core.borrow_mut().seat(&seat, &qh);
            }
        }

        Ok(Self {
            globals,
            event_queue,
            state,
        })
    }
}

// ── overlaystate initialization ─────────────────────────────────────────────────────────────────────
impl OverlayState {
    pub fn new(
        compositor_state: smithay_client_toolkit::compositor::CompositorState,
        shm: smithay_client_toolkit::shm::Shm,
        xdg_shell: smithay_client_toolkit::shell::xdg::XdgShell,
        registry_state: smithay_client_toolkit::registry::RegistryState,
        output_state: smithay_client_toolkit::output::OutputState,
        seat: smithay_client_toolkit::seat::SeatState,
        pool: crate::backend::wayland::utils::shm_pool::SlotPool,
        frac: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
        viewporter: Option<wp_viewporter::WpViewporter>,
    ) -> Self {
        Self {
            clipboard: None,
            primary_selection: Default::default(),
            defer_capture_frame: false,
            text_input: Default::default(),
            popup: None,
            popup_grabs: VecDeque::new(),
            compositor_state,
            shm,
            xdg_shell,
            registry_state,
            output_state,
            seat,
            pool,
            frac,
            viewporter,
            subcompositor: None,
            layer_shell: None,
            probe: None,
            recording_edges: Vec::new(),

            cursors: HashMap::new(),
            pointer_seat: None,
            touch_seat: None,
            touch: None,
            touch_active: false,
            touch_id: -1,
            touch_surface: None,
            touch_position: (0.0, 0.0),
            current_cursor_icon: CursorIcon::default(),
            cursor_applied_since_enter: false,
            outputs: Vec::new(),
            surfaces: HashMap::new(),
            image_window: None,
            image_minimum: (320, 240),
            image_maximized: false,
            events: VecDeque::new(),
            frac_scale: None,
            pointer_surface_idx: None,
            scale: 0.0,
            pending_flush: false,
            configure_error: None,
            mods: crate::keys::Mods::default(),
            pointer_enter_serial: 0,
        }
    }
}
