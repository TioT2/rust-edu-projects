pub mod math;
pub mod image;
pub mod timer;
pub mod input;
pub mod fixed;

use std::sync::Arc;

use image::{ImageBuffer, ImageBufferMut};
use input::Input;
use math::{Ext2, Ext2f32, Ext2us, Vec2, Vec2f, Vec3, Vec3f};
use timer::Timer;

struct Window {
    window: Arc<winit::window::Window>,
    surface_extent: Ext2us,
    surface: softbuffer::Surface<Arc<winit::window::Window>, Arc<winit::window::Window>>,
}

struct WindowSurface<'t> {
    buffer: softbuffer::Buffer<'t, Arc<winit::window::Window>, Arc<winit::window::Window>>,
    extent: Ext2us,
}

pub trait WindowSurfaceTrait<'t>: ImageBufferMut<'t> {
    fn present(self);
}

impl<'t> WindowSurface<'t> {
    pub fn present(self) {
        _ = self.buffer.present();
    }
}

impl<'t> ImageBuffer<'t> for WindowSurface<'t> {
    fn bits(&self) -> &[u32] {
        &self.buffer
    }

    fn extent(&self) -> Ext2us {
        self.extent.clone()
    }

    fn stride(&self) -> usize {
        self.extent.w
    }
}

impl<'t> ImageBufferMut<'t> for WindowSurface<'t> {
    fn bits_mut(&mut self) -> &mut [u32] {
        &mut self.buffer
    }
}

impl Window {
    pub fn new(event_loop: &winit::event_loop::ActiveEventLoop) -> Option<Self> {
        let window = Arc::new(event_loop.create_window(winit::window::WindowAttributes::default()
            .with_title("Software BSP-Based 3D")
        ).ok()?);
        let mut s = Self {
            surface_extent: {
                let e = window.inner_size();
                Ext2us::new(e.width as usize, e.height as usize)
            },
            surface: softbuffer::Surface::new(&softbuffer::Context::new(window.clone()).ok()?, window.clone()).ok()?,
            window,
        };

        s.resize(s.surface_extent.clone());

        Some(s)
    }

    pub fn resize(&mut self, new_extent: Ext2us) {
        let width = std::num::NonZeroU32::try_from(new_extent.w as u32).unwrap_or(std::num::NonZeroU32::MIN);
        let height = std::num::NonZeroU32::try_from(new_extent.h as u32).unwrap_or(std::num::NonZeroU32::MIN);

        self.surface_extent = new_extent;

        _ = self.surface.resize(width, height);
    }

    pub fn get_surface<'t>(&'t mut self) -> Option<WindowSurface<'t>> {
        let extent = {
            let e = self.window.inner_size();
            Ext2us::new(e.width as usize, e.height as usize)
        };
        if extent != self.surface_extent {
            self.resize(extent);
        }

        Some(WindowSurface {
            buffer: self.surface.buffer_mut().ok()?,
            extent: self.surface_extent.clone(),
        })
    }
}

/// RGBX8 surface representation structure
struct Surface<'t> {
    pub extent: Ext2us,
    pub stride: usize,
    pub bits: &'t mut [u32],
}

impl<'t> Surface<'t> {
    pub fn new(data: &'t mut dyn ImageBufferMut<'t>) -> Self {
        Self {
            extent: data.extent(),
            stride: data.stride(),
            bits: data.bits_mut(),
        }
    }

    #[inline]
    pub unsafe fn set_pixel_unchecked(&mut self, x: usize, y: usize, color: u32) {
        *self.bits.get_unchecked_mut(y * self.stride + x) = color;
    }

