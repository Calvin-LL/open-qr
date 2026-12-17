use crate::scan::nn::{
    Activation, PackedConv1x1, PackedDw3x3, conv1x1, depthwise_conv3x3, dot_128, sr_conv3x3_lrelu,
    sr_upsample_fused, stem_conv3x3_relu_maxpool,
};
use crate::scan::onnx::{TensorData, load_initializers};
use crate::scan::resize::CubicResizer;
use std::collections::HashMap;
use std::sync::Mutex;

/// The corners of a candidate: top left, top right, bottom right, bottom left.
pub type Quad = [(f32, f32); 4];

const CONF_THRESHOLD: f32 = 0.2;
const NMS_THRESHOLD: f32 = 0.45;
const TOP_K: usize = 100;
const SR_LRELU_ALPHA: f32 = 0.05;

struct PriorSpec {
    step: f32,
    anchor_wh: [(f32, f32); 6],
}

impl PriorSpec {
    fn new(min_size: f32, max_size: f32, step: f32) -> Self {
        let mid = (min_size * max_size).sqrt();
        let ar2 = 2.0f32.sqrt();
        let ar05 = 0.5f32.sqrt();
        let ar3 = 3.0f32.sqrt();
        let ar13 = (1.0f32 / 3.0).sqrt();
        Self {
            step,
            anchor_wh: [
                (min_size, min_size),
                (mid, mid),
                (min_size * ar2, min_size / ar2),
                (min_size * ar05, min_size / ar05),
                (min_size * ar3, min_size / ar3),
                (min_size * ar13, min_size / ar13),
            ],
        }
    }
}

enum Residual {
    None,
    Identity,
    Shortcut(PackedConv1x1),
}

struct BottleneckBlock {
    conv1: PackedConv1x1,
    conv2: PackedDw3x3,
    conv3: PackedConv1x1,
    stride: usize,
    dilation: usize,
    residual: Residual,
}

struct SsdHead {
    cls: PackedConv1x1,
    /// Unpacked OIHW `[24, 128]` for fast on-demand per-anchor dot products.
    loc_w: Vec<f32>,
    loc_b: [f32; 24],
    spec: PriorSpec,
}

struct DetectorNet {
    input_lut: [f32; 256],
    stem_w: [f32; 9 * 24],
    stem_b: [f32; 24],
    stages: [Vec<BottleneckBlock>; 6],
    heads: [SsdHead; 5],
}

struct SrNet {
    input_lut: [f32; 256],
    conv0_w: [f32; 9 * 32],
    conv0_b: [f32; 32],
    db1_reduce: PackedConv1x1,
    db1_3x3: PackedDw3x3,
    db1_1x1: PackedConv1x1,
    db2_reduce_0: PackedConv1x1,
    db2_reduce_1: PackedConv1x1,
    db2_3x3: PackedDw3x3,
    db2_1x1: PackedConv1x1,
    up_reduce_0: PackedConv1x1,
    up_reduce_1: PackedConv1x1,
    up_reduce_2: PackedConv1x1,
    deconv_w: [f32; 9 * 32],
    deconv_b: [f32; 32],
    rec_w: [f32; 32],
    rec_b: f32,
}

#[derive(Default)]
struct NetWorkspace {
    buf_a: Vec<f32>,
    buf_b: Vec<f32>,
    mid_a: Vec<f32>,
    mid_b: Vec<f32>,
    stem_ring: Vec<f32>,
    cls_buf: Vec<f32>,
    sr_f0: Vec<f32>,
    sr_f1: Vec<f32>,
    sr_f2: Vec<f32>,
    sr_up: Vec<f32>,
    sr_tmp_a: Vec<f32>,
    sr_tmp_b: Vec<f32>,
}

#[derive(Default)]
struct Workspace {
    resizer: CubicResizer,
    net: NetWorkspace,
}

/// Both networks use the original WeChat weights, loaded directly from the ONNX files.
pub struct Models {
    detector: DetectorNet,
    sr: SrNet,
    workspace: Mutex<Workspace>,
}

