// Copyright 2018 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use rt_raster::path::Rect;
use rt_raster::svg::usvg::Color;

#[test]
fn gradient_stop_offset_overflowing_f32() {
    // `4e38` overflows f32 to infinity; parsing must not panic.
    let svg = "<svg xmlns='http://www.w3.org/2000/svg'>\
        <defs><linearGradient id='g'><stop offset='4e38'/></linearGradient></defs>\
        <rect width='1' height='1' fill='url(#g)'/>\
    </svg>";
    assert!(
        rt_raster::svg::usvg::Tree::from_str(svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).is_ok()
    );
}

#[test]
fn clippath_with_invalid_child() {
    let svg = "
    <svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1 1'>
        <clipPath id='clip1'>
            <rect/>
        </clipPath>
        <rect clip-path='url(#clip1)' width='10' height='10'/>
    </svg>
    ";

    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    // clipPath is invalid and should be removed together with rect.
    assert!(!tree.root().has_children());
}

#[test]
fn stylesheet_injection() {
    let svg = "<svg id='svg1' viewBox='0 0 200 200' xmlns='http://www.w3.org/2000/svg'>
    <style>
        #rect4 {
            fill: green
        }
    </style>
    <rect id='rect1' x='20' y='20' width='60' height='60'/>
    <rect id='rect2' x='120' y='20' width='60' height='60' fill='green'/>
    <rect id='rect3' x='20' y='120' width='60' height='60' style='fill: green'/>
    <rect id='rect4' x='120' y='120' width='60' height='60'/>
    <rect id='rect5' x='70' y='70' width='60' height='60' style='fill: green !important'/>
</svg>
";

    let stylesheet = "rect { fill: red }".to_string();

    let options = rt_raster::svg::usvg::Options {
        style_sheet: Some(stylesheet),
        ..rt_raster::svg::usvg::Options::default()
    };

    let tree = rt_raster::svg::usvg::Tree::from_str(&svg, &options, &rt_raster::svg::usvg::Resolvers::default()).unwrap();

    let rt_raster::svg::usvg::Node::Path(first) = &tree.root().children()[0] else {
        unreachable!()
    };

    // Only the rects with no CSS attributes should be overridden.
    assert_eq!(
        first.fill().unwrap().paint(),
        &rt_raster::svg::usvg::Paint::Color(Color::new_rgb(255, 0, 0))
    );

    let rt_raster::svg::usvg::Node::Path(second) = &tree.root().children()[1] else {
        unreachable!()
    };
    assert_eq!(
        second.fill().unwrap().paint(),
        &rt_raster::svg::usvg::Paint::Color(Color::new_rgb(255, 0, 0))
    );

    let rt_raster::svg::usvg::Node::Path(third) = &tree.root().children()[2] else {
        unreachable!()
    };
    assert_eq!(
        third.fill().unwrap().paint(),
        &rt_raster::svg::usvg::Paint::Color(Color::new_rgb(0, 128, 0))
    );

    let rt_raster::svg::usvg::Node::Path(fourth) = &tree.root().children()[3] else {
        unreachable!()
    };
    assert_eq!(
        fourth.fill().unwrap().paint(),
        &rt_raster::svg::usvg::Paint::Color(Color::new_rgb(0, 128, 0))
    );

    let rt_raster::svg::usvg::Node::Path(fifth) = &tree.root().children()[4] else {
        unreachable!()
    };
    assert_eq!(
        fifth.fill().unwrap().paint(),
        &rt_raster::svg::usvg::Paint::Color(Color::new_rgb(0, 128, 0))
    );
}

#[test]
fn stylesheet_injection_with_important() {
    let svg = "<svg id='svg1' viewBox='0 0 200 200' xmlns='http://www.w3.org/2000/svg'>
    <style>
        #rect4 {
            fill: green
        }
    </style>
    <rect id='rect1' x='20' y='20' width='60' height='60'/>
    <rect id='rect2' x='120' y='20' width='60' height='60' fill='green'/>
    <rect id='rect3' x='20' y='120' width='60' height='60' style='fill: green'/>
    <rect id='rect4' x='120' y='120' width='60' height='60'/>
    <rect id='rect5' x='70' y='70' width='60' height='60' style='fill: green !important'/>
