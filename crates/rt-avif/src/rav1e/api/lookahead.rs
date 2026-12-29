use crate::rav1e::Pixel;
use crate::rav1e::api::internal::InterConfig;
use crate::rav1e::context::{BlockOffset, FrameBlocks, TileBlockOffset};
use crate::rav1e::cpu_features::CpuFeatureLevel;
use crate::rav1e::dist::get_satd;
use crate::rav1e::encoder::{FrameInvariants, FrameState, IMPORTANCE_BLOCK_SIZE};
use crate::rav1e::frame::{AsRegion, PlaneOffset};
use crate::rav1e::me::estimate_tile_motion;
use crate::rav1e::partition::{BlockSize, get_intra_edges};
use crate::rav1e::predict::{IntraParam, PredictionMode};
use crate::rav1e::tiling::{Area, TileRect};
use crate::rav1e::transform::TxSize;
use crate::rav1e::util::Aligned;
use crate::v_frame::frame::Frame;
use crate::v_frame::plane::Plane;

pub(crate) const IMP_BLOCK_MV_UNITS_PER_PIXEL: i64 = 8;
pub(crate) const IMP_BLOCK_SIZE_IN_MV_UNITS: i64 = IMPORTANCE_BLOCK_SIZE as i64 * IMP_BLOCK_MV_UNITS_PER_PIXEL;
pub(crate) const IMP_BLOCK_AREA_IN_MV_UNITS: i64 = IMP_BLOCK_SIZE_IN_MV_UNITS * IMP_BLOCK_SIZE_IN_MV_UNITS;

pub(crate) fn estimate_intra_costs<T: Pixel>(
    temp_plane: &mut Plane<T>,
    frame: &Frame<T>,
    bit_depth: usize,
    cpu_feature_level: CpuFeatureLevel,
) -> Box<[u32]> {
    let plane = &frame.planes[0];
    let plane_after_prediction = temp_plane;

    let bsize = BlockSize::from_width_and_height(IMPORTANCE_BLOCK_SIZE, IMPORTANCE_BLOCK_SIZE);
    let tx_size = bsize.tx_size();

    let h_in_imp_b = plane.cfg.height / IMPORTANCE_BLOCK_SIZE;
    let w_in_imp_b = plane.cfg.width / IMPORTANCE_BLOCK_SIZE;
    let mut intra_costs = Vec::with_capacity(h_in_imp_b * w_in_imp_b);

    for y in 0..h_in_imp_b {
        for x in 0..w_in_imp_b {
            let plane_org = plane.region(Area::Rect {
                x: (x * IMPORTANCE_BLOCK_SIZE) as isize,
                y: (y * IMPORTANCE_BLOCK_SIZE) as isize,
                width: IMPORTANCE_BLOCK_SIZE,
                height: IMPORTANCE_BLOCK_SIZE,
            });

            // TODO: other intra prediction modes.
            let mut edge_buf = Aligned::uninit_array();
            let edge_buf = get_intra_edges(
                &mut edge_buf,
                &plane.as_region(),
                TileBlockOffset(BlockOffset { x, y }),
                0,
                0,
                bsize,
                PlaneOffset { x: (x * IMPORTANCE_BLOCK_SIZE) as isize, y: (y * IMPORTANCE_BLOCK_SIZE) as isize },
                TxSize::TX_8X8,
                bit_depth,
                Some(PredictionMode::DC_PRED),
                false,
                IntraParam::None,
            );

            let mut plane_after_prediction_region = plane_after_prediction.region_mut(Area::Rect {
                x: (x * IMPORTANCE_BLOCK_SIZE) as isize,
                y: (y * IMPORTANCE_BLOCK_SIZE) as isize,
                width: IMPORTANCE_BLOCK_SIZE,
                height: IMPORTANCE_BLOCK_SIZE,
            });

            PredictionMode::DC_PRED.predict_intra(
                TileRect {
                    x: x * IMPORTANCE_BLOCK_SIZE,
                    y: y * IMPORTANCE_BLOCK_SIZE,
                    width: IMPORTANCE_BLOCK_SIZE,
                    height: IMPORTANCE_BLOCK_SIZE,
                },
                &mut plane_after_prediction_region,
                tx_size,
                bit_depth,
                &[], // Not used by DC_PRED
                IntraParam::None,
                None, // Not used by DC_PRED
                &edge_buf,
                cpu_feature_level,
            );

            let plane_after_prediction_region = plane_after_prediction.region(Area::Rect {
                x: (x * IMPORTANCE_BLOCK_SIZE) as isize,
                y: (y * IMPORTANCE_BLOCK_SIZE) as isize,
                width: IMPORTANCE_BLOCK_SIZE,
                height: IMPORTANCE_BLOCK_SIZE,
            });

            let intra_cost = get_satd(
                &plane_org,
                &plane_after_prediction_region,
                bsize.width(),
                bsize.height(),
                bit_depth,
                cpu_feature_level,
            );

            intra_costs.push(intra_cost);
        }
    }

    intra_costs.into_boxed_slice()
}

pub(crate) fn compute_motion_vectors<T: Pixel>(
    fi: &mut FrameInvariants<T>,
    fs: &mut FrameState<T>,
    inter_cfg: &InterConfig,
) {
    let mut blocks = FrameBlocks::new(fi.w_in_b, fi.h_in_b);
    fi.sequence.tiling.tile_iter_mut(fs, &mut blocks).collect::<Vec<_>>().into_iter().for_each(|mut ctx| {
        let ts = &mut ctx.ts;
        estimate_tile_motion(fi, ts, inter_cfg);
    });
}