impl Models {
    pub fn load() -> Result<Self, String> {
        let detector = DetectorNet::load(include_bytes!("../../models/detect.onnx"))?;
        let sr = SrNet::load(include_bytes!("../../models/sr.onnx"))?;
        Ok(Self {
            detector,
            sr,
            workspace: Mutex::new(Workspace::default()),
        })
    }

    pub fn detect(&self, gray: &[u8], width: usize, height: usize) -> Result<Vec<Quad>, String> {
        check_image(gray, width, height)?;
        if width.min(height) <= 20 {
            return Ok(Vec::new());
        }
        let scale = (160_000.0 / (width * height) as f32).sqrt().min(1.0);
        let w = ((width as f32 * scale) as usize).max(1);
        let h = ((height as f32 * scale) as usize).max(1);
        let mut ws = self
            .workspace
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Workspace { resizer, net } = &mut *ws;
        let image = if w == width && h == height {
            gray
        } else {
            resizer.resize(gray, width, height, w, h)
        };
        let detections = self.detector.forward(image, w, h, net);
        Ok(detections
            .into_iter()
            .map(|bbox| {
                let x = |v: f32| (v * width as f32).clamp(0., (width - 1) as f32);
                let y = |v: f32| (v * height as f32).clamp(0., (height - 1) as f32);
                [
                    (x(bbox[0]), y(bbox[1])),
                    (x(bbox[2]), y(bbox[1])),
                    (x(bbox[2]), y(bbox[3])),
                    (x(bbox[0]), y(bbox[3])),
                ]
            })
            .collect())
    }

    pub fn upscale(
        &self,
        gray: &[u8],
        width: usize,
        height: usize,
    ) -> Result<(Vec<u8>, usize, usize), String> {
        check_image(gray, width, height)?;
        let mut ws = self
            .workspace
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(self.sr.forward(gray, width, height, &mut ws.net))
    }
}

fn ensure_slice(buf: &mut Vec<f32>, len: usize) -> &mut [f32] {
    if buf.len() < len {
        buf.resize(len, 0.0);
    }
    &mut buf[..len]
}

fn check_image(gray: &[u8], width: usize, height: usize) -> Result<(), String> {
    if width == 0 || height == 0 || width.checked_mul(height) != Some(gray.len()) {
        return Err("Image dimensions do not match the grayscale buffer".into());
    }
    Ok(())
}

fn get_f32(inits: &HashMap<&str, TensorData<'_>>, name: &str) -> Result<Vec<f32>, String> {
    inits
        .get(name)
        .ok_or_else(|| format!("Missing ONNX initializer {name}"))?
        .to_f32_vec()
}

fn get_conv1x1(
    inits: &HashMap<&str, TensorData<'_>>,
    prefix: &str,
    c_out: usize,
    c_in: usize,
) -> Result<PackedConv1x1, String> {
    let w = get_f32(inits, &format!("{prefix}_w"))?;
    let b = get_f32(inits, &format!("{prefix}_b"))?;
    Ok(PackedConv1x1::from_oihw(&w, b, c_out, c_in))
}

fn get_dw3x3(
    inits: &HashMap<&str, TensorData<'_>>,
    prefix: &str,
    channels: usize,
) -> Result<PackedDw3x3, String> {
    let w = get_f32(inits, &format!("{prefix}_w"))?;
    let b = get_f32(inits, &format!("{prefix}_b"))?;
    Ok(PackedDw3x3::from_oihw(&w, b, channels))
}