</svg>
";

    let stylesheet = "rect { fill: red !important }".to_string();

    let options = rt_raster::svg::usvg::Options {
        style_sheet: Some(stylesheet),
        ..rt_raster::svg::usvg::Options::default()
    };

    let tree = rt_raster::svg::usvg::Tree::from_str(&svg, &options, &rt_raster::svg::usvg::Resolvers::default()).unwrap();

    let rt_raster::svg::usvg::Node::Path(first) = &tree.root().children()[0] else {
        unreachable!()
    };

    // All rects should be overridden, since we use `important`.
    assert_eq!(
        first.fill().unwrap().paint(),
        &rt_raster::svg::usvg::Paint::Color(Color::new_rgb(255, 0, 0))
    );

    let rt_raster::svg::usvg::Node::Path(second) = &tree.root().children()[1] else {
        unreachable!()
    };
    assert_eq!(
        second.fill().unwrap().paint(),
        &rt_raster::svg::usvg::Paint::Color(Color::new_rgb(255, 0, 0))
    );

    let rt_raster::svg::usvg::Node::Path(third) = &tree.root().children()[2] else {
        unreachable!()
    };
    assert_eq!(
        third.fill().unwrap().paint(),
        &rt_raster::svg::usvg::Paint::Color(Color::new_rgb(255, 0, 0))
    );

    let rt_raster::svg::usvg::Node::Path(third) = &tree.root().children()[3] else {
        unreachable!()
    };
    assert_eq!(
        third.fill().unwrap().paint(),
        &rt_raster::svg::usvg::Paint::Color(Color::new_rgb(255, 0, 0))
    );

    let rt_raster::svg::usvg::Node::Path(third) = &tree.root().children()[4] else {
        unreachable!()
    };
    assert_eq!(
        third.fill().unwrap().paint(),
        &rt_raster::svg::usvg::Paint::Color(Color::new_rgb(255, 0, 0))
    );
}

#[test]
fn simplify_paths() {
    let svg = "
    <svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1 1'>
        <path d='M 10 20 L 10 30 Z Z Z'/>
    </svg>
    ";

    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    let path = &tree.root().children()[0];
    match path {
        rt_raster::svg::usvg::Node::Path(path) => {
            // Make sure we have MLZ and not MLZZZ
            assert_eq!(path.data().verbs().len(), 3);
        }
        _ => unreachable!(),
    };
}

#[test]
fn size_detection_1() {
    let svg = "<svg viewBox='0 0 10 20' xmlns='http://www.w3.org/2000/svg'/>";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(tree.size(), rt_raster::svg::usvg::Size::from_wh(10.0, 20.0).unwrap());
}

#[test]
fn size_detection_2() {
    let svg =
        "<svg width='30' height='40' viewBox='0 0 10 20' xmlns='http://www.w3.org/2000/svg'/>";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(tree.size(), rt_raster::svg::usvg::Size::from_wh(30.0, 40.0).unwrap());
}

#[test]
fn size_detection_3() {
    let svg =
        "<svg width='50%' height='100%' viewBox='0 0 10 20' xmlns='http://www.w3.org/2000/svg'/>";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(tree.size(), rt_raster::svg::usvg::Size::from_wh(5.0, 20.0).unwrap());
}

#[test]
fn size_detection_4() {
    let svg = "
    <svg xmlns='http://www.w3.org/2000/svg'>
        <circle cx='18' cy='18' r='18'/>
    </svg>
    ";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(tree.size(), rt_raster::svg::usvg::Size::from_wh(36.0, 36.0).unwrap());
    assert_eq!(tree.size(), rt_raster::svg::usvg::Size::from_wh(36.0, 36.0).unwrap());
}

#[test]
fn size_detection_5() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg'/>";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(tree.size(), rt_raster::svg::usvg::Size::from_wh(100.0, 100.0).unwrap());
}