    /// Line clipping in on (0, 0, width, height) rectangle function
    /// * `x0`, `y0` - first line point position
    /// * `x1`, `y1` - second line point position
    /// * `w`, `h` - clipping surface size
    /// * Returns (optionally, line can be clipped fully), clipped line points, granted, that they are contained in (0, 0, w, h) rectangle.
    fn clip_line(mut x0: isize, mut y0: isize, mut x1: isize, mut y1: isize, w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
        // Clip line
        const LOC_INSIDE    : u32 = 0;
        const LOC_LEFT    : u32 = 1;
        const LOC_RIGHT    : u32 = 2;
        const LOC_BOTTOM    : u32 = 4;
        const LOC_TOP    : u32 = 8;

        let w = w as isize - 1;
        let h = h as isize - 1;

        let get_point_code = |x: isize, y: isize| {
            let mut code = LOC_INSIDE;

            if x < 0 { code |= LOC_LEFT; }
            if x > w { code |= LOC_RIGHT; }
            if y < 0 { code |= LOC_TOP; }
            if y > h { code |= LOC_BOTTOM; }

            code
        };

        let mut code_0 = get_point_code(x0, y0);
        let mut code_1 = get_point_code(x1, y1);

        if 'intersection_loop: loop {
            if (code_0 | code_1) == LOC_INSIDE {
                break 'intersection_loop true;
            }

            if (code_0 & code_1) != LOC_INSIDE {
                break 'intersection_loop false;
            }

            let out_code = if code_0 != LOC_INSIDE {
                code_0
            } else {
                code_1
            };

            let dx = x1 - x0;
            let dy = y1 - y0;

            let (px, py) = if out_code & LOC_TOP != 0 {
                (x0 - dx * y0 / dy, 0)
            } else if out_code & LOC_BOTTOM != 0 {
                (x0 + dx * (h - y0) / dy, h)
            } else if out_code & LOC_LEFT != 0 {
                (0, y0 - dy * x0 / dx)
            } else if out_code & LOC_RIGHT != 0 {
                (w, y0 + dy * (w - x0) / dx)
            } else {
                break 'intersection_loop false;
            };

            if out_code == code_0 {
                x0 = px;
                y0 = py;
                code_0 = get_point_code(x0, y0);
            } else {
                x1 = px;
                y1 = py;
                code_1 = get_point_code(x1, y1);
            }
        } {
            // Clipped values are safe to transmute into unsigned
            unsafe {
                Some((
                    std::mem::transmute::<isize, usize>(x0),
                    std::mem::transmute::<isize, usize>(y0),
                    std::mem::transmute::<isize, usize>(x1),
                    std::mem::transmute::<isize, usize>(y1),
                ))
            }
        } else {
            None
        }
    } // fn clip_line

    pub fn clear(&mut self, tone: u8) {
        unsafe {
            let mut pptr = self.bits.as_mut_ptr();
            let pend = pptr.add(self.stride * self.extent.h);

            while pptr < pend {
                pptr.write_bytes(tone, self.stride);
                pptr = pptr.add(self.stride);
            }
        }
    }

    pub fn draw_line(&mut self, x0: isize, y0: isize, x1: isize, y1: isize, color: u32) {
        if let Some((x0, y0, x1, y1)) = Self::clip_line(x0, y0, x1, y1, self.extent.w, self.extent.h) {
            unsafe {
                self.draw_line_unchecked(x0, y0, x1, y1, color);
            }
        }
    }

    pub unsafe fn draw_line_unchecked(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, color: u32) {
        let (mut dy, sy): (usize, usize) = if y1 < y0 {
            (y0 - y1, self.stride.wrapping_neg())
        } else {
            (y1 - y0, self.stride)
        };
        let (mut dx, sx): (usize, usize) = if x1 < x0 {
            (x0 - x1, 1usize.wrapping_neg())
        } else {
            (x1 - x0, 1usize)
        };

        let mut pptr = self.bits.as_mut_ptr().wrapping_add(y0 * self.stride + x0);
        pptr.write(color);

        if dx >= dy {
            let ie = 2 * dy;
            let mut f = ie.wrapping_sub(dx);
            let ine = ie.wrapping_sub(2 * dx);

            while dx != 0 {
                pptr = pptr.wrapping_add(sx);
                pptr.write(color);
                dx = dx.wrapping_sub(1);

                if f < std::mem::transmute(isize::MIN) {
                    pptr = pptr.wrapping_add(sy);
                    f = f.wrapping_add(ine);
                } else {
                    f = f.wrapping_add(ie);
                }
            }
        } else {
            let ie = 2 * dx;
            let mut f = ie.wrapping_sub(dy);
            let ine = ie.wrapping_sub(2 * dy);

            while dy != 0 {
                pptr = pptr.wrapping_add(sy);
                pptr.write(color);
                dy = dy.wrapping_sub(1);

                if f < std::mem::transmute(isize::MIN) {
                    pptr = pptr.wrapping_add(sx);
                    f = f.wrapping_add(ine);
                } else {
                    f = f.wrapping_add(ie);
                }
            }
        }
    } // fn draw_line_unchecked

    pub fn draw_polygon(&mut self, polygon: &[Vec2<i32>], color: u32) {
        const INVALID_INDEX: usize = !0usize;

        let (start_index, end_index) = {
            let mut min_y = i32::MAX;
            let mut max_y = i32::MIN;
            let mut min_index = INVALID_INDEX;
            let mut max_index = INVALID_INDEX;

            for (index, v) in polygon.iter().enumerate() {
                if v.y < min_y {
                    min_y = v.y;
                    min_index = index;
                }
                if v.y > max_y {
                    max_y = v.y;
                    max_index = index;
                }
            }

            (min_index, max_index)
        };

        if start_index == INVALID_INDEX || end_index == INVALID_INDEX {
            return;
        }

        let len = polygon.len();
        const FIXED_BITS: u32 = 12;

        unsafe {
            let extent = Ext2::new(self.extent.w as i32, self.extent.h as i32);
            let bits = self.bits.as_mut_ptr();

            let mut y = polygon.get_unchecked(start_index).y;
            let ey = polygon.get_unchecked(end_index).y.min(extent.h - 1);

            if ey <= 0 {
                return;
            }

            let ld = 1;
            let mut li = start_index;
            let mut lp = *polygon.get_unchecked(start_index);
            let mut lfdxdy = 0;
            let mut lfx = 0;

            let rd = len - 1;
            let mut ri = start_index;
            let mut rp = *polygon.get_unchecked(start_index);
            let mut rfdxdy = 0;
            let mut rfx = 0;

            while lp.y <= 0 || rp.y <= 0 {
                if lp.y <= rp.y {
                    rfx += rfdxdy * (lp.y - y);
                    y = lp.y;

                    li = (li + ld) % len;
                    let new_lp = *polygon.get_unchecked(li);
                    let dy = new_lp.y - lp.y;
                    lfdxdy = ((new_lp.x - lp.x) << FIXED_BITS) / if dy == 0 { 1 } else { dy };
                    lfx = lp.x << FIXED_BITS;
                    lp = new_lp;
                } else {
                    lfx += lfdxdy * (rp.y - y);
                    y = rp.y;

                    ri = (ri + rd) % len;
                    let new_rp = *polygon.get_unchecked(ri);
                    let dy = new_rp.y - rp.y;
                    rfdxdy = ((new_rp.x - rp.x) << FIXED_BITS) / if dy == 0 { 1 } else  { dy };
                    rfx = rp.x << FIXED_BITS;
                    rp = new_rp;
                }
            }

            while y <= ey {
                if y >= lp.y {
                    li = (li + ld) % len;
                    let new_lp = *polygon.get_unchecked(li);
                    let dy = new_lp.y - lp.y;
                    lfdxdy = ((new_lp.x - lp.x) << FIXED_BITS) / if dy == 0 { 1 } else { dy };
                    lfx = lp.x << FIXED_BITS;
                    lp = new_lp;
                } else {
                    lfx += lfdxdy;
                }

                if y >= rp.y {
                    ri = (ri + rd) % len;
                    let new_rp = *polygon.get_unchecked(ri);
                    let dy = new_rp.y - rp.y;
                    rfdxdy = ((new_rp.x - rp.x) << FIXED_BITS) / if dy == 0 { 1 } else  { dy };
                    rfx = rp.x << FIXED_BITS;
                    rp = new_rp;
                } else {
                    rfx += rfdxdy;
                }

                if y >= 0 {
                    let mut lbx = std::mem::transmute::<i32, u32>((lfx >> FIXED_BITS).clamp(0, extent.w));
                    let mut rbx = std::mem::transmute::<i32, u32>((rfx >> FIXED_BITS).clamp(0, extent.w));

                    if lbx > rbx {
                        let tmp = rbx;
                        rbx = lbx;
                        lbx = tmp;
                    }

                    let bp = bits.add(std::mem::transmute::<i32, u32>(y) as usize * self.stride);
                    let mut p = bp.add(lbx as usize);
                    let end = bp.add(rbx as usize);

                    while p <= end {
                        *p = color;
                        p = p.add(1);
                    }
                }

                y += 1;
            }
        }
    }
}

