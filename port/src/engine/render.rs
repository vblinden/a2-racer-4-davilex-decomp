//! Drawing the race with OpenGL 1.x: the road's chunks, models with their textures, and
//! the camera. The game's world is left-handed (Direct3D: x right, y up, z forward); the
//! camera mirrors it in z for OpenGL, so everything else works in the game's coordinates.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::mem::{offset_of, size_of};
use std::rc::Rc;

use crate::engine::mesh::{Mesh, MeshVertex};
use crate::engine::road::{RoadChunk, RoadQuad};
use crate::engine::texture::TextureManager;
use crate::platform::gl::*;

const PI: f32 = 3.14159265;

#[derive(Default)]
struct IndexedBatch {
	verts: Vec<MeshVertex>,
	indices: Vec<u16>,
}

pub struct Renderer<'a> {
	pub textures: &'a TextureManager,
	/// the camera, game coordinates
	pub eye: [f32; 3],
	/// Road chunk lists as vertex-array meshes, built once (by chunk address) instead of
	/// emitting every road vertex through immediate mode each frame.
	chunk_cache: RefCell<BTreeMap<usize, [Option<Rc<Mesh>>; 4]>>,
	/// Visible road chunks accumulated per texture list, drawn in four calls.
	road_batch: RefCell<[IndexedBatch; 4]>,
	/// Static objects accumulated by texture, drawn in one call per texture; the buffers
	/// (and their capacities) are reused every frame.
	object_batch: RefCell<BTreeMap<u32, IndexedBatch>>,
}

impl<'a> Renderer<'a> {
	pub fn new(textures: &'a TextureManager) -> Self {
		Renderer {
			textures,
			eye: [0.0; 3],
			chunk_cache: RefCell::new(BTreeMap::new()),
			road_batch: RefCell::new(Default::default()),
			object_batch: RefCell::new(BTreeMap::new()),
		}
	}

	/// Binds a texture (0: none), with alpha testing for colour-keyed ones.
	pub fn bind(&self, tex: u32) {
		if tex != 0 {
			glEnable(GL_TEXTURE_2D);
			glBindTexture(GL_TEXTURE_2D, tex);
		} else {
			glDisable(GL_TEXTURE_2D);
		}
		if tex != 0 && self.textures.transparent(tex) {
			glEnable(GL_ALPHA_TEST);
			glAlphaFunc(GL_GREATER, 0.5);
		} else {
			glDisable(GL_ALPHA_TEST);
		}
	}

	/// tint: a colour for the whole model in place of its vertex colours.
	pub fn draw_mesh(&self, m: &Mesh, tex: u32, tint: Option<&[f32; 4]>) {
		self.draw_mesh_inner(m, tex, tint, true);
	}

	/// Like draw_mesh, but without the colour-key alpha test: for the HUD's blended
	/// elements, whose vertex alpha is often exactly 0.5 (portraits, glass) and would
	/// fail a `GREATER 0.5` test.
	pub fn draw_mesh_blended(&self, m: &Mesh, tex: u32, tint: Option<&[f32; 4]>) {
		self.draw_mesh_inner(m, tex, tint, false);
	}

	fn draw_mesh_inner(&self, m: &Mesh, tex: u32, tint: Option<&[f32; 4]>, alpha_test: bool) {
		if m.indices.is_empty() {
			return;
		}
		self.bind(tex);
		if !alpha_test {
			glDisable(GL_ALPHA_TEST);
		}
		glEnableClientState(GL_VERTEX_ARRAY);
		glEnableClientState(GL_TEXTURE_COORD_ARRAY);
		let v = m.vertices.as_ptr() as *const u8;
		let stride = size_of::<MeshVertex>() as GLsizei;
		if let Some(tint) = tint {
			glColor4f(tint[0], tint[1], tint[2], tint[3]);
		} else {
			glEnableClientState(GL_COLOR_ARRAY);
			glColorPointer(
				4,
				GL_UNSIGNED_BYTE,
				stride,
				v.wrapping_add(offset_of!(MeshVertex, colour)) as *const c_void,
			);
		}
		glVertexPointer(3, GL_FLOAT, stride, v.wrapping_add(offset_of!(MeshVertex, x)) as *const c_void);
		glTexCoordPointer(2, GL_FLOAT, stride, v.wrapping_add(offset_of!(MeshVertex, u)) as *const c_void);
		glDrawElements(
			GL_TRIANGLES,
			m.indices.len() as GLsizei,
			GL_UNSIGNED_SHORT,
			m.indices.as_ptr() as *const c_void,
		);
		glDisableClientState(GL_COLOR_ARRAY);
		glColor4f(1.0, 1.0, 1.0, 1.0);
		glDisableClientState(GL_TEXTURE_COORD_ARRAY);
		glDisableClientState(GL_VERTEX_ARRAY);
		if !alpha_test {
			self.bind(tex);
		}
	}

