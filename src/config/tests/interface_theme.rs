//! 【主题配置测试】【默认与保存】核对浅色默认、旧配色兼容及跨业务原子更新

use super::*;

/// 【主题配置测试】【默认浅色】空配置和模板都使用原版浅色角色；暗色配置只替换颜色，尺寸保持一致，无参数、无返回值
#[test]
fn light_is_the_default_and_dark_changes_only_colors() {
    let light = super::super::loading::parse("", "test");
    let dark = super::super::loading::parse("[ui]\ntheme = \"dark\"\n", "test");
    assert_eq!(light.ui.theme, Mode::Light);
    assert_eq!(light.theme, Theme::for_mode(Mode::Light));
    assert_eq!(dark.ui.theme, Mode::Dark);
    assert_eq!(dark.theme, Theme::for_mode(Mode::Dark));
    assert_eq!(dark.toolbar.background.get(), dark.theme.background);
    assert_eq!(light.theme.panel_height, dark.theme.panel_height);
    assert_eq!(light.theme.font_size, dark.theme.font_size);
}

/// 【主题配置测试】【覆盖优先】旧模板内置颜色使用默认浅色，显式自定义颜色与尺寸继续生效，未知名称回退浅色，无参数、无返回值
#[test]
fn legacy_background_and_explicit_colors_remain_compatible() {
    let read = |text| super::super::loading::parse(text, "test");
    let legacy = read("[theme]\nbackground = \"#0F1117E6\"\n");
    assert_eq!(legacy.ui.theme, Mode::Light);
    assert_eq!(
        legacy.theme.foreground,
        Theme::for_mode(Mode::Light).foreground
    );
    let explicit = read(
        "[ui]\ntheme = \"light\"\n[theme]\nbackground = \"#112233\"\nfont_size = 14.0\n[toolbar]\nicon = \"#AB1234\"\n",
    );
    assert_eq!(explicit.ui.theme, Mode::Light);
    assert_eq!(
        explicit.theme.background,
        crate::theme::Rgba(17, 34, 51, 255)
    );
    assert_eq!(explicit.theme.font_size, 14.0);
    assert_eq!(
        explicit.toolbar.icon.get(),
        crate::theme::Rgba(171, 18, 52, 255)
    );
    assert_eq!(read("[ui]\ntheme = \"missing\"\n").ui.theme, Mode::Light);
}

/// 【主题配置测试】【保留其他业务】两次保存只更新 ui.theme，注释、语言、历史和未知扩展配置保持原样，无参数、无返回值
#[test]
fn saving_a_theme_preserves_comments_language_and_other_sections() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "# retained\n[ui]\nlanguage = \"chinese\"\n[history]\nlimit = 23\n[custom]\nvalue = \"kept\"\n").unwrap();
    for mode in [Mode::Dark, Mode::Light] {
        save_at(&path, mode).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# retained\n"));
        let document: toml::Value = toml::from_str(&text).unwrap();
        assert_eq!(document["ui"]["theme"].as_str(), Some(mode.name()));
        assert_eq!(document["ui"]["language"].as_str(), Some("chinese"));
        assert_eq!(document["history"]["limit"].as_integer(), Some(23));
        assert_eq!(document["custom"]["value"].as_str(), Some("kept"));
    }
}

/// 【主题配置测试】【错误不写入】非法配置结构不产生部分修改，缺失文件生成有效默认模板，无参数、无返回值
#[test]
fn invalid_config_is_preserved_and_missing_config_is_created() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "ui = 7\n").unwrap();
    assert!(save_at(&path, Mode::Dark).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "ui = 7\n");
    std::fs::remove_file(&path).unwrap();
    save_at(&path, Mode::Dark).unwrap();
    let config = super::super::loading::parse(&std::fs::read_to_string(&path).unwrap(), "test");
    assert_eq!(config.ui.theme, Mode::Dark);
    assert_eq!(config.theme.background, Palette::new(Mode::Dark).panel_fill);
}

/// 【主题配置测试】【旧模板重开】旧模板内置颜色在保存时恢复继承，随后重开使用浅色；真正自定义颜色仍保留，无参数、无返回值
#[test]
fn switching_an_old_template_removes_builtin_overrides_before_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "[theme]\nbackground = \"#0F1117E6\"\nforeground = \"#E5E7EB\"\non_accent = \"#1A1814\"\nfield = \"#272D2F\"\ntrack = \"#3B4647\"\ncaret = \"#F5E0DC\"\nhover = \"#123456\"\n").unwrap();
    save_at(&path, Mode::Light).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let reopened = super::super::loading::parse(&text, "test");
    assert_eq!(reopened.ui.theme, Mode::Light);
    let defaults = Theme::for_mode(Mode::Light);
    assert_eq!(reopened.theme.background, defaults.background);
    assert_eq!(reopened.theme.foreground, defaults.foreground);
    assert_eq!(reopened.theme.field, defaults.field);
    assert_eq!(reopened.theme.track, defaults.track);
    assert_eq!(reopened.theme.caret, defaults.caret);
    assert_eq!(reopened.theme.hover, crate::theme::Rgba(18, 52, 86, 255));
}

