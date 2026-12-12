use crate::backend::output_selection;
use std::ffi::{CStr, c_char, c_void};

#[derive(Clone, Debug)]
pub struct Mode {
    pub current: bool,
    pub dimensions: (i32, i32),
}

#[derive(Clone, Debug)]
pub struct Info {
    pub id: u32,
    pub name: Option<String>,
    pub description: Option<String>,
    pub location: (i32, i32),
    pub logical_position: Option<(i32, i32)>,
    pub logical_size: Option<(i32, i32)>,
    pub safe_top: f32,
    pub modes: Vec<Mode>,
}

#[derive(Clone, Debug)]
pub struct Output {
    pub info: Info,
    scale: f32,
}

impl Output {
    pub fn new(id: u32, name: String, position: (i32, i32), size: (i32, i32), scale: f32) -> Self {
        let pixels = |v| (v as f32 * scale).round() as i32;
        Self {
            info: Info {
                id,
                name: Some(name.clone()),
                description: Some(name),
                location: position,
                logical_position: Some(position),
                logical_size: Some(size),
                safe_top: 0.0,
                modes: vec![Mode {
                    current: true,
                    dimensions: (pixels(size.0), pixels(size.1)),
                }],
            },
            scale,
        }
    }

    pub fn logical_size(&self) -> Option<(i32, i32)> {
        self.info.logical_size
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }
}

unsafe extern "C" {
    fn ms_macos_displays(
        context: *mut c_void,
        append: unsafe extern "C" fn(*mut c_void, u32, *const c_char, i32, i32, i32, i32, f32, f32),
    );
    fn ms_macos_pointer_location(x: *mut i32, y: *mut i32) -> bool;
}

unsafe extern "C" fn append(
    context: *mut c_void,
    id: u32,
    name: *const c_char,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    scale: f32,
    safe_top: f32,
) {
    let outputs = unsafe { &mut *context.cast::<Vec<Output>>() };
    let name = if name.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(name) }
            .to_string_lossy()
            .into_owned()
    };
    let mut output = Output::new(id, name, (x, y), (width, height), scale);
    output.info.safe_top = safe_top;
    outputs.push(output);
}

fn distinguish_names(outputs: &mut [Output]) {
    for i in 0..outputs.len() {
        let info = &outputs[i].info;
        let name = info.description.as_deref().unwrap_or_default();
        if name.is_empty()
            || outputs
                .iter()
                .any(|other| info.id != other.info.id && info.description == other.info.description)
        {
            outputs[i].info.name = Some(format!(
                "{}-{}",
                if name.is_empty() { "Display" } else { name },
                info.id
            ));
        }
    }
}

pub(crate) fn outputs() -> crate::AppResult<Vec<Output>> {
    let mut outputs = Vec::new();
    unsafe { ms_macos_displays((&raw mut outputs).cast(), append) };
    if outputs.is_empty() {
        return Err("macOS reported no active displays".into());
    }
    distinguish_names(&mut outputs);
    Ok(outputs)
}

pub(crate) fn active(outputs: &[Output]) -> Option<usize> {
    let (mut x, mut y) = (0, 0);
    if unsafe { ms_macos_pointer_location(&mut x, &mut y) } {
        output_selection::containing_point(outputs, (x, y))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_density_displays_preserve_locations_and_names() {
        let mut outputs = [
            Output::new(9, "Desk".into(), (0, 0), (1440, 900), 2.0),
            Output::new(7, "Desk".into(), (-1920, -100), (1920, 1080), 1.0),
        ];
        distinguish_names(&mut outputs);
        assert_eq!(outputs[0].info.modes[0].dimensions, (2880, 1800));
        assert_eq!(outputs[1].info.modes[0].dimensions, (1920, 1080));
        assert_ne!(outputs[0].info.name, outputs[1].info.name);
        assert_eq!(
            output_selection::containing_point(&outputs, (-1, 899)),
            Some(1)
        );
        assert_eq!(
            output_selection::containing_point(&outputs, (0, 899)),
            Some(0)
        );
    }
}