#[derive(Clone)]
struct Camera {
    pub location: Vec3f,
    pub world_to_camera: Vec3<Vec3f>,
}

impl Camera {
    pub fn new() -> Self {
        Self {
            location: (0.0, 0.0, 0.0).into(),
            world_to_camera: (
                (1.0, 0.0, 0.0).into(), // Right
                (0.0, 1.0, 0.0).into(), // Up
                (0.0, 0.0, 1.0).into(), // Dir
            ).into(),
        }
    }

    pub fn from_loc_at_up(loc: Vec3f, at: Vec3f, up: Vec3f) -> Camera {
        let direction = (at - loc).normalized();
        let right = (up % direction).normalized();
        let up = (direction % right).normalized();

        Self {
            location: loc,
            world_to_camera: Vec3::new(right, up, direction)
        }
    }

    pub fn normalize_basis(&mut self) {
        self.world_to_camera.z.normalize();
        self.world_to_camera.x = (self.world_to_camera.y % self.world_to_camera.z).normalized();
        self.world_to_camera.y = (self.world_to_camera.z % self.world_to_camera.x).normalized();
    }
}

#[derive(Copy, Clone)]
pub struct TextureId {
    value: u16,
}

impl TextureId {
    const INVALID_TEXTURE_ID: u16 = 0xFFFF;