#[test]
fn size_detection_6() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10' width='30'/>";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(tree.size(), rt_raster::svg::usvg::Size::from_wh(30.0, 30.0).unwrap());
}

#[test]
fn size_detection_7() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 20' width='30'/>";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(tree.size(), rt_raster::svg::usvg::Size::from_wh(30.0, 60.0).unwrap());
}

#[test]
fn size_detection_8() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10' height='30'/>";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(tree.size(), rt_raster::svg::usvg::Size::from_wh(30.0, 30.0).unwrap());
}

#[test]
fn size_detection_9() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 20' height='30'/>";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(tree.size(), rt_raster::svg::usvg::Size::from_wh(15.0, 30.0).unwrap());
}

#[test]
fn invalid_size_1() {
    let svg = "<svg width='0' height='0' viewBox='0 0 10 20' xmlns='http://www.w3.org/2000/svg'/>";
    let result = rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default());
    assert!(result.is_err());
}

#[test]
fn tree_is_send_and_sync() {
    fn ensure_send_and_sync<T: Send + Sync>() {}
    ensure_send_and_sync::<rt_raster::svg::usvg::Tree>();
}

#[test]
fn path_transform() {
    let svg = "
    <svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'>
        <path transform='translate(10)' d='M 0 0 L 10 10'/>
    </svg>
    ";

    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(tree.root().children().len(), 1);

    let group_node = &tree.root().children()[0];
    assert!(matches!(group_node, rt_raster::svg::usvg::Node::Group(_)));
    assert_eq!(
        group_node.abs_transform(),
        rt_raster::svg::usvg::Transform::from_translate(10.0, 0.0)
    );

    let group = match group_node {
        rt_raster::svg::usvg::Node::Group(g) => g,
        _ => unreachable!(),
    };

    let path = &group.children()[0];
    assert!(matches!(path, rt_raster::svg::usvg::Node::Path(_)));
    assert_eq!(
        path.abs_transform(),
        rt_raster::svg::usvg::Transform::from_translate(10.0, 0.0)
    );
}

#[test]
fn path_transform_nested() {
    let svg = "
    <svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'>
        <g transform='translate(20)'>
            <path transform='translate(10)' d='M 0 0 L 10 10'/>
        </g>
    </svg>
    ";

    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(tree.root().children().len(), 1);

    let group_node1 = &tree.root().children()[0];
    assert!(matches!(group_node1, rt_raster::svg::usvg::Node::Group(_)));
    assert_eq!(
        group_node1.abs_transform(),
        rt_raster::svg::usvg::Transform::from_translate(20.0, 0.0)
    );

    let group1 = match group_node1 {
        rt_raster::svg::usvg::Node::Group(g) => g,
        _ => unreachable!(),
    };

    let group_node2 = &group1.children()[0];
    assert!(matches!(group_node2, rt_raster::svg::usvg::Node::Group(_)));
    assert_eq!(
        group_node2.abs_transform(),
        rt_raster::svg::usvg::Transform::from_translate(30.0, 0.0)
    );

    let group2 = match group_node2 {
        rt_raster::svg::usvg::Node::Group(g) => g,
        _ => unreachable!(),
    };

    let path = &group2.children()[0];
    assert!(matches!(path, rt_raster::svg::usvg::Node::Path(_)));
    assert_eq!(
        path.abs_transform(),
        rt_raster::svg::usvg::Transform::from_translate(30.0, 0.0)
    );
}