	/// Draws already-expanded triangles from client arrays. The texture must already be
	/// bound (bind() sets the alpha test we may then want to override).
	pub fn draw_vertices(&self, verts: &[MeshVertex], tint: Option<&[f32; 4]>) {
		if verts.is_empty() {
			return;
		}
		glEnableClientState(GL_VERTEX_ARRAY);
		glEnableClientState(GL_TEXTURE_COORD_ARRAY);
		let v = verts.as_ptr() as *const u8;
		let stride = size_of::<MeshVertex>() as GLsizei;
		if let Some(tint) = tint {
			glColor4f(tint[0], tint[1], tint[2], tint[3]);
		} else {
			glEnableClientState(GL_COLOR_ARRAY);
			glColorPointer(
				4,
				GL_UNSIGNED_BYTE,
				stride,
				v.wrapping_add(offset_of!(MeshVertex, colour)) as *const c_void,
			);
		}
		glVertexPointer(3, GL_FLOAT, stride, v.wrapping_add(offset_of!(MeshVertex, x)) as *const c_void);
		glTexCoordPointer(2, GL_FLOAT, stride, v.wrapping_add(offset_of!(MeshVertex, u)) as *const c_void);
		glDrawArrays(GL_TRIANGLES, 0, verts.len() as GLsizei);
		glDisableClientState(GL_COLOR_ARRAY);
		glColor4f(1.0, 1.0, 1.0, 1.0);
		glDisableClientState(GL_TEXTURE_COORD_ARRAY);
		glDisableClientState(GL_VERTEX_ARRAY);
	}

	/// Draws indexed triangles from client arrays; the texture must already be bound.
	pub fn draw_indexed(&self, verts: &[MeshVertex], indices: &[u16]) {
		if indices.is_empty() {
			return;
		}
		glEnableClientState(GL_VERTEX_ARRAY);
		glEnableClientState(GL_TEXTURE_COORD_ARRAY);
		glEnableClientState(GL_COLOR_ARRAY);
		let v = verts.as_ptr() as *const u8;
		let stride = size_of::<MeshVertex>() as GLsizei;
		glColorPointer(4, GL_UNSIGNED_BYTE, stride, v.wrapping_add(offset_of!(MeshVertex, colour)) as *const c_void);
		glVertexPointer(3, GL_FLOAT, stride, v.wrapping_add(offset_of!(MeshVertex, x)) as *const c_void);
		glTexCoordPointer(2, GL_FLOAT, stride, v.wrapping_add(offset_of!(MeshVertex, u)) as *const c_void);
		glDrawElements(GL_TRIANGLES, indices.len() as GLsizei, GL_UNSIGNED_SHORT, indices.as_ptr() as *const c_void);
		glDisableClientState(GL_COLOR_ARRAY);
		glDisableClientState(GL_TEXTURE_COORD_ARRAY);
		glDisableClientState(GL_VERTEX_ARRAY);
	}

	/// Appends a chunk's lists to the road batch (see flush_chunk_batch).
	pub fn draw_chunk_batched(&self, c: &RoadChunk, tex: &[u32; 4]) {
		let meshes = self.chunk_meshes(c);
		let mut batch = self.road_batch.borrow_mut();
		for l in 0..4 {
			if c.lists[l].is_empty() {
				continue;
			}
			let Some(mesh) = &meshes[l] else {
				// Too large for u16 indices: flush this list, then draw it immediately.
				if !batch[l].indices.is_empty() {
					self.bind(tex[l]);
					self.draw_indexed(&batch[l].verts, &batch[l].indices);
					batch[l].verts.clear();
					batch[l].indices.clear();
				}
				self.bind(tex[l]);
				glBegin(GL_TRIANGLES);
				for q in &c.lists[l] {
					for &t in &q.tri {
						let v = &q.v[t as usize];
						let col = v.colour.to_ne_bytes();
						glColor4ub(col[0], col[1], col[2], 255);
						glTexCoord2f(v.u, v.v);
						glVertex3f(v.x, v.y, v.z);
					}
				}
				glEnd();
				continue;
			};
			if batch[l].verts.len() + mesh.vertices.len() > 65000 {
				self.bind(tex[l]);
				self.draw_indexed(&batch[l].verts, &batch[l].indices);
				batch[l].verts.clear();
				batch[l].indices.clear();
			}
			let base = batch[l].verts.len() as u16;
			batch[l].verts.extend_from_slice(&mesh.vertices);
			batch[l].indices.extend(mesh.indices.iter().map(|&i| base + i));
		}
	}

