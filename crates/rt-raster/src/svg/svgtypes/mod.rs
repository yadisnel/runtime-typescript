// Copyright 2018 the SVG Types Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

/*!
*svgtypes* is a collection of parsers for [SVG](https://www.w3.org/TR/SVG2/) types.

## Supported SVG types

- [`<color>`](https://www.w3.org/TR/css-color-4/)
- [`<number>`](https://www.w3.org/TR/SVG2/types.html#InterfaceSVGNumber)
- [`<length>`](https://www.w3.org/TR/SVG2/types.html#InterfaceSVGLength)
- [`<angle>`](https://www.w3.org/TR/SVG2/types.html#InterfaceSVGAngle)
- [`<viewBox>`](https://www.w3.org/TR/SVG2/coords.html#ViewBoxAttribute)
- [`<path>`](https://www.w3.org/TR/SVG2/paths.html#PathData)
- [`<transform>`](https://www.w3.org/TR/css-transforms-1/#svg-syntax)
- [`transform-origin`](https://www.w3.org/TR/css-transforms-1/#transform-origin-property)
- [`<list-of-numbers>`](https://www.w3.org/TR/SVG2/types.html#InterfaceSVGNumberList)
- [`<list-of-lengths>`](https://www.w3.org/TR/SVG2/types.html#InterfaceSVGLengthList)
- [`<list-of-points>`](https://www.w3.org/TR/SVG2/shapes.html#DataTypePoints)
- [`<filter-value-list>`](https://www.w3.org/TR/filter-effects-1/#typedef-filter-value-list)
- [`<paint>`](https://www.w3.org/TR/SVG2/painting.html#SpecifyingPaint)
- [`<preserveAspectRatio>`](https://www.w3.org/TR/SVG2/coords.html#PreserveAspectRatioAttribute)
- [`<IRI>`](https://www.w3.org/TR/SVG11/types.html#DataTypeIRI)
- [`<FuncIRI>`](https://www.w3.org/TR/SVG11/types.html#DataTypeFuncIRI)
- [`paint-order`](https://www.w3.org/TR/SVG2/painting.html#PaintOrder)
- [`font-feature-settings`](https://www.w3.org/TR/css-fonts-4/#font-feature-settings-prop)
- [`font-variant-numeric`](https://www.w3.org/TR/css-fonts-4/#font-variant-numeric-prop)
- [`font-family`](https://www.w3.org/TR/css-fonts-4/#font-family-prop)
- [`font`](https://www.w3.org/TR/css-fonts-4/#font-prop)

## Features

- Complete support of paths, so data like `M10-20A5.5.3-4 110-.1` will be parsed correctly.
- Implicit path commands will be automatically converted into explicit one.
- Pretty fast.

## Limitations

- Accepts only [normalized](https://www.w3.org/TR/REC-xml/#AVNormalize) values,
  e.g. an input text should not contain `&#x20;` or `&data;`.
- Keywords and units must be lowercase, except in colors.
- The `<color>` followed by the `<icccolor>` is not supported. As the `<icccolor>` itself.
- [System colors](https://www.w3.org/TR/css3-color/#css2-system), like `fill="AppWorkspace"`,
  are not supported. They were deprecated anyway.

## Safety

- The library should not panic. Any panic considered as a critical bug and should be reported.
- The library forbids unsafe code.

## Alternatives

None.
*/

mod angle;
mod aspect_ratio;
mod color;
mod colors;
mod directional_position;
mod error;
mod filter_functions;
mod font;
mod funciri;
mod length;
mod number;
mod paint;
mod paint_order;
mod path;
mod points;
mod stream;
mod transform;
mod transform_origin;
mod url;
mod viewbox;

use crate::svg::svgtypes::stream::Stream;

pub use crate::svg::svgtypes::angle::*;
pub use crate::svg::svgtypes::aspect_ratio::*;
pub use crate::svg::svgtypes::color::*;
pub use crate::svg::svgtypes::directional_position::*;
pub use crate::svg::svgtypes::error::*;
pub use crate::svg::svgtypes::filter_functions::*;
pub use crate::svg::svgtypes::font::*;
pub use crate::svg::svgtypes::funciri::*;
pub use crate::svg::svgtypes::length::*;
pub use crate::svg::svgtypes::number::*;
pub use crate::svg::svgtypes::paint::*;
pub use crate::svg::svgtypes::paint_order::*;
pub use crate::svg::svgtypes::path::*;
pub use crate::svg::svgtypes::points::*;
pub use crate::svg::svgtypes::transform::*;
pub use crate::svg::svgtypes::transform_origin::*;
pub use crate::svg::svgtypes::url::*;
pub use crate::svg::svgtypes::viewbox::*;
