use super::super::{Action, status::Registration};
use super::{
    Reporter,
    menu::{self, Item, State},
};
use std::{ffi::c_void, sync::Mutex};
use tokio::sync::watch;

unsafe extern "C" {
    fn ms_menu_install(context: *const c_void, png: *const u8, length: usize) -> bool;
    fn ms_menu_remove();
    fn ms_menu_append(
        parent: *mut c_void,
        text: *const u8,
        length: usize,
        tag: isize,
        enabled: bool,
    ) -> *mut c_void;
}

struct Menu {
    reporter: Reporter,
    state: watch::Receiver<State>,
    actions: Mutex<Vec<Action>>,
}

struct StatusItem(Box<Menu>);

impl Drop for StatusItem {
    fn drop(&mut self) {
        unsafe { ms_menu_remove() }
    }
}

fn append(parent: *mut c_void, items: Vec<Item>, actions: &mut Vec<Action>) {
    for item in items {
        let (label, tag, enabled, children) = match item {
            Item::Action {
                label,
                action,
                enabled,
            } => {
                let tag = actions.len() as isize;
                actions.push(action);
                (label, tag, enabled, None)
            }
            Item::Submenu { label, items } => (label, -1, true, Some(items)),
            Item::Separator => (String::new(), -2, false, None),
        };
        let submenu = unsafe { ms_menu_append(parent, label.as_ptr(), label.len(), tag, enabled) };
        if let Some(children) = children {
            append(submenu, children, actions);
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ms_menu_populate(context: *const c_void, parent: *mut c_void) {
    let menu = unsafe { &*context.cast::<Menu>() };
    let mut actions = Vec::new();
    let state = *menu.state.borrow();
    append(parent, menu::entries(state), &mut actions);
    *menu
        .actions
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = actions;
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ms_menu_select(context: *const c_void, index: usize) {
    let menu = unsafe { &*context.cast::<Menu>() };
    let actions = menu
        .actions
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some(action) = actions.get(index) {
        menu.reporter.action(*action);
    }
}

pub(super) async fn run(
    reporter: &Reporter,
    mut cancelled: watch::Receiver<bool>,
    state: watch::Receiver<State>,
) -> Result<(), String> {
    let png = super::icon()?
        .encode_png()
        .map_err(|error| error.to_string())?;
    let item = StatusItem(Box::new(Menu {
        reporter: reporter.clone(),
        state,
        actions: Mutex::new(Vec::new()),
    }));
    if !unsafe { ms_menu_install(std::ptr::from_ref(&*item.0).cast(), png.as_ptr(), png.len()) } {
        return Err("Unable to create the macOS menu bar item".into());
    }
    reporter.status(Registration::Registered(String::new()));
    let _ = cancelled.changed().await;
    Ok(())
}
