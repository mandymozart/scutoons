//! A slice-sized text-box picture, prepared by deck-story's shared renderer and packed by the host.
use crate::base::draw::DrawList;
use super::controls::Rect;

pub fn draw(d: &mut DrawList, slice: Rect, picture: u64) {
    d.picture(slice.x, slice.y, slice.w, slice.h, picture);
}
