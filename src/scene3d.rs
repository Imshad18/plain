// Plain 3D scenes and physics.
use crate::ast::Spec3D;
use crate::interp::{Interp, R};
use crate::value::{color_of, Value};
use indexmap::IndexMap;
use macroquad::prelude::*;
use std::path::Path;

pub struct Model {
    pub tris: Vec<[[f32; 3]; 3]>,
}

impl Interp {
    pub fn make_3d(&mut self, spec: &Spec3D) -> R<()> {
        let mut m = IndexMap::new();
        m.insert("__kind".to_string(), Value::text("object3d"));
        m.insert("__id".to_string(), Value::Num(self.next_id as f64));
        self.next_id += 1;
        let mut sizes = Vec::new();
        for e in &spec.size {
            sizes.push(self.eval_num(e, "size")?);
        }
        let (w, h, d) = match (spec.shape.as_str(), sizes.len()) {
            (_, 0) => {
                if spec.shape == "plane" {
                    (10.0, 0.1, 10.0)
                } else {
                    (1.0, 1.0, 1.0)
                }
            }
            ("plane", 1) => (sizes[0], 0.1, sizes[0]),
            ("plane", _) => (sizes[0], 0.1, sizes[1]),
            (_, 1) => (sizes[0], sizes[0], sizes[0]),
            (_, 2) => (sizes[0], sizes[1], sizes[0]),
            _ => (sizes[0], sizes[1], sizes[2]),
        };
        let (x, y, z) = match &spec.at {
            Some([a, b, c]) => (self.eval_num(a, "x")?, self.eval_num(b, "y")?, self.eval_num(c, "z")?),
            None => (0.0, 0.0, 0.0),
        };
        m.insert("shape".into(), Value::text(spec.shape.clone()));
        if let Some(me) = &spec.model {
            let mv = self.eval(me)?;
            if !mv.is_kind("model") {
                return self.fail("I expected a model here. Load one first with: load model \"car.obj\" as car_model");
            }
            m.insert("model".into(), mv);
            m.insert("shape".into(), Value::text("model"));
        }
        m.insert("x".into(), Value::Num(x));
        m.insert("y".into(), Value::Num(y));
        m.insert("z".into(), Value::Num(z));
        m.insert("width".into(), Value::Num(w));
        m.insert("height".into(), Value::Num(h));
        m.insert("depth".into(), Value::Num(d));
        m.insert("rotation".into(), Value::Num(0.0));
        m.insert("pitch".into(), Value::Num(0.0));
        m.insert("roll".into(), Value::Num(0.0));
        let color = match &spec.color {
            Some(c) => self.eval(c)?,
            None => Value::text(match spec.shape.as_str() {
                "plane" => "green",
                "sphere" => "sky",
                _ => "light gray",
            }),
        };
        m.insert("color".into(), color);
        m.insert("visible".into(), Value::Bool(true));
        if spec.shape == "plane" {
            m.insert("solid".into(), Value::Bool(true));
        }
        let v = Value::map(m);
        self.game.uses_3d = true;
        self.set_var("it", v.clone());
        if let Some(n) = &spec.name {
            self.set_var(n, v);
        }
        Ok(())
    }
}

