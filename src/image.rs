type Rect = crate::math::Rect<usize>;
type Ext2 = crate::math::Ext2<usize>;

#[derive(Clone)]
pub struct Image {
    bits: Vec<u32>,
    width: usize,
    height: usize,
}

#[derive(Clone, PartialEq, Debug)]
pub enum ImageLoadingError {
    FormatGuessingError,
    FileOpeningError,
    ImageDecodingError,
    Unknown,
}


pub trait ImageBuffer<'t> {
    fn bits(&self) -> &[u32];
    fn extent(&self) -> Ext2;
    fn stride(&self) -> usize;

    fn view<'g>(&'g self, rect: Rect) -> Option<ImageView<'g>> {
        let (width, height) = self.extent().into_tuple();
        let (view_width, view_height) = rect.extent().into_tuple();

        if view_width > width || view_height > height ||
            rect.x.start >= width || rect.x.end > width ||
            rect.y.start >= height || rect.y.end > height {
            return None;
        }
        let stride = self.stride();

        ImageView::new(&self.bits()[(rect.y.start * stride + rect.x.start)..(rect.y.end * stride + rect.x.end)], view_width, view_height, stride)
    }
}

pub trait ImageBufferMut<'t>: ImageBuffer<'t> {
    fn bits_mut(&mut self) -> &mut [u32];

    fn view_mut<'g>(&'g mut self, rect: Rect) -> Option<ImageViewMut<'g>> {
        let (width, height) = self.extent().into_tuple();
        let (view_width, view_height) = rect.extent().into_tuple();

        if view_width > width || view_height > height ||
            rect.x.start >= width || rect.x.end > width ||
            rect.y.start >= height || rect.y.end > height {
            return None;
        }
        let stride = self.stride();

        ImageViewMut::new(&mut self.bits_mut()[(rect.y.start * stride + rect.x.start)..((rect.y.end - 1) * stride + rect.x.end)], view_width, view_height, stride)
    }
}

impl Image {
    pub fn load(path: &str) -> Result<Self, ImageLoadingError> {
        let image = image::io::Reader::open(path)

            .map_err(|_| ImageLoadingError::FileOpeningError)?
            .with_guessed_format()
            .map_err(|_| ImageLoadingError::FormatGuessingError)?
            .decode()
            .map_err(|_| ImageLoadingError::ImageDecodingError)?
            .into_rgba8();
                let mut bits: Vec<_> = image.pixels().map(|v| 0
            | ((v.0[0] as u32) <<  0)
            | ((v.0[1] as u32) <<  8)
            | ((v.0[2] as u32) << 16)
            | ((v.0[3] as u32) << 24)
        ).collect();
        let (width, height) = (image.width() as usize, image.height() as usize);
                if bits.len() >= width * height {
            bits.resize(width * height, 0);
            Ok(Self {
                width,
                height,
                bits,
            })
        } else {
            Err(ImageLoadingError::ImageDecodingError)
        }
    }

    pub fn from_buffer(buffer: &mut dyn ImageBuffer) -> Self {
        let (width, height) = buffer.extent().into_tuple();
        Self {
            bits: buffer
            .bits()
            .windows(buffer.stride())
            .fold(Vec::new(), |mut collector, span| {
                collector.extend(&span[..height]);
                collector
            }),
            width,
            height,
        }
    }
}

impl<'t> ImageBuffer<'t> for Image {
    fn extent(&self) -> Ext2 {
        Ext2::new(self.width, self.height)
    }

    fn bits(&self) -> &[u32] {
        &self.bits
    }

    fn stride(&self) -> usize {
        self.width
    }
}

impl<'t> ImageBufferMut<'t> for Image {
    fn bits_mut(&mut self) -> &mut [u32] {
        &mut self.bits
    }
}

pub struct ImageView<'t> {
    bits: &'t [u32],
    width: usize,
    height: usize,
    stride: usize,
}

impl<'t> ImageView<'t> {
    pub fn new(bits: &'t [u32], width: usize, height: usize, stride: usize) -> Option<Self> {
        if width <= stride && height * stride <= bits.len() {
            Some(Self {
                bits,
                width,
                height,
                stride,
            })
        } else {
            None
        }
    }
}

impl<'t> ImageBuffer<'t> for ImageView<'t> {
    fn bits(&self) -> &[u32] {
        &self.bits
    }

    fn extent(&self) -> Ext2 {
        Ext2::new(self.width, self.height)
    }

    fn stride(&self) -> usize {
        self.stride
    }
}

pub struct ImageViewMut<'t> {
    bits: &'t mut [u32],
    width: usize,
    height: usize,
    stride: usize,
}

impl<'t> ImageViewMut<'t> {
    pub fn new(bits: &'t mut [u32], width: usize, height: usize, stride: usize) -> Option<Self> {
        if width <= stride && height * stride <= bits.len() {
            Some(Self {
                bits,
                width,
                height,
                stride,
            })
        } else {
            None
        }
    }
}

impl<'t> ImageBuffer<'t> for ImageViewMut<'t> {
    fn bits(&self) -> &[u32] {
        &self.bits
    }

    fn extent(&self) -> Ext2 {
        Ext2::new(self.width, self.height)
    }

    fn stride(&self) -> usize {
        self.stride
    }
}

impl<'t> ImageBufferMut<'t> for ImageViewMut<'t> {
    fn bits_mut(&mut self) -> &mut [u32] {
        &mut self.bits
    }
}