#[test]
fn path_transform_in_symbol_no_clip() {
    let svg = "
    <svg viewBox='0 0 100 100' xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink'>
        <defs>
            <symbol id='symbol1' overflow='visible'>
                <rect id='rect1' x='0' y='0' width='10' height='10'/>
            </symbol>
        </defs>
        <use id='use1' xlink:href='#symbol1' x='20'/>
    </svg>
    ";

    // Will be parsed as:
    // <svg width="100" height="100" viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">
    //     <g id="use1">
    //         <g transform="matrix(1 0 0 1 20 0)">
    //             <path fill="#000000" stroke="none" d="M 0 0 L 10 0 L 10 10 L 0 10 Z"/>
    //         </g>
    //     </g>
    // </svg>

    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();

    let group_node1 = &tree.root().children()[0];
    assert!(matches!(group_node1, rt_raster::svg::usvg::Node::Group(_)));
    assert_eq!(group_node1.id(), "use1");
    assert_eq!(group_node1.abs_transform(), rt_raster::svg::usvg::Transform::default());

    let group1 = match group_node1 {
        rt_raster::svg::usvg::Node::Group(g) => g,
        _ => unreachable!(),
    };

    let group_node2 = &group1.children()[0];
    assert!(matches!(group_node2, rt_raster::svg::usvg::Node::Group(_)));
    assert_eq!(
        group_node2.abs_transform(),
        rt_raster::svg::usvg::Transform::from_translate(20.0, 0.0)
    );

    let group2 = match group_node2 {
        rt_raster::svg::usvg::Node::Group(g) => g,
        _ => unreachable!(),
    };

    let path = &group2.children()[0];
    assert!(matches!(path, rt_raster::svg::usvg::Node::Path(_)));
    assert_eq!(
        path.abs_transform(),
        rt_raster::svg::usvg::Transform::from_translate(20.0, 0.0)
    );
}

#[test]
fn path_transform_in_symbol_with_clip() {
    let svg = "
    <svg viewBox='0 0 100 100' xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink'>
        <defs>
            <symbol id='symbol1' overflow='hidden'>
                <rect id='rect1' x='0' y='0' width='10' height='10'/>
            </symbol>
        </defs>
        <use id='use1' xlink:href='#symbol1' x='20'/>
    </svg>
    ";

    // Will be parsed as:
    // <svg width="100" height="100" viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">
    //     <defs>
    //         <clipPath id="clipPath1">
    //             <path fill="#000000" stroke="none" d="M 20 0 L 120 0 L 120 100 L 20 100 Z"/>
    //         </clipPath>
    //     </defs>
    //     <g id="use1" clip-path="url(#clipPath1)">
    //         <g>
    //             <g transform="matrix(1 0 0 1 20 0)">
    //                 <path fill="#000000" stroke="none" d="M 0 0 L 10 0 L 10 10 L 0 10 Z"/>
    //             </g>
    //         </g>
    //     </g>
    // </svg>

    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();

    let group_node1 = &tree.root().children()[0];
    assert!(matches!(group_node1, rt_raster::svg::usvg::Node::Group(_)));
    assert_eq!(group_node1.id(), "use1");
    assert_eq!(group_node1.abs_transform(), rt_raster::svg::usvg::Transform::default());

    let group1 = match group_node1 {
        rt_raster::svg::usvg::Node::Group(g) => g,
        _ => unreachable!(),
    };

    let group_node2 = &group1.children()[0];
    assert!(matches!(group_node2, rt_raster::svg::usvg::Node::Group(_)));
    assert_eq!(group_node2.abs_transform(), rt_raster::svg::usvg::Transform::default());

    let group2 = match group_node2 {
        rt_raster::svg::usvg::Node::Group(g) => g,
        _ => unreachable!(),
    };

    let group_node3 = &group2.children()[0];
    assert!(matches!(group_node3, rt_raster::svg::usvg::Node::Group(_)));
    assert_eq!(
        group_node3.abs_transform(),
        rt_raster::svg::usvg::Transform::from_translate(20.0, 0.0)
    );

    let group3 = match group_node3 {
        rt_raster::svg::usvg::Node::Group(g) => g,
        _ => unreachable!(),
    };

    let path = &group3.children()[0];
    assert!(matches!(path, rt_raster::svg::usvg::Node::Path(_)));
    assert_eq!(
        path.abs_transform(),
        rt_raster::svg::usvg::Transform::from_translate(20.0, 0.0)
    );
}

