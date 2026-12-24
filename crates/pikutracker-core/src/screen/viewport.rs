use super::frame::FrameSize;

pub fn integer_scale(window_width: u32, window_height: u32) -> u32 {
    integer_scale_of(FrameSize::LANDSCAPE, window_width, window_height)
}

pub fn integer_scale_of(frame: FrameSize, window_width: u32, window_height: u32) -> u32 {
    (window_width / frame.width)
        .min(window_height / frame.height)
        .max(1)
}