fn load_block(
    inits: &HashMap<&str, TensorData<'_>>,
    prefix: &str,
    c_in: usize,
    c_mid: usize,
    c_out: usize,
    stride: usize,
    dilation: usize,
    residual_kind: u8, // 0 = None, 1 = Identity, 2 = Shortcut conv4
) -> Result<BottleneckBlock, String> {
    let conv1 = get_conv1x1(inits, &format!("{prefix}_conv1"), c_mid, c_in)?;
    let conv2 = get_dw3x3(inits, &format!("{prefix}_conv2"), c_mid)?;
    let conv3 = get_conv1x1(inits, &format!("{prefix}_conv3"), c_out, c_mid)?;
    let residual = match residual_kind {
        0 => Residual::None,
        1 => Residual::Identity,
        2 => {
            // Fold conv3.bias into conv4.bias so conv3 can accumulate directly onto conv4's output.
            let mut conv4 = get_conv1x1(inits, &format!("{prefix}_conv4"), c_out, c_in)?;
            for (b4, &b3) in conv4.bias.iter_mut().zip(&conv3.bias) {
                *b4 += b3;
            }
            Residual::Shortcut(conv4)
        }
        _ => unreachable!(),
    };
    Ok(BottleneckBlock {
        conv1,
        conv2,
        conv3,
        stride,
        dilation,
        residual,
    })
}

impl DetectorNet {
    fn load(bytes: &[u8]) -> Result<Self, String> {
        let inits = load_initializers(bytes)?;

        // Input normalization: ((p / 255.0) * s0 + b0) * s1 + b1
        let d_s0 = get_f32(&inits, "data_bn_scale")?[0];
        let d_b0 = get_f32(&inits, "data_bn_bias")?[0];
        let d_s1 = get_f32(&inits, "data_bn_scale_scale")?[0];
        let d_b1 = get_f32(&inits, "data_bn_scale_bias")?[0];
        let mut input_lut = [0.0f32; 256];
        for (i, slot) in input_lut.iter_mut().enumerate() {
            let x = i as f32 * (1.0 / 255.0);
            *slot = (x * d_s0 + d_b0) * d_s1 + d_b1;
        }

        // Stem Conv 3x3 (1 -> 24) with stage1_bn and stage1_bn_scale folded in.
        let raw_w = get_f32(&inits, "stage1_w")?;
        let raw_b = get_f32(&inits, "stage1_b")?;
        let s1_s0 = get_f32(&inits, "stage1_bn_scale")?;
        let s1_b0 = get_f32(&inits, "stage1_bn_bias")?;
        let s1_s1 = get_f32(&inits, "stage1_bn_scale_scale")?;
        let s1_b1 = get_f32(&inits, "stage1_bn_scale_bias")?;

        let mut stem_w = [0.0f32; 9 * 24];
        let mut stem_b = [0.0f32; 24];
        for c in 0..24 {
            let scale = s1_s0[c] * s1_s1[c];
            stem_b[c] = (raw_b[c] * s1_s0[c] + s1_b0[c]) * s1_s1[c] + s1_b1[c];
            for k in 0..9 {
                stem_w[k * 24 + c] = raw_w[c * 9 + k] * scale;
            }
        }

        let stage3 = vec![
            load_block(&inits, "stage3_1", 24, 16, 64, 2, 1, 0)?,
            load_block(&inits, "stage3_2", 64, 16, 64, 1, 1, 1)?,
            load_block(&inits, "stage3_3", 64, 16, 64, 1, 1, 1)?,
            load_block(&inits, "stage3_4", 64, 16, 64, 1, 1, 1)?,
        ];

        let mut stage4 = Vec::with_capacity(8);
        stage4.push(load_block(&inits, "stage4_1", 64, 32, 128, 2, 1, 0)?);
        for i in 2..=8 {
            stage4.push(load_block(
                &inits,
                &format!("stage4_{i}"),
                128,
                32,
                128,
                1,
                1,
                1,
            )?);
        }

        let mut stage5 = Vec::with_capacity(4);
        stage5.push(load_block(&inits, "stage5_1", 128, 32, 128, 2, 2, 0)?);
        for i in 2..=4 {
            stage5.push(load_block(
                &inits,
                &format!("stage5_{i}"),
                128,
                32,
                128,
                1,
                2,
                1,
            )?);
        }

        let stage6 = vec![
            load_block(&inits, "stage6_1", 128, 32, 128, 1, 2, 2)?,
            load_block(&inits, "stage6_2", 128, 32, 128, 1, 2, 1)?,
        ];
        let stage7 = vec![
            load_block(&inits, "stage7_1", 128, 32, 128, 1, 2, 2)?,
            load_block(&inits, "stage7_2", 128, 32, 128, 1, 2, 1)?,
        ];
        let stage8 = vec![
            load_block(&inits, "stage8_1", 128, 32, 128, 1, 2, 2)?,
            load_block(&inits, "stage8_2", 128, 32, 128, 1, 2, 1)?,
        ];

        let specs = [
            PriorSpec::new(50.0, 100.0, 16.0),
            PriorSpec::new(100.0, 150.0, 32.0),
            PriorSpec::new(150.0, 200.0, 32.0),
            PriorSpec::new(200.0, 300.0, 32.0),
            PriorSpec::new(300.0, 400.0, 32.0),
        ];
        let mut heads = Vec::with_capacity(5);
        for (i, spec) in specs.into_iter().enumerate() {
            let idx = i + 1;
            let cls = get_conv1x1(&inits, &format!("cls{idx}_conv"), 12, 128)?;
            let loc_w = get_f32(&inits, &format!("loc{idx}_conv_w"))?;
            let loc_b: [f32; 24] = get_f32(&inits, &format!("loc{idx}_conv_b"))?
                .try_into()
                .map_err(|_| format!("Invalid loc{idx}_conv_b length"))?;
            heads.push(SsdHead {
                cls,
                loc_w,
                loc_b,
                spec,
            });
        }
        let heads: [SsdHead; 5] = heads
            .try_into()
            .map_err(|_| "Unexpected SSD head count".to_owned())?;

        Ok(Self {
            input_lut,
            stem_w,
            stem_b,
            stages: [stage3, stage4, stage5, stage6, stage7, stage8],
            heads,
        })
    }