#[test]
fn path_transform_in_svg() {
    let svg = "
    <svg viewBox='0 0 100 100' xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink'>
        <g id='g1' transform='translate(100 150)'>
            <svg id='svg1' width='100' height='50'>
                <rect id='rect1' width='10' height='10'/>
            </svg>
        </g>
    </svg>
    ";

    // Will be parsed as:
    // <svg width="100" height="100" viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">
    //     <defs>
    //         <clipPath id="clipPath1">
    //             <path fill="#000000" stroke="none" d="M 0 0 L 100 0 L 100 50 L 0 50 Z"/>
    //         </clipPath>
    //     </defs>
    //     <g id="g1" transform="matrix(1 0 0 1 100 150)">
    //         <g id="svg1" clip-path="url(#clipPath1)">
    //             <path id="rect1" fill="#000000" stroke="none" d="M 0 0 L 10 0 L 10 10 L 0 10 Z"/>
    //         </g>
    //     </g>
    // </svg>

    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();

    let group_node1 = &tree.root().children()[0];
    assert!(matches!(group_node1, rt_raster::svg::usvg::Node::Group(_)));
    assert_eq!(group_node1.id(), "g1");
    assert_eq!(
        group_node1.abs_transform(),
        rt_raster::svg::usvg::Transform::from_translate(100.0, 150.0)
    );

    let group1 = match group_node1 {
        rt_raster::svg::usvg::Node::Group(g) => g,
        _ => unreachable!(),
    };

    let group_node2 = &group1.children()[0];
    assert!(matches!(group_node2, rt_raster::svg::usvg::Node::Group(_)));
    assert_eq!(group_node2.id(), "svg1");
    assert_eq!(
        group_node2.abs_transform(),
        rt_raster::svg::usvg::Transform::from_translate(100.0, 150.0)
    );

    let group2 = match group_node2 {
        rt_raster::svg::usvg::Node::Group(g) => g,
        _ => unreachable!(),
    };

    let path = &group2.children()[0];
    assert!(matches!(path, rt_raster::svg::usvg::Node::Path(_)));
    assert_eq!(
        path.abs_transform(),
        rt_raster::svg::usvg::Transform::from_translate(100.0, 150.0)
    );
}

#[test]
fn svg_without_xmlns() {
    let svg = "
    <svg viewBox='0 0 100 100'>
        <rect x='0' y='0' width='10' height='10'/>
    </svg>
    ";

    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(tree.size(), rt_raster::svg::usvg::Size::from_wh(100.0, 100.0).unwrap());
}

#[test]
fn image_bbox_with_parent_transform() {
    let svg = "
    <svg viewBox='0 0 200 200' 
         xmlns='http://www.w3.org/2000/svg'
         xmlns:xlink='http://www.w3.org/1999/xlink'>
        <g transform='translate(25 25)'>
            <image id='image1' x='10' y='10' width='50' height='50' xlink:href='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAGQAAABkCAYAAABw4pVUAAABb0lEQVR4Xu3VUQ0AIAzEUOZfA87wAgkq+vGmoGlz2exz73IZAyNIpsUHEaTVQ5BYD0EEqRmI8fghgsQMxHAsRJCYgRiOhQgSMxDDsRBBYgZiOBYiSMxADMdCBIkZiOFYiCAxAzEcCxEkZiCGYyGCxAzEcCxEkJiBGI6FCBIzEMOxEEFiBmI4FiJIzEAMx0IEiRmI4ViIIDEDMRwLESRmIIZjIYLEDMRwLESQmIEYjoUIEjMQw7EQQWIGYjgWIkjMQAzHQgSJGYjhWIggMQMxHAsRJGYghmMhgsQMxHAsRJCYgRiOhQgSMxDDsRBBYgZiOBYiSMxADMdCBIkZiOFYiCAxAzEcCxEkZiCGYyGCxAzEcCxEkJiBGI6FCBIzEMOxEEFiBmI4FiJIzEAMx0IEiRmI4ViIIDEDMRwLESRmIIZjIYLEDMRwLESQmIEYjoUIEjMQw7EQQWIGYjgWIkjMQAzHQgSJGYjhWIggMQMxnAdKSlrwlejIDgAAAABJRU5ErkJggg=='/>
        </g>
    </svg>
    ";

    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();

    let rt_raster::svg::usvg::Node::Group(group_node1) = &tree.root().children()[0] else {
        unreachable!()
    };
    let rt_raster::svg::usvg::Node::Group(group_node2) = &group_node1.children()[0] else {
        unreachable!()
    };
    let rt_raster::svg::usvg::Node::Image(image_node) = &group_node2.children()[0] else {
        unreachable!()
    };

    assert_eq!(
        image_node.abs_bounding_box(),
        Rect::from_xywh(35.0, 35.0, 50.0, 50.0).unwrap()
    );
}

