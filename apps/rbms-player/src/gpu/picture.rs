//! Reading a drawn frame back out of the GPU: the picture a player asks for of what is on the
//! screen, and what a test compares a frame by.
//!
//! A picture never waits for the display. The frame it is asked for on is drawn once more into a
//! texture of its own, copied into a buffer the queue hands back when it is done with it, and the
//! buffer is unpacked by whoever takes the finished picture, off the frame thread.

use std::sync::mpsc::{Receiver, TryRecvError};

use super::batch::{self, BYTES_PER_PIXEL};
use super::{Gpu, GpuError, Viewport};

/// How opaque every pixel of a picture is: the screen is, whatever a skin blended into it.
const OPAQUE: u8 = u8::MAX;

/// The bytes of a pixel, in the order a target keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChannelOrder {
    Rgba,
    Bgra,
}

impl ChannelOrder {
    /// The order `format` keeps, or `None` for one that is not four plain bytes a pixel.
    fn of(format: wgpu::TextureFormat) -> Option<ChannelOrder> {
        match format.remove_srgb_suffix() {
            wgpu::TextureFormat::Rgba8Unorm => Some(ChannelOrder::Rgba),
            wgpu::TextureFormat::Bgra8Unorm => Some(ChannelOrder::Bgra),
            _ => None,
        }
    }
}

/// A picture that was asked for, and how far it has got.
#[derive(Default)]
pub(super) enum Picture {
    #[default]
    None,
    /// The next frame that is drawn is the one.
    Asked,
    /// The frame has been drawn, and its pixels are on their way back.
    Reading(FrameRead),
    /// The frame could not be read at all.
    Refused(GpuError),
}

/// The pixels of a drawn frame in a buffer the queue is filling, or has filled.
pub(crate) struct FrameRead {
    buffer: wgpu::Buffer,
    mapped: Receiver<Result<(), wgpu::BufferAsyncError>>,
    stride: u32,
    width: u32,
    height: u32,
    order: ChannelOrder,
}

/// An image as tightly packed RGBA8 rows, top row first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pixels {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Vec<u8>,
}

impl Pixels {
    /// The same image with nothing of it see-through.
    pub(crate) fn opaque(mut self) -> Pixels {
        for alpha in self.rgba.iter_mut().skip(BYTES_PER_PIXEL as usize - 1).step_by(BYTES_PER_PIXEL as usize) {
            *alpha = OPAQUE;
        }
        self
    }
}

impl FrameRead {
    /// Whether the queue has handed the buffer back, or how it failed to.
    fn state(&self) -> Option<Result<(), GpuError>> {
        match self.mapped.try_recv() {
            Ok(result) => Some(result.map_err(|e| GpuError::Readback(e.to_string()))),
            Err(TryRecvError::Empty) => None,
            Err(gone @ TryRecvError::Disconnected) => Some(Err(GpuError::Readback(gone.to_string()))),
        }
    }

    /// Unpack a buffer that has come back.
    pub(crate) fn into_pixels(self) -> Pixels {
        let rows = self.buffer.slice(..).get_mapped_range();
        let rgba = tight_rgba(&rows, self.stride, self.width, self.order);
        drop(rows);
        self.buffer.unmap();
        Pixels { width: self.width, height: self.height, rgba }
    }
}

/// `rows`, each `stride` bytes with `width` pixels at the front of it, packed tight as RGBA8.
fn tight_rgba(rows: &[u8], stride: u32, width: u32, order: ChannelOrder) -> Vec<u8> {
    let tight = (width * BYTES_PER_PIXEL) as usize;
    let mut rgba: Vec<u8> = rows.chunks_exact(stride as usize).flat_map(|row| &row[..tight]).copied().collect();
    if order == ChannelOrder::Bgra {
        for pixel in rgba.chunks_exact_mut(BYTES_PER_PIXEL as usize) {
            pixel.swap(0, 2);
        }
    }
    rgba
}

impl Gpu {
    /// Take a picture of the next frame that is drawn. It is there to be taken a few frames later
    /// ([`Gpu::finished_picture`]). Asked for again before then, it is still one picture.
    pub(crate) fn ask_for_picture(&mut self) {
        if matches!(self.picture, Picture::None) {
            self.picture = Picture::Asked;
        }
    }

