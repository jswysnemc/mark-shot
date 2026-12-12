use super::{Popup, Surface};
use crate::{
    AppResult,
    backend::window::{WindowEvent, WindowPopupAction},
    types::popup_tree,
};

impl Surface {
    pub(super) fn sync_menus(&mut self) -> AppResult {
        let nodes = self.content.popup_nodes();
        if !popup_tree::valid(&nodes, self.content.popup_id()) {
            return Err("invalid macOS popup chain".into());
        }
        let keep = self
            .menus
            .iter()
            .zip(&nodes)
            .take_while(|(menu, node)| menu.id == node.id)
            .count();
        if keep < self.menus.len() {
            self.finish_menu(keep, None);
        }
        let scale = self.window.scale();
        for (index, node) in nodes.iter().enumerate() {
            let Some(frame) = self.content.popup_frame_for(node.id, scale) else {
                continue;
            };
            if let Some(menu) = self.menus.get_mut(index) {
                menu.paint(&frame)?;
            } else {
                let parent = self.menus.last().map_or(&self.window, |menu| &menu.window);
                let menu = Popup::open(parent, node.placement, &frame)?;
                let event = menu.configured(&self.window);
                self.menus.push(menu);
                self.content.popup_event(node.id, event);
            }
        }
        Ok(())
    }

    pub(super) fn menu_event(&mut self, index: usize, input: WindowEvent) {
        let Some(event) = super::events::popup(input) else {
            return;
        };
        let id = self.menus[index].id;
        match self.content.popup_event(id, event) {
            WindowPopupAction::Close => self.finish_menu(index, None),
            WindowPopupAction::CloseAll => self.finish_menu(0, None),
            WindowPopupAction::Activate(item) => self.finish_menu(index, Some(item)),
            WindowPopupAction::Redraw | WindowPopupAction::None => (),
        }
    }

    pub(super) fn finish_menu(&mut self, index: usize, item: Option<usize>) {
        let chosen = self.menus[index].id;
        let from = if item.is_some() { 0 } else { index };
        let mut closed = Vec::new();
        while self.menus.len() > from {
            closed.push(self.menus.pop().unwrap().id);
        }
        for id in closed {
            let action = self
                .content
                .popup_closed(id, if id == chosen { item } else { None });
            self.apply(action);
        }
    }
}