#[test]
fn no_text_nodes() {
    let svg = "
    <svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'>
        <g transform='translate(20)'>
            <path transform='translate(10)' d='M 0 0 L 10 10'/>
        </g>
    </svg>
    ";

    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert!(!tree.has_text_nodes());
}

#[test]
fn use_node_abs_transform() {
    let svg = "
    <svg viewBox='0 0 200 200'
         xmlns='http://www.w3.org/2000/svg'
         xmlns:xlink='http://www.w3.org/1999/xlink'>
        <defs>
            <rect id='rect1' x='0' y='0' width='100' height='100'/>
        </defs>
        <use xlink:href='#rect1' transform='matrix(0.5, 0, 0, 0.5, 20, 30)' />
    </svg>
    ";

    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();

    let rt_raster::svg::usvg::Node::Group(group_node) = &tree.root().children()[0] else {
        unreachable!()
    };
    assert_eq!(group_node.abs_transform().get_scale(), (0.5, 0.5));

    let rt_raster::svg::usvg::Node::Path(path_node) = &group_node.children()[0] else {
        unreachable!()
    };
    assert_eq!(path_node.abs_transform().get_scale(), (0.5, 0.5));
    assert_eq!(
        path_node.abs_bounding_box(),
        Rect::from_xywh(20.0, 30.0, 50.0, 50.0)
    );
}

#[test]
fn nested_svg_abs_bounding_box() {
    let svg = "
    <svg xmlns='http://www.w3.org/2000/svg' width='100' height='100'>
        <svg transform='translate(10, 20)' width='50' height='50'>
            <path id='path' d='M 0 0 L 10 10'/>
        </svg>
    </svg>
    ";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert_eq!(
        tree.node_by_id("path").unwrap().abs_bounding_box(),
        Some(Rect::from_xywh(10.0, 20.0, 10.0, 10.0).unwrap())
    );
}

#[test]
fn resolve_fr_from_referenced_radial_gradient() {
    let svg = "
    <svg viewBox='0 0 100 100' xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink'>
        <defs>
            <radialGradient id='base' gradientUnits='userSpaceOnUse' cx='50' cy='50' r='50' fx='50' fy='50' fr='25'>
                <stop offset='0%' stop-color='red'/>
                <stop offset='100%' stop-color='blue'/>
            </radialGradient>
            <radialGradient id='ref' href='#base' xlink:href='#base'/>
        </defs>
        <rect width='100' height='100' fill='url(#ref)'/>
    </svg>
    ";

    let tree =
        rt_raster::svg::usvg::Tree::from_str(svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();

    let rt_raster::svg::usvg::Node::Path(path) = &tree.root().children()[0] else {
        unreachable!()
    };
    let rt_raster::svg::usvg::Paint::RadialGradient(rg) = path.fill().unwrap().paint() else {
        unreachable!()
    };

    assert_eq!(rg.fr().get(), 25.0);
}

fn parse_with_max_depth(svg: &str, max_depth: u32) -> Result<rt_raster::svg::usvg::Tree, rt_raster::svg::usvg::Error> {
    let opt = rt_raster::svg::usvg::Options {
        max_depth,
        ..rt_raster::svg::usvg::Options::default()
    };
    rt_raster::svg::usvg::Tree::from_str(svg, &opt, &rt_raster::svg::usvg::Resolvers::default())
}

#[test]
fn max_depth_limits_nesting() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg'>\
        <g><g><rect width='1' height='1'/></g></g>\
    </svg>";

    assert!(parse_with_max_depth(svg, 3).is_ok());
    assert!(matches!(
        parse_with_max_depth(svg, 2),
        Err(rt_raster::svg::usvg::Error::ParsingFailed(
            rt_raster::svg::roxmltree::Error::NodesLimitReached
        ))
    ));
}