    pub fn invalid() -> TextureId {
        TextureId {
            value: Self::INVALID_TEXTURE_ID
        }
    }

    pub fn from_index(index: u16) -> TextureId {
        TextureId { value: index, }
    }

    pub fn into_index(self) -> u16 {
        self.value
    }

    pub fn is_valid(self) -> bool {
        self.value == Self::INVALID_TEXTURE_ID
    }
}

pub struct Polygon {
    pub vertices: Vec<Vec3f>,
    pub normal: Vec3f,
    pub texture_u: Vec3f,
    pub texture_v: Vec3f,
    pub texture_id: TextureId,
}

pub struct Leaf {
    pub polygons: Vec<Polygon>,
}

pub struct DivisorPlane {
    pub back: Option<Leaf>,
    pub front: Option<Leaf>,
    pub plane: Plane,
}

pub struct Plane {
    pub pivot: Vec3f,
    pub normal: Vec3f,
}

impl PartialEq for Plane {
    fn eq(&self, other: &Self) -> bool {
        (self.normal ^ other.normal).abs() >= 1.0 - f32::EPSILON && ((self.pivot - other.pivot) ^ self.normal).abs() <= f32::EPSILON
    }
}

impl Eq for Plane {
    fn assert_receiver_is_total_eq(&self) {

    }
}

pub struct BspTreeElement {

}

struct Bsp {
}

struct Render {
    camera: Camera,
}