    /// The picture that was asked for, once its pixels are back, or why there is none.
    pub(crate) fn finished_picture(&mut self) -> Option<Result<FrameRead, GpuError>> {
        match std::mem::take(&mut self.picture) {
            Picture::Reading(read) => {
                let polled = self.device.poll(wgpu::PollType::Poll).map_err(|e| GpuError::Readback(e.to_string()));
                match polled.map(|_| read.state()) {
                    Ok(None) => {
                        self.picture = Picture::Reading(read);
                        None
                    }
                    Ok(Some(done)) => Some(done.map(|()| read)),
                    Err(error) => Some(Err(error)),
                }
            }
            Picture::Refused(error) => Some(Err(error)),
            waiting => {
                self.picture = waiting;
                None
            }
        }
    }

    /// Draw the queued frame into a texture of its own as well, when a picture of it was asked for.
    /// The picture is the part of the target the frame lands in, without the bars beside it.
    pub(super) fn picture_the_frame(&mut self) {
        if !matches!(self.picture, Picture::Asked) {
            return;
        }
        let (width, height) = self.target.size();
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let commands = self.encode(&texture.create_view(&wgpu::TextureViewDescriptor::default()));
        self.picture = match self.read_back(commands, &texture, self.viewport) {
            Ok(read) => Picture::Reading(read),
            Err(error) => Picture::Refused(error),
        };
    }

    /// Submit `commands`, which draw `texture`, with a copy of `region` of it into a buffer that is
    /// asked for back.
    pub(super) fn read_back(&self, mut commands: wgpu::CommandEncoder, texture: &wgpu::Texture, region: Viewport) -> Result<FrameRead, GpuError> {
        let order = ChannelOrder::of(texture.format()).ok_or_else(|| GpuError::Readback(format!("{:?}", texture.format())))?;
        let stride = batch::padded_row_bytes(region.width);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture"),
            size: u64::from(stride) * u64::from(region.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        commands.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: region.x, y: region.y, z: 0 }, ..texture.as_image_copy() },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(region.height) },
            },
            wgpu::Extent3d { width: region.width, height: region.height, depth_or_array_layers: 1 },
        );
        self.queue.submit([commands.finish()]);
        let (sender, mapped) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
            sender.send(result).ok();
        });
        Ok(FrameRead { buffer, mapped, stride, width: region.width, height: region.height, order })
    }

    /// Draw the queued frame into the offscreen target and hand its pixels back.
    ///
    /// The bytes are what the target holds, with no colour transfer applied on the way in or out,
    /// so they compare directly against what `rbms_render::CpuCanvas` computes for the same draws.
    #[cfg(test)]
    pub(crate) fn capture(&mut self) -> Result<Vec<u8>, GpuError> {
        let texture = match &self.target {
            super::Target::Offscreen { texture } => texture.clone(),
            super::Target::Window { .. } => return Err(GpuError::NotOffscreen),
        };
        let commands = self.encode(&texture.create_view(&wgpu::TextureViewDescriptor::default()));
        let whole = Viewport { x: 0, y: 0, width: texture.width(), height: texture.height() };
        let read = self.read_back(commands, &texture, whole)?;
        self.settle();
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| GpuError::Readback(e.to_string()))?;
        read.mapped.recv().map_err(|e| GpuError::Readback(e.to_string()))?.map_err(|e| GpuError::Readback(e.to_string()))?;
        Ok(read.into_pixels().rgba)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two rows of one pixel each, padded to `STRIDE`.
    const STRIDE: u32 = 8;
    const ROWS: [u8; 16] = [1, 2, 3, 4, 9, 9, 9, 9, 5, 6, 7, 8, 9, 9, 9, 9];

    #[test]
    fn padded_rows_come_back_tight_and_in_rgba_order() {
        assert_eq!(tight_rgba(&ROWS, STRIDE, 1, ChannelOrder::Rgba), [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(tight_rgba(&ROWS, STRIDE, 1, ChannelOrder::Bgra), [3, 2, 1, 4, 7, 6, 5, 8]);
    }

    #[test]
    fn a_target_is_read_only_when_its_pixels_are_four_plain_bytes() {
        assert_eq!(ChannelOrder::of(wgpu::TextureFormat::Bgra8UnormSrgb), Some(ChannelOrder::Bgra));
        assert_eq!(ChannelOrder::of(wgpu::TextureFormat::Rgba8Unorm), Some(ChannelOrder::Rgba));
        assert_eq!(ChannelOrder::of(wgpu::TextureFormat::Rgba16Float), None);
    }

    #[test]
    fn an_opaque_picture_keeps_its_colours() {
        let picture = Pixels { width: 2, height: 1, rgba: vec![1, 2, 3, 0, 5, 6, 7, 128] };
        assert_eq!(picture.opaque().rgba, [1, 2, 3, 255, 5, 6, 7, 255]);
    }
}