#[test]
fn max_depth_counts_use_instances() {
    let without_use = "<svg xmlns='http://www.w3.org/2000/svg'>\
        <defs><rect id='r' width='1' height='1'/></defs>\
    </svg>";
    let with_use = "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink'>\
        <defs><rect id='r' width='1' height='1'/></defs>\
        <g><use xlink:href='#r'/></g>\
    </svg>";

    assert!(parse_with_max_depth(without_use, 2).is_ok());
    assert!(parse_with_max_depth(with_use, 3).is_ok());
    assert!(matches!(
        parse_with_max_depth(with_use, 2),
        Err(rt_raster::svg::usvg::Error::ParsingFailed(
            rt_raster::svg::roxmltree::Error::NodesLimitReached
        ))
    ));
}

#[test]
fn max_depth_applies_to_text() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg'>\
        <text><tspan><tspan>Text</tspan></tspan></text>\
    </svg>";

    assert!(parse_with_max_depth(svg, 3).is_ok());
    assert!(parse_with_max_depth(svg, 2).is_err());
}

#[test]
fn max_depth_applies_to_nested_svg_images() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg'>\
        <image width='1' height='1' href=\"data:image/svg+xml,\
            %3Csvg xmlns='http://www.w3.org/2000/svg' width='1' height='1'%3E\
            %3Cg%3E%3Crect width='1' height='1'/%3E%3C/g%3E%3C/svg%3E\"/>\
    </svg>";

    assert!(parse_with_max_depth(svg, 2).unwrap().root().has_children());
    assert!(!parse_with_max_depth(svg, 1).unwrap().root().has_children());
}

#[test]
fn long_clip_path_chain() {
    let mut svg = String::from("<svg xmlns='http://www.w3.org/2000/svg'><defs>");
    for i in 0..100_000 {
        svg.push_str(&format!(
            "<clipPath id='c{i}' clip-path='url(#c{})'><rect/></clipPath>",
            i + 1
        ));
    }
    svg.push_str("<clipPath id='c100000' clip-path='url(#c0)'><rect/></clipPath></defs></svg>");

    assert!(
        rt_raster::svg::usvg::Tree::from_str(&svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).is_ok()
    );
}

#[test]
fn image_too_thin_to_fit_is_skipped() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink'>\
        <image x='1000' y='1000' width='1' height='1' xlink:href='data:image/png;base64,\
        iVBORw0KGgoAAAANSUhEUgABhqAAAAABAQAAAAB1BSt4AAAAI0lEQVR42u3BMQEAAADCoPVPbQwfoAAAAAAAAAAAAAAAAA4GMNUAAcmPjhAAAAAASUVORK5CYII='/>\
    </svg>";

    let tree =
        rt_raster::svg::usvg::Tree::from_str(svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    assert!(!tree.root().has_children());
}

#[test]
fn hidden_shapes_do_not_extend_clip_path_bounds() {
    let svg = "
        <svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 40 20'>
            <defs>
                <clipPath id='clip'>
                    <rect width='40' height='20' visibility='hidden'/>
                    <rect x='10' width='12' height='10'/>
                </clipPath>
            </defs>
            <rect width='40' height='20' clip-path='url(#clip)'/>
        </svg>";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    let bounds = tree.clip_paths()[0].root().bounding_box().unwrap();
    assert_eq!(bounds, Rect::from_xywh(10.0, 0.0, 12.0, 10.0).unwrap());
}

