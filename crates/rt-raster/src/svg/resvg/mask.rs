// Copyright 2019 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::svg::resvg::render::Context;

pub(crate) fn apply(
    mask: &crate::svg::usvg::Mask,
    ctx: &Context,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::Pixmap,
) -> Option<()> {
    if mask.root().children().is_empty() {
        pixmap.fill(crate::skia::Color::TRANSPARENT);
        return Some(());
    }

    ctx.budget.spend_layer(pixmap.width(), pixmap.height())?;

    let mut mask_pixmap = crate::skia::Pixmap::new(pixmap.width(), pixmap.height()).unwrap();

    {
        // TODO: only when needed
        // Mask has to be clipped by mask.region
        let mut alpha_mask = crate::skia::Mask::new(pixmap.width(), pixmap.height()).unwrap();
        alpha_mask.fill_path(
            &crate::skia::PathBuilder::from_rect(mask.rect().to_rect()),
            crate::skia::FillRule::Winding,
            true,
            transform,
        );

        crate::svg::resvg::render::render_nodes(mask.root(), ctx, transform, &mut mask_pixmap.as_mut());

        mask_pixmap.apply_mask(&alpha_mask);
    }

    if let Some(mask) = mask.mask() {
        self::apply(mask, ctx, transform, pixmap)?;
    }

    let mask_type = match mask.kind() {
        crate::svg::usvg::MaskType::Luminance => crate::skia::MaskType::Luminance,
        crate::svg::usvg::MaskType::Alpha => crate::skia::MaskType::Alpha,
    };

    if mask.kind() == crate::svg::usvg::MaskType::Luminance
        && mask.color_interpolation() == crate::svg::usvg::ColorInterpolation::LinearRGB
    {
        into_linear_rgb(mask_pixmap.data_mut());
    }

    let mask = crate::skia::Mask::from_pixmap(mask_pixmap.as_ref(), mask_type);
    pixmap.apply_mask(&mask);
    Some(())
}

fn into_linear_rgb(data: &mut [u8]) {
    for [r, g, b, alpha] in data.as_chunks_mut::<4>().0 {
        let a = *alpha as f32 / 255.0;
        let convert = |c: u8| {
            let c = SRGB_TO_LINEAR_RGB_TABLE[(c as f32 / a + 0.5) as u8 as usize];
            (c as f32 * a + 0.5) as u8
        };
        *r = convert(*r);
        *g = convert(*g);
        *b = convert(*b);
    }
}

/// Precomputed sRGB to LinearRGB table.
///
/// ```text
/// if (C_srgb <= 0.04045)
///     C_lin = C_srgb / 12.92;
///  else
///     C_lin = pow((C_srgb + 0.055) / 1.055, 2.4);
/// ```
#[rustfmt::skip]
const SRGB_TO_LINEAR_RGB_TABLE: &[u8; 256] = &[
    0,   0,   0,   0,   0,   0,  0,    1,   1,   1,   1,   1,   1,   1,   1,   1,
    1,   1,   2,   2,   2,   2,  2,    2,   2,   2,   3,   3,   3,   3,   3,   3,
    4,   4,   4,   4,   4,   5,  5,    5,   5,   6,   6,   6,   6,   7,   7,   7,
    8,   8,   8,   8,   9,   9,  9,   10,  10,  10,  11,  11,  12,  12,  12,  13,
    13,  13,  14,  14,  15,  15,  16,  16,  17,  17,  17,  18,  18,  19,  19,  20,
    20,  21,  22,  22,  23,  23,  24,  24,  25,  25,  26,  27,  27,  28,  29,  29,
    30,  30,  31,  32,  32,  33,  34,  35,  35,  36,  37,  37,  38,  39,  40,  41,
    41,  42,  43,  44,  45,  45,  46,  47,  48,  49,  50,  51,  51,  52,  53,  54,
    55,  56,  57,  58,  59,  60,  61,  62,  63,  64,  65,  66,  67,  68,  69,  70,
    71,  72,  73,  74,  76,  77,  78,  79,  80,  81,  82,  84,  85,  86,  87,  88,
    90,  91,  92,  93,  95,  96,  97,  99, 100, 101, 103, 104, 105, 107, 108, 109,
    111, 112, 114, 115, 116, 118, 119, 121, 122, 124, 125, 127, 128, 130, 131, 133,
    134, 136, 138, 139, 141, 142, 144, 146, 147, 149, 151, 152, 154, 156, 157, 159,
    161, 163, 164, 166, 168, 170, 171, 173, 175, 177, 179, 181, 183, 184, 186, 188,
    190, 192, 194, 196, 198, 200, 202, 204, 206, 208, 210, 212, 214, 216, 218, 220,
    222, 224, 226, 229, 231, 233, 235, 237, 239, 242, 244, 246, 248, 250, 253, 255,
];
