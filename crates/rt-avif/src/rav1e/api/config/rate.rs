// Copyright (c) 2020-2022, The rav1e contributors. All rights reserved
//
// This source code is subject to the terms of the BSD 2 Clause License and
// the Alliance for Open Media Patent License 1.0. If the BSD 2 Clause License
// was not distributed with this source code in the LICENSE file, you can
// obtain it at www.aomedia.org/license/software. If the Alliance for Open
// Media Patent License 1.0 was not distributed with this source code in the
// PATENTS file, you can obtain it at www.aomedia.org/license/patent.

/// Rate control configuration
#[derive(Clone, Debug, Default)]
pub struct RateControlConfig {
    pub(crate) emit_pass_data: bool,
    pub(crate) summary: Option<RateControlSummary>,
}

pub use crate::rav1e::rate::RCSummary as RateControlSummary;

impl RateControlSummary {}

impl RateControlConfig {}