pub struct Mesh {
    pub vertices: Vec<Vec3f>,
    pub normals: Vec<Vec3f>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn from_obj<'t>(obj_lines: impl Iterator<Item = &'t str>) -> Option<Mesh> {
        let mut positions = Vec::<Vec3f>::new();
        let mut normals = Vec::<Vec3f>::new();

        positions.push(Vec3f {x: 0.0, y: 0.0, z: 0.0});
        normals.push(Vec3f {x: 0.0, y: 1.0, z: 0.0});

        let mut primitive_idx = Vec::<u32>::new();
        let mut primitive_ns = Vec::<Vec3f>::new();

        for line in obj_lines {
            let line = line.trim();
            let elems: Vec<&str> = line.split(' ').collect();

            if elems.len() < 1 {
                continue;
            }

            match *unsafe { elems.get_unchecked(0) } {
                "v" => {
                    if elems.len() >= 4 {
                        unsafe {
                            positions.push(Vec3f {
                                x: elems.get_unchecked(1).parse::<f32>().unwrap_or(0.0),
                                y: elems.get_unchecked(2).parse::<f32>().unwrap_or(0.0),
                                z: elems.get_unchecked(3).parse::<f32>().unwrap_or(0.0),
                            });
                        }
                    }

                },
                "vn" => {
                    if elems.len() >= 4 {
                        unsafe {
                            normals.push(Vec3f {
                                x: elems.get_unchecked(1).parse::<f32>().unwrap_or(0.0),
                                y: elems.get_unchecked(2).parse::<f32>().unwrap_or(0.0),
                                z: elems.get_unchecked(3).parse::<f32>().unwrap_or(0.0),
                            });
                        }
                    }
                },
                "f" => if elems.len() >= 3 {
                    let mut vertex_count: usize = 0;
                    let mut normal = Vec3f::new(0.0, 0.0, 0.0);
                    primitive_idx.push(0); // new vertex
                    primitive_idx.push(primitive_ns.len() as u32); // new normal
                    for vertex in &elems[1..] {
                        vertex_count += 1;

                        let components: Vec<&str> = vertex.split('/').collect();

                        if components.len() != 3 {
                            return None;
                        }
                        unsafe {
                            normal += *normals.get_unchecked(components.get_unchecked(2).parse::<u32>().unwrap_or(0) as usize);
                            primitive_idx.push(components.get_unchecked(0).parse::<u32>().unwrap_or(0));
                        }
                    }

                    unsafe {
                        let len = primitive_idx.len();
                        *primitive_idx.get_unchecked_mut(len - vertex_count - 2) = vertex_count as u32;
                    }
                    primitive_ns.push(normal.normalized());
                }
                _ => {},
            }
        }

        Some(Mesh {
            indices: primitive_idx,
            vertices: positions,
            normals: normals,
        })
    }
}

impl Render {
    /// Render creation function
    pub fn new() -> Self {
        Self {
            camera: Camera::from_loc_at_up(
                Vec3f::new(2.0,2.0, 2.0),
                Vec3f::new(0.0, 0.0, 0.0),
                Vec3f::new(0.0, 1.0, 0.0),
            ),
        }
    }

    pub fn get_camera(&self) -> &Camera {
        &self.camera
    }

    pub fn set_camera(&mut self, camera: Camera) {
        self.camera = camera;
    }