pub fn load_obj(it: &mut Interp, path: &Path) -> R<Value> {
    let text = match crate::platform::read_string(path) {
        Ok(t) => t,
        Err(e) => return it.fail(format!("I couldn't load the model \"{}\": {}", path.display(), e)),
    };
    let mut verts: Vec<[f32; 3]> = Vec::new();
    let mut tris = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("v") => {
                let n: Vec<f32> = parts.take(3).filter_map(|s| s.parse().ok()).collect();
                if n.len() == 3 {
                    verts.push([n[0], n[1], n[2]]);
                }
            }
            Some("f") => {
                let idx: Vec<usize> = parts
                    .filter_map(|p| p.split('/').next())
                    .filter_map(|s| s.parse::<i64>().ok())
                    .map(|i| if i < 0 { (verts.len() as i64 + i) as usize } else { (i - 1) as usize })
                    .collect();
                for k in 1..idx.len().saturating_sub(1) {
                    if let (Some(a), Some(b), Some(c)) = (verts.get(idx[0]), verts.get(idx[k]), verts.get(idx[k + 1])) {
                        tris.push([*a, *b, *c]);
                    }
                }
            }
            _ => {}
        }
    }
    if tris.is_empty() {
        return it.fail(format!("The model \"{}\" has no faces. Plain reads .obj files.", path.display()));
    }
    // fit into a 1x1x1 box centred on the origin
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for t in &tris {
        for v in t {
            for a in 0..3 {
                lo[a] = lo[a].min(v[a]);
                hi[a] = hi[a].max(v[a]);
            }
        }
    }
    let size = (0..3).map(|a| hi[a] - lo[a]).fold(0.0f32, f32::max).max(1e-6);
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    for t in tris.iter_mut() {
        for v in t.iter_mut() {
            for a in 0..3 {
                v[a] = (v[a] - c[a]) / size;
            }
        }
    }
    let key = path.to_string_lossy().to_string();
    let n = tris.len();
    it.game.models.insert(key.clone(), Model { tris });
    let mut m = IndexMap::new();
    m.insert("__kind".to_string(), Value::text("model"));
    m.insert("path".to_string(), Value::text(key));
    m.insert("triangles".to_string(), Value::Num(n as f64));
    Ok(Value::map(m))
}

fn unit_shape(shape: &str) -> (Vec<[[f32; 3]; 3]>, bool) {
    let mut t = Vec::new();
    match shape {
        "sphere" => {
            let (lat, lon) = (14, 24);
            let p = |i: usize, j: usize| {
                let th = std::f32::consts::PI * i as f32 / lat as f32;
                let ph = 2.0 * std::f32::consts::PI * j as f32 / lon as f32;
                [0.5 * th.sin() * ph.cos(), 0.5 * th.cos(), 0.5 * th.sin() * ph.sin()]
            };
            for i in 0..lat {
                for j in 0..lon {
                    let (a, b, c, d) = (p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1));
                    t.push([a, c, b]);
                    t.push([a, d, c]);
                }
            }
            return (t, true);
        }
        "cylinder" => {
            let n = 24;
            for j in 0..n {
                let a0 = 2.0 * std::f32::consts::PI * j as f32 / n as f32;
                let a1 = 2.0 * std::f32::consts::PI * (j + 1) as f32 / n as f32;
                let (x0, z0, x1, z1) = (0.5 * a0.cos(), 0.5 * a0.sin(), 0.5 * a1.cos(), 0.5 * a1.sin());
                t.push([[x0, -0.5, z0], [x1, 0.5, z1], [x1, -0.5, z1]]);
                t.push([[x0, -0.5, z0], [x0, 0.5, z0], [x1, 0.5, z1]]);
                t.push([[0.0, 0.5, 0.0], [x1, 0.5, z1], [x0, 0.5, z0]]);
                t.push([[0.0, -0.5, 0.0], [x0, -0.5, z0], [x1, -0.5, z1]]);
            }
        }
        "pyramid" => {
            let top = [0.0, 0.5, 0.0];
            let b = [[-0.5, -0.5, -0.5], [0.5, -0.5, -0.5], [0.5, -0.5, 0.5], [-0.5, -0.5, 0.5]];
            for i in 0..4 {
                t.push([b[i], top, b[(i + 1) % 4]]);
            }
            t.push([b[0], b[1], b[2]]);
            t.push([b[0], b[2], b[3]]);
        }
        _ => {
            // cube (also planes, which are thin cubes)
            let v = |x: f32, y: f32, z: f32| [x - 0.5, y - 0.5, z - 0.5];
            let faces = [
                [v(0., 0., 1.), v(1., 0., 1.), v(1., 1., 1.), v(0., 1., 1.)],
                [v(1., 0., 0.), v(0., 0., 0.), v(0., 1., 0.), v(1., 1., 0.)],
                [v(0., 1., 1.), v(1., 1., 1.), v(1., 1., 0.), v(0., 1., 0.)],
                [v(0., 0., 0.), v(1., 0., 0.), v(1., 0., 1.), v(0., 0., 1.)],
                [v(1., 0., 1.), v(1., 0., 0.), v(1., 1., 0.), v(1., 1., 1.)],
                [v(0., 0., 0.), v(0., 0., 1.), v(0., 1., 1.), v(0., 1., 0.)],
            ];
            for f in faces {
                t.push([f[0], f[1], f[2]]);
                t.push([f[0], f[2], f[3]]);
            }
        }
    }
    (t, false)
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    a - b
}