    fn forward(
        &self,
        gray: &[u8],
        img_w: usize,
        img_h: usize,
        ws: &mut NetWorkspace,
    ) -> Vec<[f32; 4]> {
        let h1 = (img_h - 1) / 2 + 1;
        let w1 = (img_w - 1) / 2 + 1;
        let h2 = h1 / 2;
        let w2 = w1 / 2;

        let stem_ring = ensure_slice(&mut ws.stem_ring, 3 * w1 * 24);
        let cur_len = h2 * w2 * 24;
        let (mut fh, mut fw) = stem_conv3x3_relu_maxpool(
            gray,
            img_h,
            img_w,
            &self.input_lut,
            &self.stem_w,
            &self.stem_b,
            stem_ring,
            ensure_slice(&mut ws.buf_a, cur_len),
        );

        let mut active_is_a = true;
        let mut active_len = cur_len;
        let mut candidates: Vec<(f32, usize, [f32; 4])> = Vec::new();
        let mut anchor_base = 0usize;

        for (stage_idx, blocks) in self.stages.iter().enumerate() {
            for block in blocks {
                let pixels = fh * fw;
                let c_mid = block.conv1.c_out;
                let oh = if block.stride == 1 {
                    fh
                } else {
                    fh.div_ceil(2)
                };
                let ow = if block.stride == 1 {
                    fw
                } else {
                    fw.div_ceil(2)
                };
                let out_pixels = oh * ow;
                let c_out = block.conv3.c_out;
                let next_len = out_pixels * c_out;

                let (cur, next) = if active_is_a {
                    (
                        &ws.buf_a[..active_len],
                        ensure_slice(&mut ws.buf_b, next_len),
                    )
                } else {
                    (
                        &ws.buf_b[..active_len],
                        ensure_slice(&mut ws.buf_a, next_len),
                    )
                };

                let mid_a = ensure_slice(&mut ws.mid_a, pixels * c_mid);
                conv1x1(
                    cur,
                    pixels,
                    &block.conv1,
                    None,
                    false,
                    Activation::Relu,
                    mid_a,
                );

                let mid_b = ensure_slice(&mut ws.mid_b, out_pixels * c_mid);
                depthwise_conv3x3(
                    mid_a,
                    fh,
                    fw,
                    &block.conv2,
                    block.stride,
                    block.dilation,
                    Activation::None,
                    mid_b,
                );

                match &block.residual {
                    Residual::None => {
                        conv1x1(
                            mid_b,
                            out_pixels,
                            &block.conv3,
                            None,
                            false,
                            Activation::Relu,
                            next,
                        );
                    }
                    Residual::Identity => {
                        conv1x1(
                            mid_b,
                            out_pixels,
                            &block.conv3,
                            Some(cur),
                            false,
                            Activation::Relu,
                            next,
                        );
                    }
                    Residual::Shortcut(conv4) => {
                        conv1x1(cur, out_pixels, conv4, None, false, Activation::None, next);
                        conv1x1(
                            mid_b,
                            out_pixels,
                            &block.conv3,
                            None,
                            true,
                            Activation::Relu,
                            next,
                        );
                    }
                }

                fh = oh;
                fw = ow;
                active_len = next_len;
                active_is_a = !active_is_a;
            }

            // Stages 4..8 (indices 1..=5) feed SSD heads 0..=4.
            if stage_idx >= 1 {
                let feat = if active_is_a {
                    &ws.buf_a[..active_len]
                } else {
                    &ws.buf_b[..active_len]
                };
                let head = &self.heads[stage_idx - 1];
                collect_head_candidates(
                    feat,
                    fh,
                    fw,
                    img_w,
                    img_h,
                    head,
                    anchor_base,
                    &mut ws.cls_buf,
                    &mut candidates,
                );
                anchor_base += fh * fw * 6;
            }
        }

        if candidates.is_empty() {
            return Vec::new();
        }

        // Exact Caffe ApplyNMSFast ordering: descending score, ties broken by ascending anchor index.
        candidates.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.1.cmp(&b.1))
        });
        candidates.truncate(TOP_K);

        let mut keep: Vec<[f32; 4]> = Vec::new();
        for &(_, _, bbox) in &candidates {
            if !keep
                .iter()
                .any(|kept| jaccard_overlap(&bbox, kept) > NMS_THRESHOLD)
            {
                keep.push(bbox);
            }
        }
        keep
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_head_candidates(
    feat: &[f32],
    fh: usize,
    fw: usize,
    img_w: usize,
    img_h: usize,
    head: &SsdHead,
    anchor_base: usize,
    cls_buf: &mut Vec<f32>,
    out: &mut Vec<(f32, usize, [f32; 4])>,
) {
    let pixels = fh * fw;
    let cls_slice = ensure_slice(cls_buf, pixels * 12);
    conv1x1(
        feat,
        pixels,
        &head.cls,
        None,
        false,
        Activation::None,
        cls_slice,
    );

    // softmax([bg, fg])[1] > 0.2 <=> fg - bg > -ln(4) (~ -1.3862944).
    // Use a slightly looser pre-filter so boundary floats always evaluate exact softmax.
    const LOGIT_PREFILTER: f32 = -1.39;
    let img_wf = img_w as f32;
    let img_hf = img_h as f32;
    let step = head.spec.step;

    for y in 0..fh {
        let center_y = (y as f32 + 0.5) * step;
        for x in 0..fw {
            let p = y * fw + x;
            let cls = &cls_slice[p * 12..p * 12 + 12];
            let mut center_x = None;
            let mut feat_row = None;

            for a in 0..6 {
                let bg = cls[a * 2];
                let fg = cls[a * 2 + 1];
                if fg - bg <= LOGIT_PREFILTER {
                    continue;
                }
                let max_v = bg.max(fg);
                let eb = (bg - max_v).exp();
                let ef = (fg - max_v).exp();
                let score = ef / (eb + ef);
                if score <= CONF_THRESHOLD {
                    continue;
                }

                let cx_img = *center_x.get_or_insert_with(|| (x as f32 + 0.5) * step);
                let frow = *feat_row.get_or_insert_with(|| &feat[p * 128..p * 128 + 128]);

                let mut loc = [0.0f32; 4];
                for j in 0..4 {
                    let ch = a * 4 + j;
                    loc[j] = head.loc_b[ch] + dot_128(frow, &head.loc_w[ch * 128..(ch + 1) * 128]);
                }

                let (bw, bh) = head.spec.anchor_wh[a];
                let p0 = (cx_img - bw / 2.0) / img_wf;
                let p1 = (center_y - bh / 2.0) / img_hf;
                let p2 = (cx_img + bw / 2.0) / img_wf;
                let p3 = (center_y + bh / 2.0) / img_hf;

                let prior_w = p2 - p0;
                let prior_h = p3 - p1;
                let prior_cx = (p0 + p2) / 2.0;
                let prior_cy = (p1 + p3) / 2.0;

                let cx = 0.1 * loc[0] * prior_w + prior_cx;
                let cy = 0.1 * loc[1] * prior_h + prior_cy;
                let w = (0.2 * loc[2]).exp() * prior_w;
                let h = (0.2 * loc[3]).exp() * prior_h;

                out.push((
                    score,
                    anchor_base + p * 6 + a,
                    [cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0],
                ));
            }
        }
    }
}