	/// Draws the accumulated road batch, one call per texture list.
	pub fn flush_chunk_batch(&self, tex: &[u32; 4]) {
		let mut batch = self.road_batch.borrow_mut();
		for l in 0..4 {
			if batch[l].indices.is_empty() {
				continue;
			}
			self.bind(tex[l]);
			self.draw_indexed(&batch[l].verts, &batch[l].indices);
			batch[l].verts.clear();
			batch[l].indices.clear();
		}
	}

	/// The cached vertex-array meshes of a chunk's four lists (built on first use).
	fn chunk_meshes(&self, c: &RoadChunk) -> [Option<Rc<Mesh>>; 4] {
		let key = c as *const RoadChunk as usize;
		let mut cache = self.chunk_cache.borrow_mut();
		let entry = cache.entry(key).or_insert_with(|| [None, None, None, None]);
		for l in 0..4 {
			if !c.lists[l].is_empty() && entry[l].is_none() {
				entry[l] = chunk_list_mesh(&c.lists[l]);
			}
		}
		entry.clone()
	}

	/// Starts a frame's worth of batched static objects (see object_mesh).
	pub fn begin_objects(&self) {
		for (_, b) in self.object_batch.borrow_mut().iter_mut() {
			b.verts.clear();
			b.indices.clear();
		}
	}

	/// Adds one placed model to its texture's batch (transformed like the race's object
	/// placement: translate, then rotations about y, x, z).
	pub fn object_mesh(&self, tex: u32, m: &Mesh, pos: [f32; 3], rot: [f32; 3]) {
		let mut batch = self.object_batch.borrow_mut();
		let entry = batch.entry(tex).or_default();
		if !append_mesh_indexed(&mut entry.verts, &mut entry.indices, m, pos, rot) {
			self.bind(tex);
			self.draw_indexed(&entry.verts, &entry.indices);
			entry.verts.clear();
			entry.indices.clear();
			append_mesh_indexed(&mut entry.verts, &mut entry.indices, m, pos, rot);
		}
	}

	/// Draws the batched static objects, one call per texture.
	pub fn flush_objects(&self) {
		let batch = self.object_batch.borrow();
		for (tex, b) in batch.iter() {
			if !b.indices.is_empty() {
				self.bind(*tex);
				self.draw_indexed(&b.verts, &b.indices);
			}
		}
	}

	/// A chunk's four lists with the stage's road, grass, second grass and rail textures.
	pub fn draw_chunk(&self, c: &RoadChunk, tex: &[u32; 4]) {
		let meshes = self.chunk_meshes(c);
		for l in 0..4 {
			if c.lists[l].is_empty() {
				continue;
			}
			let mesh = meshes[l].clone();
			if let Some(mesh) = mesh {
				self.draw_mesh(&mesh, tex[l], None);
				continue;
			}
			self.bind(tex[l]);
			glBegin(GL_TRIANGLES);
			for q in &c.lists[l] {
				for &t in &q.tri {
					let v = &q.v[t as usize];
					let col = v.colour.to_ne_bytes();
					glColor4ub(col[0], col[1], col[2], 255);
					glTexCoord2f(v.u, v.v);
					glVertex3f(v.x, v.y, v.z);
				}
			}
			glEnd();
		}
	}
}

/// Appends a mesh's triangles (expanded) to `out`, transformed by translate(pos) then
/// rotations about y (rot[1]), x (rot[0]) and z (rot[2]) in degrees — the race's object
/// placement (glTranslatef + gl_rotate y, x, z).

/// Appends a mesh indexed (shared vertices) to `out_verts`/`out_indices`, transformed like
/// append_mesh. Returns false (appending nothing) if the vertices would overflow u16.

/// Appends a mesh indexed (shared vertices) to `out_verts`/`out_indices`, transformed by
/// translate(pos) then rotations about y (rot[1]), x (rot[0]) and z (rot[2]) in degrees.
/// Returns false (appending nothing) if the vertices would overflow u16 indices.
pub fn append_mesh_indexed(
	out_verts: &mut Vec<MeshVertex>,
	out_indices: &mut Vec<u16>,
	m: &Mesh,
	pos: [f32; 3],
	rot: [f32; 3],
) -> bool {
	if out_verts.len() + m.vertices.len() > u16::MAX as usize {
		return false;
	}
	let base = out_verts.len() as u16;
	let (sz, cz) = (rot[2] * PI / 180.0).sin_cos();
	let (sx, cx) = (rot[0] * PI / 180.0).sin_cos();
	let (sy, cy) = (rot[1] * PI / 180.0).sin_cos();
	for v in &m.vertices {
		let (mut x, mut y, mut z) = (v.x, v.y, v.z);
		let (nx, ny) = (x * cz - y * sz, x * sz + y * cz);
		x = nx;
		y = ny;
		let (ny, nz) = (y * cx - z * sx, y * sx + z * cx);
		y = ny;
		z = nz;
		let (nx, nz) = (x * cy + z * sy, -x * sy + z * cy);
		out_verts.push(MeshVertex {
			x: pos[0] + nx,
			y: pos[1] + y,
			z: pos[2] + nz,
			u: v.u,
			v: v.v,
			colour: v.colour,
			..Default::default()
		});
	}
	out_indices.extend(m.indices.iter().map(|&i| base + i));
	true
}