pub fn render(it: &mut Interp, objects: &[Value]) {
    let (pos, target) = camera_now(it);
    set_camera(&Camera3D { position: pos, target, up: vec3(0.0, 1.0, 0.0), ..Default::default() });
    let light = vec3(0.45, 1.0, -0.35).normalize();
    let mut mesh = Mesh { vertices: Vec::with_capacity(4096), indices: Vec::with_capacity(4096), texture: None };
    for o in objects {
        if !o.get("visible").truthy() {
            continue;
        }
        let shape = o.get("shape").to_string();
        let model_tris;
        let (tris, smooth): (&[[[f32; 3]; 3]], bool) = if shape == "model" {
            let key = o.get("model").get("path").to_string();
            match it.game.models.get(&key) {
                Some(m) => (&m.tris, false),
                None => continue,
            }
        } else {
            model_tris = unit_shape(&shape);
            (&model_tris.0, model_tris.1)
        };
        let c = color_of(&o.get("color")).unwrap_or([0.8, 0.8, 0.8, 1.0]);
        let scale = vec3(o.getf("width") as f32, o.getf("height") as f32, o.getf("depth") as f32);
        let rot = Quat::from_euler(
            EulerRot::YXZ,
            (o.getf("rotation") as f32).to_radians(),
            (o.getf("pitch") as f32).to_radians(),
            (o.getf("roll") as f32).to_radians(),
        );
        let at = vec3(o.getf("x") as f32, o.getf("y") as f32, o.getf("z") as f32);
        let tf = |p: [f32; 3]| rot * (vec3(p[0], p[1], p[2]) * scale) + at;
        let shade = |n: Vec3| {
            let k = 0.38 + 0.62 * n.dot(light).max(0.0);
            [((c[0] * k).min(1.0) * 255.0) as u8, ((c[1] * k).min(1.0) * 255.0) as u8, ((c[2] * k).min(1.0) * 255.0) as u8, (c[3] * 255.0) as u8]
        };
        for t in tris {
            if mesh.indices.len() + 3 > 4800 {
                draw_mesh(&mesh);
                mesh.vertices.clear();
                mesh.indices.clear();
            }
            let (a, b, cc) = (tf(t[0]), tf(t[1]), tf(t[2]));
            let face_n = sub(b, a).cross(sub(cc, a)).normalize_or_zero();
            let base = mesh.vertices.len() as u16;
            for (p, local) in [(a, t[0]), (b, t[1]), (cc, t[2])] {
                let n = if smooth { (rot * vec3(local[0], local[1], local[2])).normalize_or_zero() } else { face_n };
                let col = shade(n);
                mesh.vertices.push(Vertex { position: p, uv: vec2(0.0, 0.0), color: col, normal: vec4(n.x, n.y, n.z, 0.0) });
            }
            mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
        }
    }
    if !mesh.vertices.is_empty() {
        draw_mesh(&mesh);
    }
    set_default_camera();
}

fn camera_now(it: &mut Interp) -> (Vec3, Vec3) {
    if let Some((who, off)) = &it.game.cam_follow {
        let p = vec3(who.getf("x") as f32, who.getf("y") as f32, who.getf("z") as f32);
        let yaw = (who.getf("rotation") as f32).to_radians();
        let o = Quat::from_rotation_y(yaw) * vec3(off[0], off[1], off[2]);
        let want = p + o;
        // smooth follow
        let cur = vec3(it.game.cam_pos[0], it.game.cam_pos[1], it.game.cam_pos[2]);
        let k = (it.game.dt * 6.0).min(1.0);
        let pos = if it.game.cam_snapped { cur + (want - cur) * k } else { want };
        it.game.cam_snapped = true;
        it.game.cam_pos = [pos.x, pos.y, pos.z];
        let t = p + vec3(0.0, 1.0, 0.0);
        it.game.cam_target = [t.x, t.y, t.z];
        return (pos, t);
    }
    let p = it.game.cam_pos;
    let t = it.game.cam_target;
    (vec3(p[0], p[1], p[2]), vec3(t[0], t[1], t[2]))
}