fn jaccard_overlap(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    let ix1 = a[0].max(b[0]);
    let iy1 = a[1].max(b[1]);
    let ix2 = a[2].min(b[2]);
    let iy2 = a[3].min(b[3]);
    if ix2 <= ix1 || iy2 <= iy1 {
        return 0.0;
    }
    let inter = (ix2 - ix1) * (iy2 - iy1);
    let area_a = (a[2] - a[0]) * (a[3] - a[1]);
    let area_b = (b[2] - b[0]) * (b[3] - b[1]);
    inter / (area_a + area_b - inter)
}

impl SrNet {
    fn load(bytes: &[u8]) -> Result<Self, String> {
        let inits = load_initializers(bytes)?;

        let mut input_lut = [0.0f32; 256];
        for (i, slot) in input_lut.iter_mut().enumerate() {
            *slot = i as f32 * (1.0 / 255.0);
        }

        let raw_c0 = get_f32(&inits, "conv0_w")?;
        let mut conv0_w = [0.0f32; 9 * 32];
        for c in 0..32 {
            for k in 0..9 {
                conv0_w[k * 32 + c] = raw_c0[c * 9 + k];
            }
        }
        let conv0_b: [f32; 32] = get_f32(&inits, "conv0_b")?
            .try_into()
            .map_err(|_| "Invalid conv0_b length".to_owned())?;

        let db1_reduce = get_conv1x1(&inits, "db1_reduce", 8, 32)?;
        let db1_3x3 = get_dw3x3(&inits, "db1_3x3", 8)?;
        let db1_1x1 = get_conv1x1(&inits, "db1_1x1", 32, 8)?;

        // db2_reduce takes Concat(conv0_lrelu[32], db1_1x1_lrelu[32]): split its 64 input channels
        // into two 32-channel packed matrices to avoid copying into a concatenated buffer.
        let db2_red_w = get_f32(&inits, "db2_reduce_w")?;
        let db2_red_b = get_f32(&inits, "db2_reduce_b")?;
        let db2_reduce_0 = PackedConv1x1::from_oihw_slice(&db2_red_w, 64, 0, 32, db2_red_b, 8);
        let db2_reduce_1 = PackedConv1x1::from_oihw_slice(&db2_red_w, 64, 32, 32, vec![0.0; 8], 8);
        let db2_3x3 = get_dw3x3(&inits, "db2_3x3", 8)?;
        let db2_1x1 = get_conv1x1(&inits, "db2_1x1", 32, 8)?;

        // upsample_reduce takes Concat(conv0[32], db1[32], db2[32]): split its 96 input channels.
        let up_red_w = get_f32(&inits, "upsample_reduce_w")?;
        let up_red_b = get_f32(&inits, "upsample_reduce_b")?;
        let up_reduce_0 = PackedConv1x1::from_oihw_slice(&up_red_w, 96, 0, 32, up_red_b, 32);
        let up_reduce_1 = PackedConv1x1::from_oihw_slice(&up_red_w, 96, 32, 32, vec![0.0; 32], 32);
        let up_reduce_2 = PackedConv1x1::from_oihw_slice(&up_red_w, 96, 64, 32, vec![0.0; 32], 32);

        let raw_dec = get_f32(&inits, "upsample_deconv_w")?;
        let mut deconv_w = [0.0f32; 9 * 32];
        for c in 0..32 {
            for k in 0..9 {
                deconv_w[k * 32 + c] = raw_dec[c * 9 + k];
            }
        }
        let deconv_b: [f32; 32] = get_f32(&inits, "upsample_deconv_b")?
            .try_into()
            .map_err(|_| "Invalid upsample_deconv_b length".to_owned())?;
        let rec_w: [f32; 32] = get_f32(&inits, "upsample_rec_w")?
            .try_into()
            .map_err(|_| "Invalid upsample_rec_w length".to_owned())?;
        let rec_b = get_f32(&inits, "upsample_rec_b")?[0];

        Ok(Self {
            input_lut,
            conv0_w,
            conv0_b,
            db1_reduce,
            db1_3x3,
            db1_1x1,
            db2_reduce_0,
            db2_reduce_1,
            db2_3x3,
            db2_1x1,
            up_reduce_0,
            up_reduce_1,
            up_reduce_2,
            deconv_w,
            deconv_b,
            rec_w,
            rec_b,
        })
    }

