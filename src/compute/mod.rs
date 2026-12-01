//! Choosing between the processor and the graphics card for the calculation.

pub mod cpu;
pub mod gpu;
pub mod perturb;
pub mod shaders;

use std::sync::atomic::AtomicU32;
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

use crate::view::View;
use gpu::{GpuContext, PrecisionChoice};

/// Value of a point proven to be inside the set.
pub const INTERIOR: f32 = -1.0;
/// Value of a point that did not escape within the iteration limit.
pub const UNKNOWN: f32 = -2.0;

/// Returns true when the work should stop.
pub type Cancel<'a> = dyn Fn() -> bool + Sync + 'a;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FractalParams {
    pub view: View,
    pub max_iter: u32,
}

/// Where the calculation runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Engine {
    Cpu,
    Gpu,
}

impl Engine {
    pub fn label(self) -> &'static str {
        match self {
            Engine::Cpu => "Processore (CPU)",
            Engine::Gpu => "Scheda grafica (GPU)",
        }
    }
}

/// A finished calculation.
pub struct Computed {
    pub data: Vec<f32>,
    /// Plain words for what did the work, e.g. "GPU · RTX · doppia precisione emulata".
    pub used: String,
    /// Bits of the reference orbit when the extended precision (beyond 64 bits) was used.
    pub extended_bits: Option<u32>,
}

/// Bits the extended precision uses for a picture `height` pixels tall of `view`, or `None`
/// when 64-bit floating point is enough.
pub fn extended_bits(view: &View, height: u32) -> Option<u32> {
    view.needs_extended(height)
        .then(|| 64 * (crate::bigfix::limbs_for(view.pixel_size(height)) as u32 - 1))
}

/// State of the graphics card set-up.
pub enum GpuState {
    NotStarted,
    Starting,
    Ready(Arc<GpuContext>),
    Failed(String),
}

/// Shared by the viewer and the exporters.
pub struct ComputeHub {
    pub gpu: RwLock<GpuState>,
}

impl ComputeHub {
    pub fn new() -> Arc<ComputeHub> {
        Arc::new(ComputeHub {
            gpu: RwLock::new(GpuState::NotStarted),
        })
    }

    /// Open the graphics card in the background.
    pub fn start_gpu(
        self: &Arc<Self>,
        preferred: Option<String>,
        on_done: impl FnOnce() + Send + 'static,
    ) {
        *self.gpu.write().unwrap() = GpuState::Starting;
        let hub = self.clone();
        std::thread::Builder::new()
            .name("gpu-setup".into())
            .spawn(move || {
                let state = match GpuContext::new(preferred.as_deref()) {
                    Ok(ctx) => GpuState::Ready(Arc::new(ctx)),
                    Err(e) => GpuState::Failed(e),
                };
                *hub.gpu.write().unwrap() = state;
                on_done();
            })
            .expect("thread");
    }

    pub fn gpu_context(&self) -> Option<Arc<GpuContext>> {
        match &*self.gpu.read().unwrap() {
            GpuState::Ready(ctx) if !ctx.is_lost() => Some(ctx.clone()),
            _ => None,
        }
    }

    /// Calculate an image with the chosen engine, falling back to the processor when the
    /// graphics card can't do it (missing, busy setting up, or not precise enough).
    pub fn render(
        &self,
        params: &FractalParams,
        w: u32,
        h: u32,
        engine: Engine,
        precision: PrecisionChoice,
        cancel: &Cancel<'_>,
        progress: Option<&AtomicU32>,
    ) -> Result<Option<Computed>, String> {
        let mut note = "";
        let extended = extended_bits(&params.view, h);
        let ext_words = extended.map(|b| format!(" · precisione estesa {b} bit")).unwrap_or_default();
        if engine == Engine::Gpu {
            match self.gpu_context() {
                Some(ctx) => match ctx.pick_precision(precision, &params.view, h) {
                    Some(p) => match ctx.render_with(p, params, w, h, cancel, progress) {
                        Ok(Some(data)) => {
                            return Ok(Some(Computed {
                                data,
                                used: format!("GPU · {} · {}{ext_words}", ctx.entry.name, p.label()),
                                extended_bits: extended,
                            }))
                        }
                        Ok(None) => return Ok(None),
                        Err(e) => {
                            eprintln!("{e}");
                            *self.gpu.write().unwrap() = GpuState::Failed(e);
                            note = " (errore della GPU)";
                        }
                    },
                    None => note = " (zoom oltre la precisione della GPU)",
                },
                None => note = " (GPU non disponibile)",
            }
        }
        let cores = rayon::current_num_threads();
        if extended.is_some() {
            return Ok(perturb::render_cpu(&params.view, w, h, params.max_iter, cancel, progress).map(
                |(data, bits)| Computed {
                    data,
                    used: format!("CPU · {cores} core · perturbazione · precisione estesa {bits} bit{note}"),
                    extended_bits: Some(bits),
                },
            ));
        }
        Ok(cpu::render(params, w, h, cancel, progress).map(|data| Computed {
            data,
            used: format!("CPU · {cores} core · doppia precisione{note}"),
            extended_bits: None,
        }))
    }
}