/// 【主题配置测试】【替代主题覆盖】切换时真正自定义的颜色和字体尺寸保留，其他颜色使用另一套原版令牌，无参数、无返回值
#[test]
fn alternate_theme_preserves_custom_colors_and_geometry() {
    let config = super::super::loading::parse(
        "[theme]\nforeground = \"#AB1234\"\nfont_size = 14.0\n",
        "test",
    );
    let alternate = alternate(&config);
    assert_eq!(alternate.foreground, config.theme.foreground);
    assert_eq!(alternate.font_size, 14.0);
    assert_eq!(alternate.background, Theme::for_mode(Mode::Dark).background);
}

/// 【主题配置测试】【启动残留】显式浅色必须覆盖旧模板内置深色角色，所有共享组件启动时直接得到浅色，无参数、无返回值
#[test]
fn explicit_light_replaces_builtin_dark_roles_before_the_first_frame() {
    let config = super::super::loading::parse(
        "[ui]\ntheme=\"light\"\n[theme]\nbackground=\"#0F1117E6\"\nforeground=\"#E5E7EB\"\nfield=\"#272D2F\"\ntrack=\"#3B4647\"\ncaret=\"#F5E0DC\"\n",
        "test",
    );
    let expected = Theme::for_mode(Mode::Light);
    assert_eq!(config.theme.background, expected.background);
    assert_eq!(config.theme.foreground, expected.foreground);
    assert_eq!(config.theme.field, expected.field);
    assert_eq!(config.theme.track, expected.track);
    assert_eq!(config.theme.caret, expected.caret);
    assert_eq!(config.toolbar.background.get(), expected.background);
    assert_eq!(config.settings_panel.background.get(), expected.background);
    assert_eq!(config.model_picker.background.get(), expected.background);
    assert_eq!(config.toasts.background.get(), expected.background);
}

/// 【主题配置测试】【matugen 派生】自定义主题颜色必须取代工具栏、菜单与窗口的原版蓝绿硬编码
#[test]
fn custom_theme_colors_drive_toolbar_menu_and_window_palettes() {
    let config = super::super::loading::parse(
        "[ui]\ntheme=\"dark\"\n[theme]\nbackground=\"#191a13F2\"\nforeground=\"#fdfdf7\"\nmuted=\"#acaba2\"\nhover=\"#e8fda0\"\naccent=\"#e8fda0\"\non_accent=\"#526217\"\nerror=\"#ff7351\"\nborder=\"#48484199\"\nfield=\"#1f2019\"\ntrack=\"#484841\"\n[toolbar]\nseparator=\"#484841\"\n",
        "palette-theme-test",
    );
    assert_ne!(config.theme_custom, 0);
    let accent = crate::theme::Rgba(0xe8, 0xfd, 0xa0, 255);
    let on_accent = crate::theme::Rgba(0x52, 0x62, 0x17, 255);
    let error = crate::theme::Rgba(0xff, 0x73, 0x51, 255);
    let toolbar = Palette::from_theme(&config.theme, &config.toolbar, Mode::Dark);
    assert_eq!(toolbar.primary_top, accent);
    assert_eq!(toolbar.primary_bottom, accent);
    assert_eq!(toolbar.hover_fill, accent);
    assert_eq!(toolbar.hover_icon, on_accent);
    assert_eq!(toolbar.primary_text, on_accent);
    assert_eq!(toolbar.active_fill, accent.with_alpha(58));
    assert_eq!(toolbar.separator, crate::theme::Rgba(0x48, 0x48, 0x41, 255));
    assert_eq!(toolbar.danger_hover_text, error);
    assert_eq!(
        toolbar.panel_fill,
        crate::theme::Rgba(0x19, 0x1a, 0x13, 0xF2)
    );
    let menu = crate::ui::menu_style::MenuStyle::from_theme(&config.theme, Mode::Dark);
    assert_eq!(menu.accent, accent);
    assert_eq!(menu.hover_fill, accent.with_alpha(28));
    assert_eq!(menu.danger_text, error);
    let window = crate::theme::window::Palette::from_theme(&config.theme, Mode::Dark);
    assert_eq!(window.accent, accent);
    assert_eq!(window.on_accent, on_accent);
    assert_eq!(window.error, error);
}