    fn forward(
        &self,
        gray: &[u8],
        width: usize,
        height: usize,
        ws: &mut NetWorkspace,
    ) -> (Vec<u8>, usize, usize) {
        let pixels = width * height;
        let lrelu = Activation::LeakyRelu(SR_LRELU_ALPHA);

        let sr_f0 = ensure_slice(&mut ws.sr_f0, pixels * 32);
        sr_conv3x3_lrelu(
            gray,
            height,
            width,
            &self.input_lut,
            &self.conv0_w,
            &self.conv0_b,
            SR_LRELU_ALPHA,
            sr_f0,
        );

        let sr_tmp_a = ensure_slice(&mut ws.sr_tmp_a, pixels * 8);
        let sr_tmp_b = ensure_slice(&mut ws.sr_tmp_b, pixels * 8);
        let sr_f1 = ensure_slice(&mut ws.sr_f1, pixels * 32);
        conv1x1(
            sr_f0,
            pixels,
            &self.db1_reduce,
            None,
            false,
            lrelu,
            sr_tmp_a,
        );
        depthwise_conv3x3(
            sr_tmp_a,
            height,
            width,
            &self.db1_3x3,
            1,
            1,
            lrelu,
            sr_tmp_b,
        );
        conv1x1(sr_tmp_b, pixels, &self.db1_1x1, None, false, lrelu, sr_f1);

        let sr_f2 = ensure_slice(&mut ws.sr_f2, pixels * 32);
        conv1x1(
            sr_f0,
            pixels,
            &self.db2_reduce_0,
            None,
            false,
            Activation::None,
            sr_tmp_a,
        );
        conv1x1(
            sr_f1,
            pixels,
            &self.db2_reduce_1,
            None,
            true,
            lrelu,
            sr_tmp_a,
        );
        depthwise_conv3x3(
            sr_tmp_a,
            height,
            width,
            &self.db2_3x3,
            1,
            1,
            lrelu,
            sr_tmp_b,
        );
        conv1x1(sr_tmp_b, pixels, &self.db2_1x1, None, false, lrelu, sr_f2);

        let sr_up = ensure_slice(&mut ws.sr_up, pixels * 32);
        conv1x1(
            sr_f0,
            pixels,
            &self.up_reduce_0,
            None,
            false,
            Activation::None,
            sr_up,
        );
        conv1x1(
            sr_f1,
            pixels,
            &self.up_reduce_1,
            None,
            true,
            Activation::None,
            sr_up,
        );
        conv1x1(sr_f2, pixels, &self.up_reduce_2, None, true, lrelu, sr_up);

        sr_upsample_fused(
            sr_up,
            gray,
            height,
            width,
            &self.input_lut,
            &self.deconv_w,
            &self.deconv_b,
            &self.rec_w,
            self.rec_b,
            SR_LRELU_ALPHA,
        )
    }
}
