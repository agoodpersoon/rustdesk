use super::{decode_display_name, virtual_display_manager, PrivacyDisplay};
use hbb_common::{bail, ResultType};
use std::{
    mem::size_of,
    ptr::{addr_of, addr_of_mut},
};
use windows::Win32::{
    Devices::Display::{
        DisplayConfigGetDeviceInfo, DisplayConfigSetDeviceInfo, GetDisplayConfigBufferSizes,
        QueryDisplayConfig, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_DEVICE_INFO_TYPE, DISPLAYCONFIG_MODE_INFO,
        DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
    },
    Foundation::WIN32_ERROR,
};

// Windows' undocumented per-source DPI packets use steps relative to the
// recommended scale. The reported minimum corresponds to 100%.
#[repr(C)]
#[derive(Default)]
struct ScaleRange {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    min: i32,
    current: i32,
    max: i32,
}

#[repr(C)]
struct SetScale {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    step: i32,
}

impl ScaleRange {
    fn step(&self, percent: u32) -> ResultType<i32> {
        let Some(index) = PrivacyDisplay::SCALES.iter().position(|&p| p == percent) else {
            bail!("Unknown Windows scale {percent}%");
        };
        let range = self.min..=self.max;
        if !range.contains(&0)
            || !range.contains(&self.current)
            || self.min <= -(PrivacyDisplay::SCALES.len() as i32)
            || !range.contains(&(self.min + index as i32))
        {
            bail!("Windows does not offer {percent}% for this display");
        }
        Ok(self.min + index as i32)
    }

    fn set(&self, step: i32) -> ResultType<()> {
        let request = SetScale {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(-4),
                size: size_of::<SetScale>() as _,
                ..self.header
            },
            step,
        };
        WIN32_ERROR(unsafe { DisplayConfigSetDeviceInfo(addr_of!(request).cast()) } as _).ok()?;
        Ok(())
    }
}

pub(super) struct SavedScale {
    name: String,
    original: ScaleRange,
    applied: i32,
}

impl SavedScale {
    pub(super) fn restore(self) -> ResultType<()> {
        let current = read_scale(&self.name)?;
        // Don't overwrite a later manual change or a replacement display.
        if current.header == self.original.header
            && current.min == self.original.min
            && current.current == self.applied
            && (current.min..=current.max).contains(&self.original.current)
        {
            current.set(self.original.current)?;
        }
        Ok(())
    }
}

pub(super) fn apply(
    name: &str,
    size: (usize, usize),
    percent: u32,
) -> ResultType<Option<SavedScale>> {
    let resolution = crate::platform::current_resolution(name)?;
    if (resolution.width as usize, resolution.height as usize) != size {
        bail!("Privacy resolution did not take effect");
    }
    let original = read_scale(name)?;
    let applied = original.step(percent)?;
    if original.current == applied {
        return Ok(None);
    }
    original.set(applied)?;
    Ok(Some(SavedScale {
        name: name.to_owned(),
        original,
        applied,
    }))
}

fn read_scale(name: &str) -> ResultType<ScaleRange> {
    let (mut path_count, mut mode_count) = (0, 0);
    unsafe {
        GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
            .ok()?;
    }
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
    unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            None,
        )
        .ok()?;
    }
    // Resolve the GDI name again after the mode switch. Never scale a physical
    // output or a source shared with another monitor.
    let [path] = &paths[..path_count as usize] else {
        bail!("Expected a single active privacy display");
    };
    let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
    source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
        r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
        size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as _,
        adapterId: path.sourceInfo.adapterId,
        id: path.sourceInfo.id,
    };
    WIN32_ERROR(unsafe { DisplayConfigGetDeviceInfo(addr_of_mut!(source).cast()) } as _).ok()?;
    if decode_display_name(&source.viewGdiDeviceName)? != name
        || !virtual_display_manager::amyuni_idd::is_my_display(name)
    {
        bail!("Privacy display changed during mode switch");
    }

    let mut range = ScaleRange {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(-3),
            size: size_of::<ScaleRange>() as _,
            ..source.header
        },
        ..Default::default()
    };
    WIN32_ERROR(unsafe { DisplayConfigGetDeviceInfo(addr_of_mut!(range).cast()) } as _).ok()?;
    Ok(range)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_scale_respects_the_recommended_scale_and_upper_limit() {
        let range = ScaleRange {
            min: -2,
            current: 0,
            max: 2,
            ..Default::default()
        };
        assert_eq!(range.step(100).unwrap(), -2);
        assert_eq!(range.step(175).unwrap(), 1);
        assert!(range.step(225).is_err());
    }
}