    pub fn render_mesh_wireframes<'t>(&mut self, mut window_surface: WindowSurface, mesh_set: impl Iterator<Item = &'t Mesh>) {
        let mut view = window_surface.view_mut(math::Rect::<usize>::new(0..window_surface.extent().w, 0..window_surface.extent().h)).unwrap();
        let mut surface = Surface::new(&mut view);

        surface.clear(0xFF);

        let extent = Ext2f32::new(surface.extent.w as f32, surface.extent.h as f32);

        let proj_near = 0.1;
        let proj_far = 100.0;
        let proj_w = 0.1;
        let proj_h = 0.1;

        let proj_inv_near = 1.0 / proj_near;
        let proj_inv_far = 1.0 / proj_far;

        let proj_ext_min = f32::max(extent.w, extent.h);
        let proj_x_x = 2.0 * proj_near / proj_w * extent.h / proj_ext_min;
        let proj_y_y = -2.0 * proj_near / proj_h * extent.w / proj_ext_min;

        let cam_right = self.camera.world_to_camera.x;
        let cam_up = self.camera.world_to_camera.y;
        let cam_dir = self.camera.world_to_camera.z;

        let cam_loc_right = self.camera.location ^ cam_right;
        let cam_loc_up = self.camera.location ^ cam_up;
        let cam_loc_dir = self.camera.location ^ cam_dir;

        let proj_x_add = extent.w / 2.0;
        let proj_x_mul = proj_x_add * proj_x_x;

        let proj_y_add = extent.h / 2.0;
        let proj_y_mul = proj_y_add * proj_y_y;

        let cam_right_scaled = cam_right * proj_x_mul;
        let cam_up_scaled = cam_up * proj_y_mul;
        let cam_loc_right_scaled = cam_loc_right * proj_x_mul;
        let cam_loc_up_scaled = cam_loc_up * proj_y_mul;

        let to_camera_space = |pt: Vec3f| {
            let inv_z = 1.0 / (pt.x * cam_dir.x   + pt.y * cam_dir.y   + pt.z * cam_dir.z   - cam_loc_dir);
            Vec3f::new(
                (pt.x * cam_right_scaled.x + pt.y * cam_right_scaled.y + pt.z * cam_right_scaled.z - cam_loc_right_scaled) * inv_z + proj_x_add,
                (pt.x * cam_up_scaled.x    + pt.y * cam_up_scaled.y    + pt.z * cam_up_scaled.z    - cam_loc_up_scaled   ) * inv_z + proj_y_add,
                inv_z
            )
        };

        let mut polygon = Vec::<Vec3f>::with_capacity(16);
        let mut ipolygon = Vec::with_capacity(16);

        for mesh in mesh_set {
            unsafe {
                let positions = mesh.vertices.as_ptr();

                let mut index = mesh.indices.as_ptr();
                let index_end = index.add(mesh.indices.len());

                while index < index_end {
                    let face_end = index.add(*index as usize + 2);

                    index = index.add(2);

                    while index < face_end {
                        polygon.push(to_camera_space(*positions.add(*index as usize)));
                        index = index.add(1);
                    }

                    'rendering: {
                        {
                            let (x0, y0, _) = polygon.get_unchecked(0).into_tuple();
                            let (x1, y1, _) = polygon.get_unchecked(1).into_tuple();
                            let (x2, y2, _) = polygon.get_unchecked(2).into_tuple();
                            if (x1 - x0) * (y2 - y1) - (y1 - y0) * (x2 - x1) <= 0.0 {
                                break 'rendering;
                            }
                        }

                        'fill: {
                            ipolygon.clear();
                            for p in &polygon {
                                ipolygon.push(Vec2::new(
                                    p.x.to_int_unchecked::<i32>(),
                                    p.y.to_int_unchecked::<i32>()
                                ));
                                if p.z >= proj_inv_near || p.z <= 0.0 {
                                    break 'fill;
                                }
                            }
                            let color = 0xCC;
                            surface.draw_polygon(&ipolygon, u32::from_le_bytes([color, color, color, 0]));
                        }

                        let mut fp = polygon.as_ptr();
                        let fpe = fp.add(polygon.len() - 1);
                        let mut draw = |p0: Vec3f, p1: Vec3f| {
                            if p0.z >= proj_inv_near || p1.z >= proj_inv_near || p0.z <= 0.0 || p1.z <= 0.0 {
                                return;
                            }
                            let color = 0;
                            surface.draw_line(
                                p0.x.to_int_unchecked::<isize>(),
                                p0.y.to_int_unchecked::<isize>(),
                                p1.x.to_int_unchecked::<isize>(),
                                p1.y.to_int_unchecked::<isize>(),
                                color
                            );
                        };

                        draw(fp.read(), fpe.read());
                        while fp < fpe {
                            draw(fp.read(), fp.add(1).read());
                            fp = fp.add(1);
                        }
                    }

                    polygon.clear();
                    index = face_end;
                }

            }
        }

        window_surface.present();
    }
}

struct Application {
    window: Option<Window>,
    render: Render,
    timer: Timer,
    input: Input,

    mesh: Mesh,
}