/// Move everything that has a velocity or falls, and stop it at solid things.
pub fn physics_step(it: &mut Interp, objects: &[Value]) {
    let dt = it.game.dt as f64;
    let g_global = it.globals.get("gravity").and_then(|v| v.num());
    let solids: Vec<&Value> = objects.iter().filter(|o| o.get("solid").truthy() && o.get("visible").truthy()).collect();
    for o in objects {
        if o.get("solid").truthy() {
            continue;
        }
        let falls = o.get("falls").truthy();
        let has_v = o.get("vx").num().is_some() || o.get("vy").num().is_some();
        if !falls && !has_v {
            continue;
        }
        let is3d = o.is_kind("object3d");
        let bounce = o.getf("bounce");
        let mut vx = o.getf("vx");
        let mut vy = o.getf("vy");
        let mut vz = o.getf("vz");
        if falls {
            let g = g_global.unwrap_or(if is3d { 20.0 } else { 1400.0 });
            if is3d {
                vy -= g * dt;
            } else {
                vy += g * dt;
            }
        }
        let mut on_ground = false;
        if is3d {
            let half = |v: &Value, k: &str| v.getf(k) / 2.0;
            let overl = |a: &Value, b: &Value| {
                ["x", "y", "z"].iter().zip(["width", "height", "depth"]).all(|(p, s)| (a.getf(p) - b.getf(p)).abs() < half(a, s) + half(b, s) - 1e-6)
            };
            for (axis, size, v) in [("x", "width", &mut vx), ("y", "height", &mut vy), ("z", "depth", &mut vz)] {
                o.set(axis, Value::Num(o.getf(axis) + *v * dt));
                for s in &solids {
                    if overl(o, s) {
                        let dir = if o.getf(axis) > s.getf(axis) { 1.0 } else { -1.0 };
                        o.set(axis, Value::Num(s.getf(axis) + dir * (half(o, size) + half(s, size))));
                        if axis == "y" && dir > 0.0 {
                            on_ground = true;
                        }
                        *v = if bounce > 0.0 && v.abs() > 1.5 { -*v * bounce } else { 0.0 };
                    }
                }
            }
            o.set("vz", Value::Num(vz));
        } else {
            let overl = |a: &Value, b: &Value| {
                a.getf("x") < b.getf("x") + b.getf("width") - 1e-6
                    && a.getf("x") + a.getf("width") > b.getf("x") + 1e-6
                    && a.getf("y") < b.getf("y") + b.getf("height") - 1e-6
                    && a.getf("y") + a.getf("height") > b.getf("y") + 1e-6
            };
            o.set("x", Value::Num(o.getf("x") + vx * dt));
            for s in &solids {
                if overl(o, s) {
                    if vx > 0.0 {
                        o.set("x", Value::Num(s.getf("x") - o.getf("width")));
                    } else {
                        o.set("x", Value::Num(s.getf("x") + s.getf("width")));
                    }
                    vx = if bounce > 0.0 { -vx * bounce } else { 0.0 };
                }
            }
            o.set("y", Value::Num(o.getf("y") + vy * dt));
            for s in &solids {
                if overl(o, s) {
                    if vy > 0.0 {
                        o.set("y", Value::Num(s.getf("y") - o.getf("height")));
                        on_ground = true;
                    } else {
                        o.set("y", Value::Num(s.getf("y") + s.getf("height")));
                    }
                    vy = if bounce > 0.0 && vy.abs() > 60.0 { -vy * bounce } else { 0.0 };
                }
            }
        }
        o.set("vx", Value::Num(vx));
        o.set("vy", Value::Num(vy));
        o.set("on_ground", Value::Bool(on_ground));
    }
}
