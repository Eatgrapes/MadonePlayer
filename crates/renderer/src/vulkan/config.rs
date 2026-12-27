use ash::vk::{self, ImageUsageFlags as Usage};
use skia_safe::{ColorType, gpu::vk as sk};

use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Path {
    Direct,
    Copy,
}

impl Path {
    pub fn select(supported: Usage) -> Result<Self, Error> {
        if supported.contains(Usage::COLOR_ATTACHMENT | Usage::INPUT_ATTACHMENT) {
            Ok(Self::Direct)
        } else if supported.contains(Usage::TRANSFER_DST) {
            Ok(Self::Copy)
        } else {
            Err(Error::Unavailable(
                "surface supports neither Graphite rendering nor GPU copies",
            ))
        }
    }

    pub fn swapchain_usage(self, supported: Usage) -> Usage {
        match self {
            Self::Direct => supported & render_usage(),
            Self::Copy => Usage::TRANSFER_DST,
        }
    }
}

pub(super) fn render_usage() -> Usage {
    Usage::COLOR_ATTACHMENT
        | Usage::INPUT_ATTACHMENT
        | Usage::TRANSFER_SRC
        | Usage::TRANSFER_DST
        | Usage::SAMPLED
}

#[derive(Clone, Copy)]
pub(super) struct Format {
    pub surface: vk::SurfaceFormatKHR,
    pub skia: sk::Format,
    pub color: ColorType,
}

impl Format {
    pub fn select(formats: &[vk::SurfaceFormatKHR]) -> Result<Self, Error> {
        for (format, skia, color) in [
            (
                vk::Format::B8G8R8A8_UNORM,
                sk::Format::B8G8R8A8_UNORM,
                ColorType::BGRA8888,
            ),
            (
                vk::Format::R8G8B8A8_UNORM,
                sk::Format::R8G8B8A8_UNORM,
                ColorType::RGBA8888,
            ),
            (
                vk::Format::B8G8R8A8_SRGB,
                sk::Format::B8G8R8A8_SRGB,
                ColorType::SRGBA8888,
            ),
            (
                vk::Format::R8G8B8A8_SRGB,
                sk::Format::R8G8B8A8_SRGB,
                ColorType::SRGBA8888,
            ),
        ] {
            let surface = vk::SurfaceFormatKHR {
                format,
                color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR,
            };
            if formats.contains(&surface)
                || matches!(formats, [f] if f.format == vk::Format::UNDEFINED && f.color_space == surface.color_space)
            {
                return Ok(Self {
                    surface,
                    skia,
                    color,
                });
            }
        }
        Err(Error::Unavailable(
            "surface has no supported 8-bit sRGB presentation format",
        ))
    }
}

pub(super) fn extent(caps: &vk::SurfaceCapabilitiesKHR, size: (u32, u32)) -> Option<vk::Extent2D> {
    let extent = if caps.current_extent.width == u32::MAX {
        vk::Extent2D {
            width: size
                .0
                .clamp(caps.min_image_extent.width, caps.max_image_extent.width),
            height: size
                .1
                .clamp(caps.min_image_extent.height, caps.max_image_extent.height),
        }
    } else {
        caps.current_extent
    };
    (extent.width != 0 && extent.height != 0).then_some(extent)
}

pub(super) fn image_count(caps: &vk::SurfaceCapabilitiesKHR) -> u32 {
    let count = caps.min_image_count.saturating_add(1);
    if caps.max_image_count == 0 {
        count
    } else {
        count.min(caps.max_image_count)
    }
}

pub(super) fn composite_alpha(
    supported: vk::CompositeAlphaFlagsKHR,
) -> Result<vk::CompositeAlphaFlagsKHR, Error> {
    use vk::CompositeAlphaFlagsKHR as Alpha;
    [
        Alpha::OPAQUE,
        Alpha::INHERIT,
        Alpha::PRE_MULTIPLIED,
        Alpha::POST_MULTIPLIED,
    ]
    .into_iter()
    .find(|&mode| supported.contains(mode))
    .ok_or(Error::Unavailable(
        "surface has no supported composite alpha mode",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intel_surface_without_input_attachments_uses_only_transfer_dst() {
        let supported = Usage::COLOR_ATTACHMENT | Usage::TRANSFER_DST | Usage::TRANSFER_SRC;
        let path = Path::select(supported).unwrap();
        assert_eq!(path, Path::Copy);
        assert!(path.swapchain_usage(supported) == Usage::TRANSFER_DST);
        assert!(Path::select(Usage::COLOR_ATTACHMENT).is_err());
    }

    #[test]
    fn direct_rendering_never_requests_unsupported_usage() {
        let supported = Usage::COLOR_ATTACHMENT | Usage::INPUT_ATTACHMENT;
        let path = Path::select(supported).unwrap();
        assert_eq!(path, Path::Direct);
        assert!(path.swapchain_usage(supported) == supported);
    }

    #[test]
    fn variable_surface_respects_limits_and_fixed_zero_extent_suspends() {
        let mut caps = vk::SurfaceCapabilitiesKHR {
            current_extent: vk::Extent2D {
                width: u32::MAX,
                height: u32::MAX,
            },
            min_image_extent: vk::Extent2D {
                width: 16,
                height: 16,
            },
            max_image_extent: vk::Extent2D {
                width: 4096,
                height: 2048,
            },
            min_image_count: 2,
            max_image_count: 0,
            ..Default::default()
        };
        let actual = extent(&caps, (8, 3000)).unwrap();
        assert_eq!((actual.width, actual.height), (16, 2048));
        assert_eq!(image_count(&caps), 3);
        caps.max_image_count = 2;
        caps.current_extent = vk::Extent2D::default();
        assert_eq!(image_count(&caps), 2);
        assert!(extent(&caps, (800, 600)).is_none());
    }
}
