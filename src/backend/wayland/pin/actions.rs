//! 【贴图】【动作执行】菜单关闭后交付图像变换、输出和独立编辑任务

use super::runtime::{Pin, Shell};
use crate::{
    AppResult,
    features::pinned_image::{actions, menu::PinAction},
};
use smithay_client_toolkit::{
    compositor::Region,
    shell::wlr_layer::{KeyboardInteractivity, Layer},
};
use wayland_client::QueueHandle;

impl Pin {
    /// 【贴图】【首次模型引导】临时交还输入和置顶层级，返回明确选择的模型文件，取消后恢复当前贴图
    pub fn model_guide(&mut self) -> AppResult<Option<crate::ocr::engine_choice::Source>> {
        let region = Region::new(&self.compositor)?;
        self.shell
            .surface()
            .set_input_region(Some(region.wl_region()));
        if let Shell::Layer(layer) = &self.shell {
            layer.set_layer(Layer::Bottom);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        }
        self.shell.surface().commit();
        let result = (|| {
            self.connection.flush()?;
            crate::features::ocr_model_guide::run()
        })();
        self.shell.surface().set_input_region(None);
        if let Shell::Layer(layer) = &self.shell {
            layer.set_layer(Layer::Top);
            layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        }
        self.shell.surface().commit();
        let restored = self.connection.flush();
        let selected = result?;
        restored?;
        Ok(selected)
    }
    /// 【贴图】【模态保存】另存为期间降低置顶层级并关闭输入；返回保存结果，取消或失败后恢复原角色
    fn save_as(&mut self) -> AppResult {
        let png = self.image.png()?;
        let region = Region::new(&self.compositor)?;
        self.shell
            .surface()
            .set_input_region(Some(region.wl_region()));
        if let Shell::Layer(layer) = &self.shell {
            layer.set_layer(Layer::Bottom);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        }
        self.shell.surface().commit();
        let result = (|| {
            self.connection.flush()?;
            actions::save(png, self.image.density)
        })();
        // 1. 【贴图】【模态结束】恢复置顶和输入，不改变原图、倍率或文字选择
        self.shell.surface().set_input_region(None);
        if let Shell::Layer(layer) = &self.shell {
            layer.set_layer(Layer::Top);
            layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        }
        self.shell.surface().commit();
        let restored = self.connection.flush();
        result?;
        restored?;
        Ok(())
    }
    /// 【贴图】【错误反馈】记录 result 中的失败并发送桌面通知；成功不增加无用提示
    pub fn report(&mut self, result: AppResult) {
        if let Err(error) = result {
            self.feedback.error(&error.to_string());
            self.dirty = true;
            log::error!("【贴图】【菜单动作】动作失败: {error}");
            crate::backend::notify::send_blocking(crate::backend::notify::Notice::Failed(
                error.to_string(),
            ));
        }
    }

    /// 【贴图】【菜单执行】关闭菜单后执行 action；qh 用于重建置顶角色，不销毁原图
    pub fn action(&mut self, action: PinAction, qh: &QueueHandle<Self>) {
        if !self.menu_enabled(action) {
            return;
        }
        self.popup = None;
        let result: AppResult = (|| {
            // 1. 【贴图】【抓取释放】嵌套保存窗口进入阻塞循环前必须发送旧菜单销毁请求
            self.connection.flush()?;
            match action {
                PinAction::RotateLeft | PinAction::RotateRight => {
                    let clockwise = action == PinAction::RotateRight;
                    self.clear_ocr();
                    self.image.rotate(clockwise)?;
                    self.image_source = None;
                    self.feedback.rotated(clockwise);
                    self.resize(true, qh);
                    if self.text_selection {
                        self.start_ocr()?;
                    }
                }
                PinAction::ZoomIn | PinAction::ZoomOut | PinAction::ResetSize => {
                    let zoom = if action == PinAction::ResetSize {
                        1.0
                    } else {
                        self.image.zoom
                            * if action == PinAction::ZoomIn {
                                1.18
                            } else {
                                1.0 / 1.18
                            }
                    };
                    self.image.scale(zoom);
                    self.resize(true, qh);
                    self.feedback.zoom(self.image.zoom);
                }
                PinAction::AlwaysOnTop => {
                    let enabled = !self.image.always_on_top;
                    if self.gnome.can_configure() && !self.gnome.configure(None, enabled) {
                        return Err("GNOME could not update the pin's Always on Top state".into());
                    }
                    crate::config::pinned_preferences::save(
                        crate::config::pinned_preferences::Preference::AlwaysOnTop,
                        enabled,
                    )?;
                    self.image.always_on_top = enabled;
                    self.feedback.topmost(enabled);
                    if !self.gnome.can_configure() {
                        self.recreate(qh);
                        self.resize(false, qh);
                    }
                    self.dirty = true;
                }
                PinAction::Edit => actions::edit(
                    &self.image.png()?,
                    self.image.density,
                    self.image.zoom,
                    matches!(self.shell, Shell::Layer(_)).then_some(self.position),
                )?,
                PinAction::ScanCode => crate::features::code_scan::transport::spawn_from_pin(
                    &self.image.png()?,
                    self.image.always_on_top,
                )?,
                PinAction::Copy => {
                    let png = crate::features::pinned_image::density::with_dpr(
                        self.image.png()?,
                        self.image.density,
                    );
                    crate::backend::initialize_clipboard().copy_image_to_clipboard(&png)?;
                    self.feedback.copied_image();
                    self.dirty = true;
                }
                PinAction::CopySelectedText => {
                    crate::utils::copy_to_clipboard(&self.text.line_text(true))?;
                    self.feedback.copied_text();
                    self.dirty = true;
                }
                PinAction::CopyImageText => {
                    if self.text.is_active() {
                        let content = self.text.line_text(false);
                        if content.is_empty() {
                            self.feedback.no_text();
                        } else {
                            crate::utils::copy_to_clipboard(&content)?;
                            self.feedback.copied_text();
                        }
                        self.dirty = true;
                    } else {
                        self.copy_after_ocr = true;
                        if !self.start_ocr()? {
                            self.copy_after_ocr = false;
                        }
                    }
                }
                PinAction::TextSelection => {
                    let enabled = !self.text_selection;
                    crate::config::pinned_preferences::save(
                        crate::config::pinned_preferences::Preference::AutoTextSelection,
                        enabled,
                    )?;
                    self.text_selection = enabled;
                    if self.text_selection && !self.text.is_active() {
                        self.text_selection = self.start_ocr()?;
                    } else {
                        self.feedback.text_selection(self.text_selection);
                    }
                    self.text.deselect();
                    self.selecting = false;
                    self.dirty = true;
                }
                PinAction::SaveAs => self.save_as()?,
                PinAction::Close => self.exit = true,
                PinAction::Translate => self.request_translation()?,
                PinAction::ToggleTranslation => {
                    let next = !self.translation.active;
                    self.set_translation_active(next);
                    if self.translation.active == next {
                        self.feedback.translation_view(self.translation.active);
                    }
                }
                _ => {}
            }
            Ok(())
        })();
        self.report(result);
    }
}