fn relative_root_rect_size(svg: &str) -> (f32, f32) {
    let opt = rt_raster::svg::usvg::Options {
        default_size: rt_raster::svg::usvg::Size::from_wh(200.0, 80.0).unwrap(),
        ..rt_raster::svg::usvg::Options::default()
    };
    let tree = rt_raster::svg::usvg::Tree::from_str(svg, &opt, &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    let rt_raster::svg::usvg::Node::Path(path) = &tree.root().children()[0] else {
        unreachable!()
    };
    (path.data().bounds().width(), path.data().bounds().height())
}

#[test]
fn default_size_for_root_without_size() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg'>
        <rect width='100%' height='50%'/>
    </svg>";
    assert_eq!(relative_root_rect_size(svg), (200.0, 40.0));
}

#[test]
fn default_size_for_root_with_relative_width() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='50%'>
        <rect width='100%' height='100%'/>
    </svg>";
    assert_eq!(relative_root_rect_size(svg), (100.0, 80.0));
}

#[test]
fn markers_do_not_extend_bounding_boxes() {
    let svg = "
        <svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'>
            <marker id='marker1' markerUnits='userSpaceOnUse' markerWidth='40' markerHeight='10'>
                <rect width='40' height='10'/>
            </marker>
            <g id='g1' transform='translate(3 5)'>
                <path id='path1' d='M 10 10 L 20 20 L 30 10' stroke='black' marker-end='url(#marker1)'/>
            </g>
        </svg>";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    let rt_raster::svg::usvg::Node::Group(group) = tree.node_by_id("g1").unwrap() else {
        unreachable!()
    };
    let path = tree.node_by_id("path1").unwrap();
    assert_eq!(group.abs_bounding_box(), path.abs_bounding_box());
    assert_eq!(group.stroke_bounding_box(), path.stroke_bounding_box());
    assert_eq!(
        group.abs_stroke_bounding_box(),
        path.abs_stroke_bounding_box()
    );
}

#[test]
fn invalid_stroke_dasharray_is_ignored() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg'>\
        <rect width='9' height='9' stroke='red' stroke-dasharray='5 3 foo'/>\
    </svg>";
    let tree =
        rt_raster::svg::usvg::Tree::from_str(svg, &rt_raster::svg::usvg::Options::default(), &rt_raster::svg::usvg::Resolvers::default()).unwrap();

    let rt_raster::svg::usvg::Node::Path(path) = &tree.root().children()[0] else {
        unreachable!()
    };
    assert_eq!(path.stroke().unwrap().dasharray(), None);
}

#[test]
fn effect_regions_out_of_range() {
    for svg in [
        "<pattern id='a' width='1e-30' height='1e-30'><path d='M 0 0 h 1 v 1'/></pattern>
        <rect width='1e-30' height='1e-30' fill='url(#a)'/>",
        "<mask id='a' width='1e-30' height='1e-30'><path d='M 0 0 h 1 v 1'/></mask>
        <rect width='1e-30' height='1e-30' mask='url(#a)'/>",
        "<filter id='a' width='1e30' height='1e30'><feFlood/></filter>
        <rect width='1e30' height='1e30' filter='url(#a)'/>",
        "<rect width='2e38' height='2e38' filter='blur(1)'/>",
    ] {
        let svg = format!("<svg xmlns='http://www.w3.org/2000/svg'>{svg}</svg>");
        let opt = rt_raster::svg::usvg::Options::default();
        rt_raster::svg::usvg::Tree::from_str(&svg, &opt, &rt_raster::svg::usvg::Resolvers::default()).unwrap();
    }
}

#[test]
fn huge_circle_has_few_curves() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg'><circle r='1e30'/></svg>";
    let opt = rt_raster::svg::usvg::Options::default();
    let tree = rt_raster::svg::usvg::Tree::from_str(svg, &opt, &rt_raster::svg::usvg::Resolvers::default()).unwrap();

    let rt_raster::svg::usvg::Node::Path(path) = &tree.root().children()[0] else {
        unreachable!()
    };
    assert!(path.data().len() < 200);
}