/// One road list as an indexed mesh; None if its vertices overflow u16 indices.
fn chunk_list_mesh(list: &[RoadQuad]) -> Option<Rc<Mesh>> {
	let mut vertices: Vec<MeshVertex> = Vec::with_capacity(list.len() * 4);
	let mut indices: Vec<u16> = Vec::with_capacity(list.len() * 6);
	for q in list {
		if vertices.len() + 4 > u16::MAX as usize {
			return None;
		}
		let base = vertices.len() as u16;
		for v in &q.v {
			vertices.push(MeshVertex {
				x: v.x,
				y: v.y,
				z: v.z,
				nx: 0.0,
				ny: 0.0,
				nz: 0.0,
				u: v.u,
				v: v.v,
				colour: v.colour,
			});
		}
		for &t in &q.tri {
			indices.push(base + t as u16);
		}
	}
	Some(Rc::new(Mesh { vertices, indices, ..Default::default() }))
}

pub fn gl_perspective(fov_y: f32, aspect: f32, znear: f32, zfar: f32) {
	let f = 1.0 / (fov_y / 2.0).tan();
	let m: [f32; 16] = [
		f / aspect,
		0.0,
		0.0,
		0.0,
		0.0,
		f,
		0.0,
		0.0,
		0.0,
		0.0,
		(zfar + znear) / (znear - zfar),
		-1.0,
		0.0,
		0.0,
		2.0 * zfar * znear / (znear - zfar),
		0.0,
	];
	glMatrixMode(GL_PROJECTION);
	glLoadMatrixf(m.as_ptr());
}

/// The view from eye towards target, in the game's left-handed coordinates (y up): the
/// world is mirrored in z for OpenGL.
pub fn gl_look_at(eye: &[f32; 3], target: &[f32; 3]) {
	let mut f = [target[0] - eye[0], target[1] - eye[1], -(target[2] - eye[2])];
	let mut n = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt();
	for x in f.iter_mut() {
		*x /= if n > 0.0 { n } else { 1.0 };
	}
	let up = [0.0f32, 1.0, 0.0];
	let mut s = [f[1] * up[2] - f[2] * up[1], f[2] * up[0] - f[0] * up[2], f[0] * up[1] - f[1] * up[0]];
	n = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
	for x in s.iter_mut() {
		*x /= if n > 0.0 { n } else { 1.0 };
	}
	let u = [s[1] * f[2] - s[2] * f[1], s[2] * f[0] - s[0] * f[2], s[0] * f[1] - s[1] * f[0]];
	let m: [f32; 16] = [s[0], u[0], -f[0], 0.0, s[1], u[1], -f[1], 0.0, s[2], u[2], -f[2], 0.0, 0.0, 0.0, 0.0, 1.0];
	glMatrixMode(GL_MODELVIEW);
	glLoadMatrixf(m.as_ptr());
	let mirror: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
	let t: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -eye[0], -eye[1], eye[2], 1.0];
	glMultMatrixf(t.as_ptr());
	glMultMatrixf(mirror.as_ptr());
}

pub fn gl_rotate(deg: f32, x: f32, y: f32, z: f32) {
	let a = deg * PI / 180.0;
	let c = a.cos();
	let s = a.sin();
	let t = 1.0 - c;
	let m: [f32; 16] = [
		t * x * x + c,
		t * x * y + s * z,
		t * x * z - s * y,
		0.0,
		t * x * y - s * z,
		t * y * y + c,
		t * y * z + s * x,
		0.0,
		t * x * z + s * y,
		t * y * z - s * x,
		t * z * z + c,
		0.0,
		0.0,
		0.0,
		0.0,
		1.0,
	];
	glMultMatrixf(m.as_ptr());
}

/// Multiplies the model view by a placement: the model's x, y, z axes become right, up and
/// forward, its origin pos (all in game coordinates).
pub fn gl_mult_world(right: &[f32; 3], up: &[f32; 3], forward: &[f32; 3], pos: &[f32; 3]) {
	let m: [f32; 16] = [
		right[0], right[1], right[2], 0.0, up[0], up[1], up[2], 0.0, forward[0], forward[1], forward[2], 0.0, pos[0],
		pos[1], pos[2], 1.0,
	];
	glMultMatrixf(m.as_ptr());
}
