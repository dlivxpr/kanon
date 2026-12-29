//! Short native motions retained for [`DocumentCanvas`](crate::document::canvas::DocumentCanvas).
use nsh_core::prelude::*;

use super::theme::MOTION_FAST_MS;

pub const BASE_MS: f32 = 240.0;
const TOOLBAR_ENTER_DISTANCE: f32 = -4.0;

fn entering(spec: MotionSpec) -> Motion {
    if reduce_motion() {
        motion()
    } else {
        motion().entering(spec)
    }
}

pub fn toolbar_enter() -> Motion {
    entering(
        MotionSpec::new(KeyframeTiming::new(BASE_MS).easing(Easing::EaseOut))
            .values(MotionChannel::Opacity, [0.55, 1.0])
            .values(MotionChannel::TranslateY, [TOOLBAR_ENTER_DISTANCE, 0.0]),
    )
}

pub fn find_bar_enter() -> Motion {
    entering(
        MotionSpec::new(KeyframeTiming::new(MOTION_FAST_MS).easing(Easing::EaseOut))
            .values(MotionChannel::Opacity, [0.0, 1.0])
            .values(MotionChannel::TranslateY, [TOOLBAR_ENTER_DISTANCE, 0.0]),
    )
}

pub fn check_enter() -> Motion {
    entering(
        MotionSpec::new(KeyframeTiming::new(MOTION_FAST_MS).easing(Easing::EaseOut))
            .values(MotionChannel::Opacity, [0.0, 1.0])
            .values(MotionChannel::Scale, [0.7, 1.0])
            .spring(nsh_core::element::Spring::new(MOTION_FAST_MS).damping_ratio(0.7)),
    )
}

pub fn press_scale(scale: f32) -> impl Fn() -> f32 + Copy + 'static {
    move || if reduce_motion() { 1.0 } else { scale }
}
