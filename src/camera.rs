use glam::{Mat4, Vec3};

use crate::scene::CameraProjection;

pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub fov_y_radians: f32,
    pub projection: CameraProjection,
    pub ortho_height: f32,
    pub aspect: f32,
    pub z_near: f32,
    pub z_far: f32,
}

impl Camera {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            eye: Vec3::new(2.0, 1.5, 2.5),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y_radians: 45.0_f32.to_radians(),
            projection: CameraProjection::Perspective,
            ortho_height: 6.0,
            aspect: width as f32 / height.max(1) as f32,
            z_near: 0.1,
            z_far: 100.0,
        }
    }

    pub fn view_proj(&self) -> Mat4 {
        let view = Mat4::look_at_rh(self.eye, self.target, self.up);
        let proj = match self.projection {
            CameraProjection::Perspective => {
                Mat4::perspective_rh(self.fov_y_radians, self.aspect, self.z_near, self.z_far)
            }
            CameraProjection::Orthographic => {
                let half_h = (self.ortho_height * 0.5).max(1e-4);
                let half_w = half_h * self.aspect;
                Mat4::orthographic_rh(-half_w, half_w, -half_h, half_h, self.z_near, self.z_far)
            }
        };
        proj * view
    }
}