impl Application {
    pub fn new() -> Self {
        Self {
            window: None,
            render: Render::new(),
            timer: Timer::new(),
            input: Input::new(),
            mesh: Mesh::from_obj(include_str!("../models/rei.obj").lines()).unwrap(),
        }
    }
}

impl winit::application::ApplicationHandler for Application {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        self.window = Window::new(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        match event {
            winit::event::WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            winit::event::WindowEvent::KeyboardInput { event, .. } => {
                if let winit::keyboard::PhysicalKey::Code(code) = event.physical_key {
                    self.input.on_key_change(code, event.state == winit::event::ElementState::Pressed);
                }
            }
            winit::event::WindowEvent::RedrawRequested => if let Some(window_context) = self.window.as_mut() {

                'camera_control: {
                    let input_state = self.input.get_state();
                    let timer_state = self.timer.get_state();
                    let delta_time = timer_state.get_delta_time() as f32;

                    unsafe {
                        static mut T: Option<std::time::Instant> = None;

                        if let Some(time) = T {
                            let now = std::time::Instant::now();
                            let delta = now.duration_since(time);

                            if delta.as_secs_f32() > 1.0 {
                                T = Some(now);
                                println!("{}", timer_state.get_fps());
                            }
                        } else {
                            T = Some(std::time::Instant::now());
                        }
                    }

                    let move_axis = Vec3f::new(
                        (input_state.is_key_pressed(input::KeyCode::KeyD) as i32 - input_state.is_key_pressed(input::KeyCode::KeyA) as i32) as f32,
                        (input_state.is_key_pressed(input::KeyCode::KeyR) as i32 - input_state.is_key_pressed(input::KeyCode::KeyF) as i32) as f32,
                        (input_state.is_key_pressed(input::KeyCode::KeyW) as i32 - input_state.is_key_pressed(input::KeyCode::KeyS) as i32) as f32,
                    );
                    let rotate_axis = Vec2f::new(
                      (input_state.is_key_pressed(input::KeyCode::ArrowRight) as i32 - input_state.is_key_pressed(input::KeyCode::ArrowLeft) as i32) as f32,
                      (input_state.is_key_pressed(input::KeyCode::ArrowDown) as i32 - input_state.is_key_pressed(input::KeyCode::ArrowUp) as i32) as f32,
                    );

                    if move_axis.length() <= 0.01 && rotate_axis.length() <= 0.01 {
                        break 'camera_control;
                    }

                    let camera_location = self.render.get_camera().clone();
                    let movement_delta = (
                        camera_location.world_to_camera.x * move_axis.x +
                        camera_location.world_to_camera.y * move_axis.y +
                        camera_location.world_to_camera.z * move_axis.z
                    ) * delta_time * 8.0;

                    let direction = camera_location.world_to_camera.z;
                    let mut azimuth = direction.y.acos();
                    let mut elevator = direction.z.signum() * (
                        direction.x / (
                            direction.x * direction.x +
                            direction.z * direction.z
                        ).sqrt()
                    ).acos();

                    elevator += -rotate_axis.x * delta_time * 1.0;
                    azimuth += rotate_axis.y * delta_time * 1.0;

                    azimuth = azimuth.clamp(0.01, std::f32::consts::PI - 0.01);

                    let new_direction = Vec3f{
                        x: azimuth.sin() * elevator.cos(),
                        y: azimuth.cos(),
                        z: azimuth.sin() * elevator.sin()
                    };

                    self.render.set_camera(Camera::from_loc_at_up(camera_location.location + movement_delta, camera_location.location + movement_delta + new_direction, Vec3f::new(0.0, 1.0, 0.0)));

                }

                if let Some(window_surface) = window_context.get_surface() {
                    self.render.render_mesh_wireframes(window_surface, std::iter::once(&self.mesh));
                }

                self.input.clear_changed();
                self.timer.response();
                window_context.window.request_redraw();
            }
            _ => {},
        }
    }
}

fn main() {
    let mut app = Application::new();
    let event_loop = winit::event_loop::EventLoop::new().expect("Error initializing event loop.");
    event_loop.run_app(&mut app).expect("Error during application start.");


} // fn main

// file main.rs