/// 【主题配置测试】【选中前景】验证局部覆盖保留内置前景色和半透明选中底色，无参数、无返回值
#[test]
fn partial_theme_overrides_keep_builtin_menu_foregrounds() {
    use crate::{theme::Rgba, ui::menu_style::MenuStyle};

    // 1. 只覆盖悬停色与边框色，未生成色板时开关状态不影响配色
    for mode in [Mode::Light, Mode::Dark] {
        for apply_matugen in [false, true] {
            let config = super::super::loading::parse(
                &format!(
                    "[ui]\ntheme = '{}'\napply_matugen = {apply_matugen}\n[theme]\nhover = '#4DBE9D'\nborder = '#3B4647'\n",
                    mode.name()
                ),
                "menu-foreground-test",
            );
            let saved = Saved::new(&config.ui, config.matugen);
            assert!(saved.matugen.is_empty());
            assert_ne!(config.theme_custom, 0);
            let theme = with_mode(&config, saved.mode);
            let menu = MenuStyle::from_theme(&theme, saved.mode);
            let builtin = MenuStyle::new(mode);

            // 2. 核对自定义颜色、选中底色及两种前景色
            assert_eq!(
                menu.hover_fill,
                Rgba(77, 190, 157, if mode == Mode::Light { 22 } else { 28 })
            );
            assert_eq!(menu.popup_border, Rgba(59, 70, 71, 255));
            assert_eq!(menu.selected_fill, builtin.selected_fill);
            assert_eq!(menu.selected_hover_fill, builtin.selected_hover_fill);
            assert_eq!(menu.accent, builtin.accent, "{mode:?} copy icon");
            assert_eq!(
                menu.selected_text, builtin.selected_text,
                "{mode:?} selected foreground"
            );
        }
    }
}

/// 【Matugen】【选中前景】验证生成的强调色在前景使用实色，选中底色继续半透明，无参数、无返回值
#[test]
fn matugen_menu_foregrounds_preserve_the_generated_hue() {
    use crate::{theme::Rgba, ui::menu_style::MenuStyle};

    // 1. 将生成的半透明强调色应用到浅色主题
    let config = super::super::loading::parse(
        "[ui]\ntheme = 'light'\napply_matugen = true\n[matugen.theme]\naccent = '#644F9CB3'\n",
        "matugen-menu-foreground-test",
    );
    let saved = Saved::new(&config.ui, config.matugen);
    let mut theme = with_mode(&config, saved.mode);
    saved.matugen.apply(&mut theme);
    let menu = MenuStyle::from_theme(&theme, saved.mode);

    // 2. 前景使用不透明颜色，原始配色与底色各自保留透明度
    assert_eq!(theme.accent, Rgba(100, 79, 156, 179));
    assert_eq!(menu.selected_fill, Rgba(100, 79, 156, 24));
    assert_eq!(menu.selected_hover_fill, Rgba(100, 79, 156, 42));
    assert_eq!(menu.accent, Rgba(100, 79, 156, 255));
    assert_eq!(menu.selected_text, menu.accent);
}

/// 【Matugen】【手动主题恢复】无参数，验证切换开关和手动主题均保留两套配色及界面尺寸
#[test]
fn matugen_toggle_preserves_the_manual_theme_and_generated_palette() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("config.toml");
    std::fs::write(&path, "[ui]\ntheme='light'\n[theme]\nbackground='#112233'\nfont_size=14.0\n[matugen.ui]\ntheme='dark'\n[matugen.theme]\nbackground='#663355'\n").unwrap();
    for (enabled, mode, background) in [
        (false, Mode::Light, "#112233"),
        (true, Mode::Dark, "#663355"),
        (false, Mode::Light, "#112233"),
    ] {
        super::super::preferences::write(&path, "ui", "apply_matugen", enabled.into()).unwrap();
        let config = super::super::preferences::load(&path).unwrap();
        let saved = read_saved(&path).unwrap();
        assert_eq!(saved, Saved::new(&config.ui, config.matugen));
        assert_eq!(saved.mode, mode);
        let mut theme = with_mode(&config, saved.mode);
        saved.matugen.apply(&mut theme);
        assert_eq!(
            theme.background,
            crate::theme::Rgba::parse_hex(background).unwrap()
        );
        assert_eq!(theme.font_size, 14.0);
    }
    super::super::preferences::write(&path, "ui", "apply_matugen", true.into()).unwrap();
    save_at(&path, Mode::System).unwrap();
    let config = super::super::preferences::load(&path).unwrap();
    assert_eq!(config.ui.theme, Mode::System);
    assert!(!config.ui.apply_matugen);
    assert!(!config.matugen.is_empty());
}
